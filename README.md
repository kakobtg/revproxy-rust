# RevProxy: A Reverse Proxy and Load Balancer in Rust

`RevProxy` is a simple, educational implementation of a TCP reverse proxy and load balancer written in Rust. It is designed to be observable, configurable, and demonstrate several core concepts of network services.

## Features

- **Dynamic Configuration**: The proxy fetches its configuration from a separate control plane, allowing for decoupled management.
- **TLS Termination**: Handles incoming TLS traffic, decrypts it, and forwards it as plain TCP to backend services.
- **Load Balancing**: Distributes traffic across multiple backend servers.
  - **Round Robin**: Distributes requests sequentially among the available backends.
  - **Least Connections**: Forwards requests to the backend with the fewest active connections.
- **Backend Health Checking**: Periodically checks the health of backend servers and removes unhealthy ones from the rotation.
- **Graceful Shutdown**: Responds to `Ctrl+C` signals to shut down cleanly, allowing in-flight requests to complete.

## Architecture

The system is composed of two main binaries and a configuration file:

1.  **Reverse Proxy (`revproxy`)**: This is the main data plane component. It listens for incoming TLS connections, fetches its configuration from the control plane on startup, and proxies traffic to the configured backend servers according to the chosen load balancing strategy.

2.  **Control Plane (`control_plane`)**: A lightweight HTTP server built with `axum`. On startup, it reads the `config.yaml` file and uses it to populate an in-memory database. It then serves this configuration as a JSON object to any proxy instance that requests it. This design decouples the proxy from the static configuration file and provides a foundation for more dynamic configuration management in the future.

3.  **Configuration (`config.yaml`)**: A YAML file that acts as the single source of truth for the entire system. It defines the proxy's listening address, TLS settings, load balancing strategy, and the list of backend servers.

## Code Structure

The project's logic is organized into several key modules:

- **`main.rs` (`revproxy` binary)**
  - The entry point for the reverse proxy.
  - Initializes logging and the graceful shutdown handler.
  - Fetches the `AppConfig` from the control plane.
  - Creates the `BackendPool` for load balancing.
  - Spawns the health checker task.
  - Binds to the configured TCP port and enters the main loop, accepting new connections and spawning a task for each one.

- **`control_plane.rs` (`control_plane` binary)**
  - The entry point for the control plane server.
  - Initializes an in-memory SQLite database and runs migrations.
  - On first run, it seeds the database by reading `config.yaml`.
  - Uses the `axum` web framework to define a `/config` route that serves the configuration from the database as JSON.

- **`config.rs`**
  - Defines the Rust structs (`AppConfig`, `TlsConfig`, `BackendServer`, etc.) that mirror the structure of `config.yaml`.
  - Uses `serde` for deserializing the YAML file into the configuration structs.

- **`balancer.rs`**
  - Contains the `BackendPool` struct, the heart of the load balancing and health checking logic.
  - `BackendPool` holds a thread-safe list (`Arc<RwLock<Vec<BackendState>>>`) of backend servers and their health status.
  - The `get_next_backend` method implements the logic for selecting a server based on the configured `LoadBalancerStrategy`.
    - **Round Robin**: Uses an `AtomicUsize` counter to cycle through the list of healthy backends.
    - **Least Connections**: Iterates through the healthy backends to find the one with the minimum value for `active_connections`.
  - The `spawn_health_checker` method runs a background task that periodically performs health checks against the `health_check_path` of each backend.

- **`proxy.rs`**
  - Contains the `handle_connection` function, which is the core logic for a single client connection.
  - It accepts a raw TCP stream, performs the TLS handshake using the `TlsAcceptor`, and then enters the proxying loop.
  - It calls `BackendPool::get_next_backend` to select a target server.
  - It establishes a plain TCP connection to the chosen backend.
  - `tokio::io::copy_bidirectional` is used to efficiently proxy data in both directions between the client and the backend.
  - It decrements the active connection count on the backend when the connection is closed.

- **`tls.rs`**
  - The `create_tls_acceptor` function is responsible for setting up the TLS context.
  - It reads the certificate and private key files from the paths specified in the configuration.
  - It configures the `rustls::ServerConfig` with the appropriate TLS protocol versions and certificates.
  - It returns a `TlsAcceptor` which is used by `handle_connection` to perform the TLS handshake.

- **`error.rs`**
  - Defines the project's custom `ProxyError` enum, providing a unified way to handle different kinds of errors (I/O, TLS, configuration, etc.).

## How to Build and Run

### Prerequisites

- Rust 1.65 or later
- OpenSSL (for generating test certificates)
- Python 3 (for the dummy backend server)

### Build

Build the release binaries for the proxy and the control plane:

```bash
cargo build --release
```

The binaries will be located in `target/release/revproxy` and `target/release/control_plane`.

### Run the Demo

For a complete walkthrough on how to run the proxy with dummy backend servers, please see **demo.md**.

## Future Improvements

- **Hot Reloading**: Implement a mechanism for the proxy to dynamically reload its configuration from the control plane without restarting.
- **More Strategies**: Add more advanced load balancing strategies like Weighted Round Robin, IP Hash, or Least Response Time.
- **Metrics & Observability**: Integrate with a metrics library like `metrics` or `prometheus` to expose internal stats (active connections, request rates, backend health, etc.).
- **HTTP-Aware Proxying**: Currently, the proxy operates at the TCP layer. It could be extended to parse HTTP requests to enable path-based routing, header manipulation, and other L7 features.
- **WebSockets Support**: Ensure WebSocket connections can be proxied correctly.

---

*This project was created for educational purposes to explore concepts in networking, concurrency, and systems design with Rust.*