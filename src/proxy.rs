use crate::balancer::BackendPool;
use crate::config::AppConfig;
use crate::error::ProxyError;
use std::sync::Arc;
use tokio::io::{self, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;
use tokio::sync::broadcast;
use tracing::{debug, error, info};

/// The main proxy server structure.
///
/// It holds the server configuration, the TLS acceptor for handling
/// encrypted connections, and the backend pool for load balancing.
pub struct ProxyServer {
    config: Arc<AppConfig>,
    acceptor: TlsAcceptor,
    pool: Arc<BackendPool>,
}

impl ProxyServer {
    /// Creates a new `ProxyServer` instance.
    pub fn new(config: AppConfig, acceptor: TlsAcceptor, pool: Arc<BackendPool>) -> Self {
        Self {
            config: Arc::new(config),
            acceptor,
            pool,
        }
    }

    /// Runs the main proxy server loop.
    ///
    /// Listens for incoming TCP connections and spawns a new task to handle each one.
    pub async fn run(&self, mut shutdown_rx: broadcast::Receiver<()>) -> Result<(), ProxyError> {
        let addr = format!("{}:{}", self.config.server.host, self.config.server.port);
        let listener = TcpListener::bind(&addr).await?;
        info!("Proxy server listening on https://{}", addr);

        loop {
            // Use tokio::select! to listen for connections and the shutdown signal.
            let (stream, client_addr) = tokio::select! {
                res = listener.accept() => {
                    match res {
                        Ok(result) => result,
                        Err(e) => {
                            error!("Failed to accept connection: {}", e);
                            continue;
                        }
                    }
                },
                _ = shutdown_rx.recv() => {
                    // Shutdown signal received.
                    info!("Stopping to accept new connections.");
                    break;
                }
            };

            info!("Accepted connection from: {}", client_addr);

            // To handle the connection in a new task, we need to clone the
            // resources that the task will own.
            let acceptor = self.acceptor.clone();
            let pool = self.pool.clone();

            tokio::spawn(async move {
                // The actual connection handling logic will go here.
                // For now, we'll just log any errors that occur.
                if let Err(e) = Self::handle_connection(acceptor, pool, stream).await {
                    // This is a common and benign error when a client (like curl) closes
                    // the connection without a proper TLS shutdown handshake.
                    // We can log it at a lower level to avoid noise.
                    if let ProxyError::Io(io_err) = &e {
                        if io_err.kind() == io::ErrorKind::UnexpectedEof {
                            debug!(
                                "Connection from {} closed without TLS close_notify: {}",
                                client_addr, io_err
                            );
                            return;
                        }
                    }

                    error!("Error handling connection from {}: {}", client_addr, e);
                }
            });
        }

        Ok(())
    }

    /// Handles a single incoming TCP connection.
    ///
    /// This function will perform the TLS handshake and then proxy the data
    /// between the client and a selected backend server.
    async fn handle_connection(
        acceptor: TlsAcceptor,
        pool: Arc<BackendPool>,
        stream: TcpStream,
    ) -> Result<(), ProxyError> {
        // Perform the TLS handshake. The `accept` method from `tokio_rustls`
        // will wrap the raw TCP stream and handle the TLS negotiation.
        let mut tls_stream = acceptor.accept(stream).await?;
        info!("TLS handshake completed successfully");

        // 1. Select a backend from the pool. Handle the case where none are available.
        let backend = match pool.get_next_backend().await {
            Ok(backend) => backend,
            Err(ProxyError::NoBackendsAvailable) => {
                // If no backends are healthy, send a 503 Service Unavailable response.
                let response = b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n";
                tls_stream.write_all(response).await?;
                tls_stream.shutdown().await?; // Gracefully close the connection.
                return Err(ProxyError::NoBackendsAvailable); // Return the error to be logged.
            }
            Err(e) => return Err(e), // Propagate other errors.
        };

        let backend_addr = format!("{}:{}", backend.host, backend.port);
        info!("Forwarding connection to backend: {} ({})", backend.id, backend_addr);

        // 2. Connect to the backend.
        let mut backend_stream = TcpStream::connect(&backend_addr).await?;
        info!("Successfully connected to backend: {}", backend.id);
        
        // 3. Copy data bidirectionally between the client and the backend.
        let (client_to_backend, backend_to_client) =
            io::copy_bidirectional(&mut tls_stream, &mut backend_stream).await?;

        debug!(
            "Connection closed. Bytes transferred: {} (client -> backend), {} (backend -> client)",
            client_to_backend, backend_to_client
        );

        // Decrement the connection count for the backend that was used.
        pool.decrement_connection_count(&backend.id).await;

        Ok(())
    }
}