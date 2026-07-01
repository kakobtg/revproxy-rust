use crate::config::TlsConfig;
use crate::error::ProxyError;
use rustls::version::{TLS12, TLS13};
use rustls::{ServerConfig, SupportedProtocolVersion};
use rustls_pemfile::{certs, private_key};
use std::fs::File;
use std::io::{self, BufReader};
use std::sync::Arc;
use tokio_rustls::TlsAcceptor;

/// Creates a TLS acceptor from the given TLS configuration.
///
/// This involves loading the certificate and private key, and configuring
/// the server-side TLS session.
pub fn create_tls_acceptor(config: &TlsConfig) -> Result<TlsAcceptor, ProxyError> {
    // Load the server certificate chain.
    let cert_file = File::open(&config.cert_path)?;
    let mut cert_reader = BufReader::new(cert_file);
    // The `certs` function returns an iterator of `Result`s. We need to `collect`
    // them into a `Result<Vec<_>, _>` before we can use the `?` operator.
    let cert_chain = certs(&mut cert_reader).collect::<Result<Vec<_>, _>>()?;

    // Load the server's private key.
    let key_file = File::open(&config.key_path)?;
    let mut key_reader = BufReader::new(key_file);

    // Find the first private key in the file.
    let key_der = private_key(&mut key_reader)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "No private key found in file"))?;

    // Parse the TLS version from the config string.
    let versions: &[&'static SupportedProtocolVersion] = match config.min_version.as_str() {
        "tls1.2" => &[&TLS12, &TLS13],
        "tls1.3" => &[&TLS13],
        _ => &[&TLS12, &TLS13], // Default to a secure set
    };

    // Build the rustls ServerConfig.
    // We are not performing client certificate validation.
    let config_builder = ServerConfig::builder_with_protocol_versions(versions)
        .with_no_client_auth()
        .with_single_cert(cert_chain, key_der)?;

    // Wrap the configuration in an Arc and create the TlsAcceptor.
    let acceptor = TlsAcceptor::from(Arc::new(config_builder));

    Ok(acceptor)
}