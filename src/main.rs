use blue_santa_hat::{auth::AuthConfig, build_app, db, handlers::AppState};
use std::net::SocketAddr;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "blue_santa_hat=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://blue_santa_hat.db".to_string());
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);

    let pool = db::init_db(&database_url)
        .await
        .expect("Failed to initialize SQLite database and run migrations");

    let auth = AuthConfig::from_env();
    let auth_mode = if auth.is_enabled() {
        "Password lock enabled (APP_PASSWORD)"
    } else {
        "Local open mode"
    };
    let llm_mode = blue_santa_hat::agent::detect_llm_mode();

    let state = AppState {
        pool: pool.clone(),
        auth,
    };

    let app = build_app(state);

    let addr: SocketAddr = format!("{}:{}", host, port)
        .parse()
        .expect("Invalid HOST:PORT format");

    tracing::info!(
        "Blue Santa hat v{} listening on http://{} | auth: {} | agent: {}",
        env!("CARGO_PKG_VERSION"),
        addr,
        auth_mode,
        llm_mode
    );

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind TCP listener");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("Server error");

    pool.close().await;
    tracing::info!("SQLite connection pool closed cleanly.");
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C signal handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("Failed to install SIGTERM signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("Shutdown signal received — gracefully shutting down server...");
}
