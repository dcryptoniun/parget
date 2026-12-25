//! Shared error types for `parget-core`.

use std::path::PathBuf;
use thiserror::Error;

/// Convenience result alias for `parget-core`.
pub type Result<T> = std::result::Result<T, PargetError>;

/// Errors returned by core Parget operations.
#[derive(Debug, Error)]
pub enum PargetError {
    /// Filesystem I/O failure.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// TOML deserialization error.
    #[error("TOML parse error: {0}")]
    TomlDe(#[from] toml::de::Error),

    /// TOML serialization error.
    #[error("TOML serialize error: {0}")]
    TomlSer(#[from] toml::ser::Error),

    /// JSON serialization/deserialization error.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// ZIP container error.
    #[error("archive error: {0}")]
    Zip(#[from] zip::result::ZipError),

    /// Invalid or malformed `.pg*` package.
    #[error("invalid package: {0}")]
    InvalidPackage(String),

    /// Path traversal or unsafe archive entry detected.
    #[error("unsafe archive path rejected: {0}")]
    UnsafePath(String),

    /// Archive exceeds configured safety limits.
    #[error("archive limit exceeded: {0}")]
    ArchiveLimit(String),

    /// Update signature or digest verification failed.
    #[error("update verification failed: {0}")]
    VerificationFailed(String),

    /// Requested profile or resource was not found.
    #[error("not found: {0}")]
    NotFound(String),

    /// Missing file path error.
    #[error("file not found: {0}")]
    FileNotFound(PathBuf),

    /// Invalid semantic version string.
    #[error("invalid version '{0}'")]
    InvalidVersion(String),

    /// Configuration validation error.
    #[error("invalid configuration: {0}")]
    InvalidConfig(String),
}
