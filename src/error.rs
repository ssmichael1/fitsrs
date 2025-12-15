use std::io;

use thiserror::Error;

/// Result alias for the crate.
pub type FitsResult<T> = Result<T, FitsError>;

/// Unified error enumeration for FITS operations.
#[derive(Debug, Error)]
pub enum FitsError {
    /// Wraps lower-level I/O failures.
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    /// Raised when a header card does not conform to the FITS grammar.
    #[error("header syntax error: {0}")]
    HeaderSyntax(String),

    /// Emitted when validation detects a rule violation (e.g., duplicate keywords).
    #[error("validation error: {0}")]
    Validation(String),

    /// Returned when the implementation does not yet support a feature.
    #[error("unsupported feature: {0}")]
    Unsupported(String),

    /// Indicates a checksum mismatch for a header or data block.
    #[error("checksum mismatch")]
    Checksum,
}
