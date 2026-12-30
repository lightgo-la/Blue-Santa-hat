use crate::handlers::AppState;
use axum::{
    extract::{Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use uuid::Uuid;

const SESSION_COOKIE_NAME: &str = "bsh_session";
const SESSION_TTL_SECS: i64 = 2_592_000; // 30 days
const PBKDF_ROUNDS: u32 = 1_024;
const MAX_REVOKED_TOKENS: usize = 4_096;
const MAX_FAILED_ATTEMPTS: usize = 10;
const RATE_LIMIT_WINDOW: Duration = Duration::from_secs(60);

struct RevocationStore {
    order: VecDeque<String>,
    set: HashSet<String>,
}

impl RevocationStore {
    fn new() -> Self {
        Self {
            order: VecDeque::new(),
            set: HashSet::new(),
        }
    }

    fn revoke(&mut self, token: String) {
        if self.set.contains(&token) {
            return;
        }
        if self.order.len() >= MAX_REVOKED_TOKENS {
            if let Some(oldest) = self.order.pop_front() {
                self.set.remove(&oldest);
            }
        }
        self.set.insert(token.clone());
        self.order.push_back(token);
    }

    fn is_revoked(&self, token: &str) -> bool {
        self.set.contains(token)
    }
}

struct AuthInner {
    password_salt: [u8; 16],
    password_hash: Option<[u8; 32]>,
    signing_secret: String,
    revoked: Mutex<RevocationStore>,
    failures: Mutex<HashMap<String, VecDeque<Instant>>>,
}

#[derive(Clone)]
pub struct AuthConfig {
    inner: Arc<AuthInner>,
}

impl AuthConfig {
    pub fn from_env() -> Self {
        let password = std::env::var("APP_PASSWORD")
            .ok()
            .map(|s| s.trim_matches(|c| c == '\r' || c == '\n').to_string())
            .filter(|s| !s.trim().is_empty());

        let signing_secret = std::env::var("APP_SESSION_SECRET")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(random_256bit_hex);

        Self::build(password, signing_secret)
    }

    pub fn with_password(password: Option<String>) -> Self {
        let cleaned = password
            .map(|s| s.trim_matches(|c| c == '\r' || c == '\n').to_string())
            .filter(|s| !s.trim().is_empty());
        Self::build(cleaned, random_256bit_hex())
    }

    fn build(password: Option<String>, signing_secret: String) -> Self {
        let salt = *Uuid::new_v4().as_bytes();
        let password_hash = password.as_deref().map(|pw| stretch_password(&salt, pw));
        Self {
            inner: Arc::new(AuthInner {
                password_salt: salt,
                password_hash,
                signing_secret,
                revoked: Mutex::new(RevocationStore::new()),
                failures: Mutex::new(HashMap::new()),
            }),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.inner.password_hash.is_some()
    }

    pub fn verify_password(&self, candidate: &str) -> bool {
        let Some(expected) = &self.inner.password_hash else {
            return true;
        };
        let derived = stretch_password(&self.inner.password_salt, candidate);
        constant_time_eq(expected, &derived)
    }

    /// Generates a cryptographically signed, expiring, revocable session token:
    /// `{nonce_hex}.{expires_unix_hex}.{mac_hex}`
    pub fn session_token(&self) -> String {
        let nonce = Uuid::new_v4().simple().to_string();
        let exp = Utc::now().timestamp() + SESSION_TTL_SECS;
        let exp_hex = format!("{exp:x}");
        let mac = compute_token_mac(&self.inner.signing_secret, &nonce, &exp_hex);
        format!("{nonce}.{exp_hex}.{mac}")
    }

    pub fn verify_session_token(&self, token: &str) -> bool {
        let trimmed = token.trim();
        if trimmed.is_empty() || trimmed.len() > 256 {
            return false;
        }
        let mut parts = trimmed.split('.');
        let (Some(nonce), Some(exp_hex), Some(mac), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return false;
        };
        if nonce.is_empty() || exp_hex.is_empty() || mac.len() != 64 {
            return false;
        }
        let Ok(exp) = i64::from_str_radix(exp_hex, 16) else {
            return false;
        };
        if exp < Utc::now().timestamp() {
            return false;
        }
        let expected_mac = compute_token_mac(&self.inner.signing_secret, nonce, exp_hex);
        if !constant_time_eq(mac.as_bytes(), expected_mac.as_bytes()) {
            return false;
        }
        if let Ok(guard) = self.inner.revoked.lock() {
            if guard.is_revoked(trimmed) {
                return false;
            }
        }
        true
    }

    pub fn revoke_token(&self, token: &str) {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return;
        }
        if let Ok(mut guard) = self.inner.revoked.lock() {
            guard.revoke(trimmed.to_string());
        }
    }

    pub fn revoke_request_tokens(&self, headers: &HeaderMap) {
        if let Some(bearer) = extract_bearer(headers) {
            if self.verify_session_token(bearer) {
                self.revoke_token(bearer);
            }
        }
        if let Some(cookie_tok) = extract_session_cookie(headers) {
            if self.verify_session_token(cookie_tok) {
                self.revoke_token(cookie_tok);
            }
        }
    }

    pub fn is_request_authorized(&self, headers: &HeaderMap) -> bool {
        if !self.is_enabled() {
            return true;
        }

        // 1. Check Authorization: Bearer <token or password> (RFC 6750 case-insensitive scheme)
        if let Some(bearer) = extract_bearer(headers) {
            if self.verify_session_token(bearer) || self.verify_password(bearer) {
                return true;
            }
        }

        // 2. Check HttpOnly session cookie
        if let Some(val) = extract_session_cookie(headers) {
            if self.verify_session_token(val) {
                return true;
            }
        }

        false
    }

    pub fn is_rate_limited(&self, client_key: &str) -> bool {
        let Ok(mut map) = self.inner.failures.lock() else {
            return false;
        };
        let now = Instant::now();
        let Some(q) = map.get_mut(client_key) else {
            return false;
        };
        while let Some(&front) = q.front() {
            if now.duration_since(front) > RATE_LIMIT_WINDOW {
                q.pop_front();
            } else {
                break;
            }
        }
        q.len() >= MAX_FAILED_ATTEMPTS
    }

    pub fn record_auth_failure(&self, client_key: &str) {
        let Ok(mut map) = self.inner.failures.lock() else {
            return;
        };
        let now = Instant::now();
        if map.len() > 2_048 && !map.contains_key(client_key) {
            map.retain(|_, q| {
                q.back()
                    .map(|&last| now.duration_since(last) <= RATE_LIMIT_WINDOW)
                    .unwrap_or(false)
            });
        }
        let q = map.entry(client_key.to_string()).or_default();
        while let Some(&front) = q.front() {
            if now.duration_since(front) > RATE_LIMIT_WINDOW {
                q.pop_front();
            } else {
                break;
            }
        }
        q.push_back(now);
    }

    pub fn clear_auth_failures(&self, client_key: &str) {
        if let Ok(mut map) = self.inner.failures.lock() {
            map.remove(client_key);
        }
    }
}

fn random_256bit_hex() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn stretch_password(salt: &[u8; 16], password: &str) -> [u8; 32] {
    let mut state = [0u8; 32];
    let mut initial = Sha256::new();
    initial.update(b"bsh-pbkdf-v2:");
    initial.update(salt);
    initial.update(b":");
    initial.update(password.as_bytes());
    state.copy_from_slice(&initial.finalize());

    for round in 0..PBKDF_ROUNDS {
        let mut h = Sha256::new();
        h.update(state);
        h.update(salt);
        h.update(round.to_le_bytes());
        state.copy_from_slice(&h.finalize());
    }
    state
}

/// HMAC-SHA256 construction (RFC 2104) over `v2:{nonce}:{exp_hex}`
fn compute_token_mac(secret: &str, nonce: &str, exp_hex: &str) -> String {
    let mut key_block = [0u8; 64];
    let secret_bytes = secret.as_bytes();
    if secret_bytes.len() > 64 {
        let hashed = Sha256::digest(secret_bytes);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..secret_bytes.len()].copy_from_slice(secret_bytes);
    }

    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(b"bsh-session-v2:");
    inner.update(nonce.as_bytes());
    inner.update(b":");
    inner.update(exp_hex.as_bytes());
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    hex::encode(outer.finalize())
}

fn extract_bearer(headers: &HeaderMap) -> Option<&str> {
    let auth_val = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let trimmed = auth_val.trim();
    if trimmed.len() > 7 && trimmed[..7].eq_ignore_ascii_case("bearer ") {
        Some(trimmed[7..].trim())
    } else {
        None
    }
}

fn extract_session_cookie(headers: &HeaderMap) -> Option<&str> {
    let cookie_hdr = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in cookie_hdr.split(';') {
        let trimmed = part.trim();
        if let Some(val) = trimmed.strip_prefix(SESSION_COOKIE_NAME) {
            if let Some(rest) = val.strip_prefix('=') {
                return Some(rest.trim());
            }
        }
    }
    None
}

/// Key used to rate-limit logins. The left side of `X-Forwarded-For` is client-supplied, so only the
/// last hop (appended by the proxy in front of this server) is trusted.
fn client_rate_key(headers: &HeaderMap) -> String {
    headers
        .get_all("x-forwarded-for")
        .iter()
        .next_back()
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.rsplit(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("direct-client")
        .to_string()
}

fn cookie_secure_attr() -> &'static str {
    if std::env::var("COOKIE_SECURE")
        .ok()
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
        .unwrap_or(false)
    {
        "; Secure"
    } else {
        ""
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct AuthStatusResponse {
    pub auth_enabled: bool,
    pub authenticated: bool,
}

pub async fn auth_status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Json<AuthStatusResponse> {
    Json(AuthStatusResponse {
        auth_enabled: state.auth.is_enabled(),
        authenticated: state.auth.is_request_authorized(&headers),
    })
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<LoginRequest>,
) -> Response {
    if !state.auth.is_enabled() {
        return (
            StatusCode::OK,
            Json(json!({ "authenticated": true, "auth_enabled": false })),
        )
            .into_response();
    }

    let rate_key = client_rate_key(&headers);
    if state.auth.is_rate_limited(&rate_key) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({
                "error": "Too many login attempts. Please try again in 1 minute."
            })),
        )
            .into_response();
    }

    if !state.auth.verify_password(&payload.password) {
        state.auth.record_auth_failure(&rate_key);
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Incorrect password." })),
        )
            .into_response();
    }

    state.auth.clear_auth_failures(&rate_key);
    let token = state.auth.session_token();
    let secure_attr = cookie_secure_attr();
    let cookie = format!(
        "{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={SESSION_TTL_SECS}{secure_attr}"
    );

    let mut res = (
        StatusCode::OK,
        Json(json!({ "authenticated": true, "auth_enabled": true })),
    )
        .into_response();
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        res.headers_mut().insert(header::SET_COOKIE, val);
    }
    res
}

pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    state.auth.revoke_request_tokens(&headers);
    let secure_attr = cookie_secure_attr();
    let cookie =
        format!("{SESSION_COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{secure_attr}");
    let mut res = (StatusCode::OK, Json(json!({ "authenticated": false }))).into_response();
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        res.headers_mut().insert(header::SET_COOKIE, val);
    }
    res
}

pub async fn require_auth_middleware(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    if !state.auth.is_enabled() {
        return next.run(req).await;
    }

    let path = req.uri().path();
    let is_public = matches!(
        path,
        "/health" | "/auth/status" | "/auth/login" | "/auth/logout"
    );
    if is_public {
        return next.run(req).await;
    }

    let has_bearer = extract_bearer(req.headers()).is_some();
    let rate_key = client_rate_key(req.headers());
    if has_bearer && state.auth.is_rate_limited(&rate_key) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({
                "error": "Too many authentication attempts. Please try again in 1 minute.",
                "auth_required": true
            })),
        )
            .into_response();
    }

    if state.auth.is_request_authorized(req.headers()) {
        next.run(req).await
    } else {
        if has_bearer {
            state.auth.record_auth_failure(&rate_key);
        }
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "error": "Authentication required. Please enter the password to unlock.",
                "auth_required": true
            })),
        )
            .into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_key_ignores_client_supplied_hops() {
        let mut headers = HeaderMap::new();
        assert_eq!(client_rate_key(&headers), "direct-client");
        headers.insert("x-forwarded-for", "1.2.3.4, 203.0.113.9".parse().unwrap());
        assert_eq!(client_rate_key(&headers), "203.0.113.9");
        headers.append("x-forwarded-for", "198.51.100.7".parse().unwrap());
        assert_eq!(client_rate_key(&headers), "198.51.100.7");
    }
}
