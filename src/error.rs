use thiserror::Error;

/// Defines the custom error types for the entire application.
#[derive(Error, Debug)]
pub enum ProxyError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("YAML parsing error: {0}")]
    Yaml(#[from] serde_yaml::Error),

    #[error("TLS error: {0}")]
    Tls(#[from] rustls::Error),

    #[error("API request error: {0}")]
    Request(#[from] reqwest::Error),

    #[error("No healthy backend servers available")]
    NoBackendsAvailable,
}