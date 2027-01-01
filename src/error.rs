use std::{io, path::PathBuf};

/// Errors reported while parsing, compiling, loading, or editing configuration.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The YAML syntax, representation, or requested legacy emission is invalid.
    #[error("invalid YAML: {0}")]
    Yaml(String),
    /// A resource could not be read from the filesystem.
    #[error("cannot read {path}: {source}")]
    Io {
        /// Path of the resource being read.
        path: PathBuf,
        /// Underlying filesystem or text-decoding error.
        #[source]
        source: io::Error,
    },
    /// An invalid resource or node path, including an invalid list position.
    #[error("invalid configuration path: {0}")]
    Path(String),
    /// An operation is incompatible with the existing node or patch type.
    #[error("incompatible node at {0}")]
    Type(String),
    /// A resource, nesting, allocation, or expansion limit was exceeded.
    #[error("configuration limit exceeded: {0}")]
    Limit(&'static str),
    /// A required logical resource could not be located.
    #[error("resource not found: {0}")]
    Missing(String),
    /// A required reference within a resource could not be resolved.
    #[error("unresolved reference: {0}")]
    Reference(String),
    /// The compiler detected a dependency cycle it could not resolve.
    #[error("circular configuration dependency: {0}")]
    Cycle(String),
}

/// Convenience result alias for fallible configuration operations.
pub type Result<T> = std::result::Result<T, Error>;
