use revproxy::balancer::BackendPool;
use revproxy::config;
use revproxy::error::ProxyError;
use revproxy::proxy::ProxyServer;
use revproxy::tls;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;
use tracing::{error, info};
use tracing_subscriber::FmtSubscriber;

#[tokio::main]
async fn main() -> Result<(), ProxyError> {
    // Initialize tracing subscriber for logging
    FmtSubscriber::builder().with_max_level(tracing::Level::INFO).init();

    // The URL of the control plane service.
    let control_plane_url = "http://127.0.0.1:9000/config";
    
    // 1. Load configuration
    let app_config = config::load_config_from_api(control_plane_url).await?;

    // 2. Initialize TLS
    let tls_acceptor = tls::create_tls_acceptor(&app_config.tls)?;

    // 3. Initialize the backend pool for load balancing
    let backend_pool = Arc::new(BackendPool::new(
        app_config.load_balancer.strategy,
        app_config.load_balancer.health_check_path.clone(),
        app_config.backends.clone(),
    ));

    // Create a channel for shutdown signals.
    let (shutdown_tx, _) = broadcast::channel(1);

    // 4. Spawn the health checker with a shutdown receiver.
    backend_pool.clone().spawn_health_checker(
        Duration::from_secs(app_config.load_balancer.health_check_interval_secs),
        shutdown_tx.subscribe(),
    );

    // 5. Create and run the proxy server.
    let server = ProxyServer::new(app_config, tls_acceptor, backend_pool);
    
    // Run the server and listen for the shutdown signal concurrently.
    tokio::select! {
        res = server.run(shutdown_tx.subscribe()) => {
            if let Err(e) = res {
                error!("Server error: {}", e);
            }
        },
        _ = tokio::signal::ctrl_c() => {
            info!("Shutdown signal received. Shutting down gracefully.");
            // The broadcast channel will notify all subscribers.
            let _ = shutdown_tx.send(());
        }
    }

    info!("Proxy server has shut down.");
    Ok(())
}
