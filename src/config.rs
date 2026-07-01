use crate::error::ProxyError;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::BufReader;

/// The root configuration struct for the application.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub tls: TlsConfig,
    pub load_balancer: LoadBalancerConfig,
    pub backends: Vec<BackendServer>,
}

/// Server-specific configuration.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

/// TLS termination configuration.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct TlsConfig {
    pub cert_path: String,
    pub key_path: String,
    pub min_version: String, // Simplified for skeleton, would need parsing
    pub cipher_suites: Vec<String>, // Simplified for skeleton
}

/// Load balancer configuration.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct LoadBalancerConfig {
    pub strategy: LoadBalancerStrategy,
    #[serde(default = "default_health_check_interval")]
    pub health_check_interval_secs: u64,
    #[serde(default)]
    pub health_check_path: String,
}

fn default_health_check_interval() -> u64 {
    10
}

/// Enum for selecting the load balancing strategy.
#[derive(Debug, Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum LoadBalancerStrategy {
    RoundRobin,
    LeastConnections,
}

/// Represents a single backend server.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct BackendServer {
    pub id: String,
    pub host: String,
    pub port: u16,
    #[serde(default = "default_weight")]
    pub weight: u32,
}

fn default_weight() -> u32 {
    1
}

/// Loads the application configuration from a YAML file.
pub fn load_config(path: &str) -> Result<AppConfig, ProxyError> {
    // Open the file at the specified path.
    let file = File::open(path)?;
    // Use a buffered reader for efficiency.
    let reader = BufReader::new(file);
    // Deserialize the YAML content into the AppConfig struct.
    let config = serde_yaml::from_reader(reader)?;
    Ok(config)
}

/// Loads the application configuration from the control plane API.
pub async fn load_config_from_api(api_url: &str) -> Result<AppConfig, ProxyError> {
    let config = reqwest::get(api_url).await?.json::<AppConfig>().await?;
    Ok(config)
}