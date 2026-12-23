//! Loads the certificate for `wss://`.

use std::fs::File;
use std::io::{self, BufReader};
use std::sync::Arc;

use tokio_rustls::TlsAcceptor;

use crate::config::TlsConfig;

/// Loads a PEM certificate chain and private key into a [`TlsAcceptor`] using the pure-Rust
/// `ring` cryptographic provider.
pub fn load_tls_acceptor(tls: &TlsConfig) -> io::Result<TlsAcceptor> {
    let cert_file = File::open(&tls.cert_path).map_err(|err| {
        io::Error::new(
            err.kind(),
            format!(
                "failed to open TLS certificate '{}': {err}",
                tls.cert_path.display()
            ),
        )
    })?;
    let mut cert_reader = BufReader::new(cert_file);
    let certs: Vec<_> = rustls_pemfile::certs(&mut cert_reader)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "failed to parse PEM certificates from '{}': {err}",
                    tls.cert_path.display()
                ),
            )
        })?;
    if certs.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("no PEM certificates found in '{}'", tls.cert_path.display()),
        ));
    }

    let key_file = File::open(&tls.key_path).map_err(|err| {
        io::Error::new(
            err.kind(),
            format!(
                "failed to open TLS private key '{}': {err}",
                tls.key_path.display()
            ),
        )
    })?;
    let mut key_reader = BufReader::new(key_file);
    let key = rustls_pemfile::private_key(&mut key_reader)
        .map_err(|err| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "failed to parse PEM private key from '{}': {err}",
                    tls.key_path.display()
                ),
            )
        })?
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("no PEM private key found in '{}'", tls.key_path.display()),
            )
        })?;

    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let server_config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|err| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("failed to configure TLS protocol versions: {err}"),
            )
        })?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|err| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid TLS certificate/key pair: {err}"),
            )
        })?;

    Ok(TlsAcceptor::from(Arc::new(server_config)))
}
