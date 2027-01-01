use std::{io, path::PathBuf};

/// Configuration errors. Invalid input is never handled by panicking.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid YAML: {0}")]
    Yaml(String),
    #[error("cannot read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("invalid configuration path: {0}")]
    Path(String),
    #[error("incompatible node at {0}")]
    Type(String),
    #[error("configuration limit exceeded: {0}")]
    Limit(&'static str),
    #[error("resource not found: {0}")]
    Missing(String),
    #[error("unresolved reference: {0}")]
    Reference(String),
    #[error("circular configuration dependency: {0}")]
    Cycle(String),
}

pub type Result<T> = std::result::Result<T, Error>;
