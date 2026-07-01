use axum::{routing::get, Json, Router};
use revproxy::config::{load_config, AppConfig};
use std::sync::Arc;
use tracing::info;
use tracing_subscriber::FmtSubscriber;

/// The shared state for our control plane, holding the application config.
struct AppState {
    config: AppConfig,
}

#[tokio::main]
async fn main() {
    // Initialize logging
    FmtSubscriber::builder()
        .with_max_level(tracing::Level::INFO)
        .init();

    // Load the configuration from the YAML file.
    let config = load_config("config.yaml").expect("Failed to load config.yaml");
    let shared_state = Arc::new(AppState { config });

    // Build our application with a single route.
    let app = Router::new()
        .route("/config", get(get_config_handler))
        .with_state(shared_state);

    // Run the server.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:9000")
        .await
        .unwrap();
    info!("Control plane listening on http://127.0.0.1:9000");
    axum::serve(listener, app).await.unwrap();
}

/// Handler to serve the current configuration as JSON.
async fn get_config_handler(axum::extract::State(state): axum::extract::State<Arc<AppState>>) -> Json<AppConfig> {
    Json(state.config.clone())
}