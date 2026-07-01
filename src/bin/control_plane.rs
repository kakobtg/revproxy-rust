use axum::{routing::get, Json, Router};
use revproxy::config::{load_config, AppConfig};
use sqlx::{sqlite::{SqlitePool, SqlitePoolOptions}, Error as SqlxError};
use std::sync::Arc;
use tracing::info;
use tracing_subscriber::FmtSubscriber;

/// The shared state for our control plane, holding the application config.
struct AppState {
    db_pool: SqlitePool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    FmtSubscriber::builder()
        .with_max_level(tracing::Level::INFO)
        .init();

    // Connect to the SQLite database.
    info!("Connecting to the database...");
    let db_pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect("sqlite://revproxy.db?mode=rwc")
        .await?;
    info!("Database connection successful.");

    // Run database migrations.
    info!("Running database migrations...");
    sqlx::migrate!()
        .run(&db_pool)
        .await?;
    info!("Database migrations completed.");

    // Seed the database from config.yaml if it's empty.
    seed_database(&db_pool).await?;

    let shared_state = Arc::new(AppState { db_pool });

    // Build our application with a single route.
    let app = Router::new()
        .route("/config", get(get_config_handler))
        .route("/health", get(|| async { "OK" }))
        .with_state(shared_state);

    // Run the server.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:9000")
        .await?;
    info!("Control plane listening on http://127.0.0.1:9000");
    axum::serve(listener, app).await?;

    Ok(())
}

/// Handler to serve the current configuration as JSON.
async fn get_config_handler(
    axum::extract::State(state): axum::extract::State<Arc<AppState>>,
) -> Result<Json<AppConfig>, axum::http::StatusCode> {
    let result: Result<(String, String, String, String), SqlxError> =
        sqlx::query_as("SELECT server_config, tls_config, load_balancer_config, backends FROM configuration WHERE id = 1")
            .fetch_one(&state.db_pool)
            .await;

    let row = match result {
        Ok(row) => row,
        Err(SqlxError::RowNotFound) => {
            tracing::error!("Configuration not found in the database.");
            return Err(axum::http::StatusCode::NOT_FOUND);
        }
        Err(e) => {
            tracing::error!("Failed to fetch configuration from database: {}", e);
            return Err(axum::http::StatusCode::INTERNAL_SERVER_ERROR);
        }
    };

    let app_config = AppConfig {
        server: serde_json::from_str(&row.0).map_err(|e| { tracing::error!("Failed to parse server config: {}", e); axum::http::StatusCode::INTERNAL_SERVER_ERROR })?,
        tls: serde_json::from_str(&row.1).map_err(|e| { tracing::error!("Failed to parse tls config: {}", e); axum::http::StatusCode::INTERNAL_SERVER_ERROR })?,
        load_balancer: serde_json::from_str(&row.2).map_err(|e| { tracing::error!("Failed to parse load_balancer config: {}", e); axum::http::StatusCode::INTERNAL_SERVER_ERROR })?,
        backends: serde_json::from_str(&row.3).map_err(|e| { tracing::error!("Failed to parse backends config: {}", e); axum::http::StatusCode::INTERNAL_SERVER_ERROR })?,
    };

    Ok(Json(app_config))
}

/// Seeds the database with the initial config from `config.yaml` if the table is empty.
async fn seed_database(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM configuration")
        .fetch_one(pool)
        .await?;

    if count.0 == 0 {
        info!("Database is empty. Seeding from config.yaml...");
        let initial_config = load_config("config.yaml").expect("Failed to load config.yaml for seeding");

        let server_config = serde_json::to_string(&initial_config.server).expect("Failed to serialize server config");
        let tls_config = serde_json::to_string(&initial_config.tls).expect("Failed to serialize tls config");
        let load_balancer_config = serde_json::to_string(&initial_config.load_balancer).expect("Failed to serialize load balancer config");
        let backends = serde_json::to_string(&initial_config.backends).expect("Failed to serialize backends");

        sqlx::query(
            "INSERT INTO configuration (id, server_config, tls_config, load_balancer_config, backends) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(1)
        .bind(server_config)
        .bind(tls_config)
        .bind(load_balancer_config)
        .bind(backends)
        .execute(pool)
        .await?;
        info!("Database seeded successfully.");
    }
    Ok(())
}