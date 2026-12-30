pub mod agent;
pub mod auth;
pub mod calendar;
pub mod db;
pub mod export;
pub mod handlers;
pub mod models;

use axum::{
    extract::Request,
    http::{header, HeaderValue, Method, StatusCode},
    middleware,
    response::{Html, IntoResponse, Response},
    routing::{get, patch, post, put},
    Router,
};
use handlers::AppState;
use std::path::{Path, PathBuf};
use tower_http::{cors::CorsLayer, services::ServeDir, trace::TraceLayer};

pub fn resolve_static_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("STATIC_DIR") {
        let p = PathBuf::from(custom.trim());
        if p.is_dir() {
            return p;
        }
    }

    let cwd_static = PathBuf::from("static");
    if cwd_static.join("index.html").is_file() {
        return cwd_static;
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [dir.join("static"), dir.join("../../static")] {
                if candidate.join("index.html").is_file() {
                    return candidate;
                }
            }
        }
    }

    let manifest_static = Path::new(env!("CARGO_MANIFEST_DIR")).join("static");
    if manifest_static.is_dir() {
        return manifest_static;
    }

    cwd_static
}

pub fn build_cors_layer() -> CorsLayer {
    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let raw = std::env::var("ALLOWED_ORIGINS")
        .unwrap_or_else(|_| format!("http://127.0.0.1:{port},http://localhost:{port}"));

    let origins: Vec<HeaderValue> = raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|s| match HeaderValue::from_str(s) {
            Ok(v) => Some(v),
            Err(_) => {
                tracing::warn!("Ignored invalid ALLOWED_ORIGINS entry: {}", s);
                None
            }
        })
        .collect();

    CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION, header::ACCEPT])
        .allow_credentials(true)
}

async fn spa_or_404_fallback(index_path: PathBuf, req: Request) -> Response {
    let path = req.uri().path();
    let last_segment = path.rsplit('/').next().unwrap_or("");
    let is_asset_request = last_segment.contains('.') && !last_segment.ends_with(".html");

    if is_asset_request || !matches!(*req.method(), Method::GET | Method::HEAD) {
        return (StatusCode::NOT_FOUND, "Not Found").into_response();
    }

    match tokio::fs::read_to_string(&index_path).await {
        Ok(html) => Html(html).into_response(),
        Err(_) => (
            StatusCode::NOT_FOUND,
            "Frontend static file (static/index.html) not found.",
        )
            .into_response(),
    }
}

pub fn build_app(state: AppState) -> Router {
    let api_router = Router::new()
        .route("/health", get(handlers::health_check))
        .route("/config", get(handlers::get_config))
        .route("/auth/status", get(auth::auth_status))
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
        .route("/2027/summary", get(handlers::get_summary))
        .route("/summary", get(handlers::get_summary))
        .route("/2027/calendar/:month", get(handlers::get_calendar_month))
        .route(
            "/calendar/:year/:month",
            get(handlers::get_calendar_year_month),
        )
        .route(
            "/projects",
            get(handlers::list_projects).post(handlers::create_project),
        )
        .route(
            "/projects/:id",
            get(handlers::get_project_detail)
                .put(handlers::update_project)
                .delete(handlers::delete_project),
        )
        .route(
            "/plans",
            get(handlers::list_plans).post(handlers::create_plan),
        )
        .route(
            "/plans/:id",
            put(handlers::update_plan).delete(handlers::delete_plan),
        )
        .route("/plans/:id/status", patch(handlers::update_plan_status))
        .route(
            "/goals",
            get(handlers::list_goals).post(handlers::create_goal),
        )
        .route(
            "/goals/:id",
            put(handlers::update_goal).delete(handlers::delete_goal),
        )
        .route("/agent/assist", post(handlers::agent_assist))
        .route(
            "/agent/history",
            get(handlers::list_agent_history).delete(handlers::clear_agent_history),
        )
        .route("/export/ics", get(handlers::export_ics))
        .route("/export/json", get(handlers::export_json))
        .route("/import/json", post(handlers::import_json))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_auth_middleware,
        ))
        .with_state(state);

    let static_dir = resolve_static_dir();
    let index_path = static_dir.join("index.html");
    let static_service = ServeDir::new(static_dir).fallback(axum::routing::any(
        move |req: Request| {
            let idx = index_path.clone();
            async move { spa_or_404_fallback(idx, req).await }
        },
    ));

    Router::new()
        .nest("/api", api_router)
        .fallback_service(static_service)
        .layer(build_cors_layer())
        .layer(TraceLayer::new_for_http())
}
