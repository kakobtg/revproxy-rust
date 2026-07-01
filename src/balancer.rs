use crate::config::{BackendServer, LoadBalancerStrategy};
use crate::error::ProxyError;
use std::sync::{atomic::{AtomicUsize, Ordering}, Arc};
use std::time::Duration;
use tokio::sync::{broadcast, RwLock};
use tracing::{info, warn};

/// Represents a backend server along with its current health status.
#[derive(Debug)]
pub struct BackendState {
    pub server: BackendServer,
    pub is_healthy: bool,
    // An atomic counter for tracking the number of active connections.
    pub active_connections: AtomicUsize,
}

/// Manages the pool of backend servers and the load balancing logic.
/// It is designed to be cloneable and thread-safe.
#[derive(Debug)]
pub struct BackendPool {
    strategy: LoadBalancerStrategy,
    health_check_path: String,
    backends: Arc<RwLock<Vec<BackendState>>>,
    // State for Round Robin
    round_robin_counter: AtomicUsize,
    // State for Least Connections would go here, e.g., connection counts.
}

impl BackendPool {
    /// Creates a new `BackendPool`.
    pub fn new(
        strategy: LoadBalancerStrategy,
        health_check_path: String,
        backends: Vec<BackendServer>,
    ) -> Self {
        let backend_states = backends
            .into_iter()
            .map(|server| BackendState {
                server,
                is_healthy: false, // Start as unhealthy, health check will update.
                active_connections: AtomicUsize::new(0),
            })
            .collect();

        Self {
            strategy,
            health_check_path,
            backends: Arc::new(RwLock::new(backend_states)),
            round_robin_counter: AtomicUsize::new(0),
        }
    }

    /// Selects the next backend server based on the configured load balancing strategy.
    ///
    /// This method will be called for each incoming connection that needs to be proxied.
    pub async fn get_next_backend(&self) -> Result<BackendServer, ProxyError> {
        match self.strategy {
            LoadBalancerStrategy::RoundRobin => self.round_robin().await,
            LoadBalancerStrategy::LeastConnections => self.least_connections().await,
        }
    }

    /// Implements the Round Robin load balancing strategy.
    async fn round_robin(&self) -> Result<BackendServer, ProxyError> {
        let backends = self.backends.read().await;
        let healthy_backends: Vec<&BackendState> = backends
            .iter()
            .filter(|b| b.is_healthy)
            .collect();

        if healthy_backends.is_empty() {
            return Err(ProxyError::NoBackendsAvailable);
        }

        // Atomically increment the counter and get the previous value.
        let index = self.round_robin_counter.fetch_add(1, Ordering::Relaxed);
        let backend_state = healthy_backends[index % healthy_backends.len()];

        // Also increment the connection count for consistency with other strategies.
        backend_state.active_connections.fetch_add(1, Ordering::Relaxed);

        Ok(backend_state.server.clone())
    }

    /// Implements the Least Connections load balancing strategy.
    async fn least_connections(&self) -> Result<BackendServer, ProxyError> {
        let backends_guard = self.backends.read().await;
        
        let best_backend = backends_guard
            .iter()
            .filter(|b| b.is_healthy)
            .min_by_key(|b| b.active_connections.load(Ordering::Relaxed));

        if let Some(backend_state) = best_backend {
            // Increment the connection count for the chosen backend.
            backend_state.active_connections.fetch_add(1, Ordering::Relaxed);
            Ok(backend_state.server.clone())
        } else {
            Err(ProxyError::NoBackendsAvailable)
        }
    }

    /// Decrements the active connection count for a given backend.
    pub async fn decrement_connection_count(&self, backend_id: &str) {
        let backends_guard = self.backends.read().await;
        if let Some(backend_state) = backends_guard.iter().find(|b| b.server.id == backend_id) {
            backend_state.active_connections.fetch_sub(1, Ordering::Relaxed);
        }
    }

    /// Spawns a background task to periodically check the health of backend servers.
    pub fn spawn_health_checker(
        self: Arc<Self>,
        interval_duration: Duration,
        mut shutdown_rx: broadcast::Receiver<()>,
    ) {
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(interval_duration);
            info!("Health checker started with interval: {:?}", interval_duration);

            // Perform an initial health check immediately on startup.
            self.check_all_backends().await;

            loop {
                tokio::select! {
                    _ = interval.tick() => {
                        self.check_all_backends().await;
                    },
                    _ = shutdown_rx.recv() => {
                        info!("Health checker received shutdown signal. Stopping.");
                        break;
                    }
                }
            }
        });
    }

    /// Performs a health check on all backend servers.
    async fn check_all_backends(&self) {
        let mut backends = self.backends.write().await;

        for backend_state in backends.iter_mut() {
            let addr = format!("{}:{}", backend_state.server.host, backend_state.server.port);
            let was_healthy = backend_state.is_healthy;
            
            let health_check_result = if self.health_check_path.is_empty() {
                // Original TCP-only health check.
                tokio::net::TcpStream::connect(&addr).await.map(|_| ()).map_err(|e| e.into())
            } else {
                // HTTP health check.
                let url = format!("http://{}{}", addr, self.health_check_path);
                match reqwest::get(&url).await {
                    Ok(response) if response.status().is_success() => Ok(()),
                    Ok(response) => Err(ProxyError::Io(std::io::Error::new(
                        std::io::ErrorKind::Other,
                        format!("Health check failed with status: {}", response.status()),
                    ))),
                    Err(e) => Err(e.into()),
                }
            };
            let is_now_healthy = health_check_result.is_ok();
            backend_state.is_healthy = is_now_healthy;

            if was_healthy && !is_now_healthy {
                warn!("Backend '{}' at {} is now UNHEALTHY", backend_state.server.id, addr);
            } else if !was_healthy && is_now_healthy {
                info!("Backend '{}' at {} is now HEALTHY", backend_state.server.id, addr);
            } else if !is_now_healthy {
                // If it was unhealthy and still is, log the connection error for diagnostics.
                if let Err(e) = health_check_result {
                    warn!("Health check failed for backend '{}' at {}: {}", backend_state.server.id, addr, e);
                }
            }
        }
    }
}