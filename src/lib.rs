//! Rime-compatible configuration data and compiler.
//!
//! This crate does not initialize or link the Rime input engine.

mod compiler;
mod error;
mod node;
mod patch;
mod path;
mod scalar;
mod source;
mod yaml;

pub use compiler::{CompileOptions, CompiledConfig, Compiler};
pub use error::{Error, Result};
pub use node::{Node, NodeMap};
pub use patch::apply_patch;
pub use source::{FileSource, MemorySource, ResourceSource};
pub use yaml::{emit_yaml, legacy_persisted_tree, parse_yaml};
