//! Standalone Rime-compatible configuration data and compiler.
//!
//! No librime runtime, C ABI, or input method session is required.
//!
//! # Choosing an entry point
//!
//! - Use [`parse_yaml`] to read a YAML document as a plain [`Node`] tree.
//!   Rime directives are retained as ordinary keys, not evaluated.
//! - Use [`Compiler`] with a [`ResourceSource`] to build a logical resource,
//!   resolve includes and patches, and collect its dependencies.
//! - Use [CompilePlan] with [Compiler::compile_plan] to assemble ordered
//!   application-owned layers and patches without declaring a YAML entry point.
//! - Use [`apply_patch`] and [`Node::set`] to edit a tree without modifying
//!   other trees that share its values.
//! - Use [`emit_yaml`] to save a tree, or [`legacy_persisted_tree`] when
//!   comparing against the historical yaml-cpp output.
//!
//! # Example
//!
//! ```
//! use rime_config::{Compiler, MemorySource, Node};
//!
//! let mut source = MemorySource::default();
//! source.insert("defaults", "style: {font_point: 12, horizontal: true}");
//! source.insert("frontend", "__include: defaults:/");
//! source.insert("frontend.custom", "patch: {style/font_point: 18}");
//!
//! let compiled = Compiler::new(source).compile("frontend.yaml")?;
//! assert_eq!(compiled.root.get("style/font_point").and_then(Node::as_i32), Some(18));
//! assert!(compiled.dependencies.contains("frontend.custom"));
//! # Ok::<(), rime_config::Error>(())
//! ```
//!
//! # Compatibility
//!
//! Rime scalars are strings, not native YAML numbers or booleans. Resource
//! lookup, source compilation, and the resulting tree are separate from
//! any input engine or cache format. Engine-specific build metadata and
//! exact yaml-cpp emission behavior are outside this crate's contract.
//! The project is experimental; consult the repository's compatibility
//! record for the tested corpus and known differences.

#![deny(missing_docs)]
#![deny(rustdoc::broken_intra_doc_links)]

mod compiler;
mod error;
mod node;
mod patch;
mod path;
mod scalar;
mod source;
mod yaml;

pub use compiler::{CompileOptions, CompilePlan, CompiledConfig, Compiler};
pub use error::{Error, Result};
pub use node::{Node, NodeMap};
pub use patch::apply_patch;
pub use source::{FileSource, MemorySource, ResourceSource};
pub use yaml::{emit_yaml, legacy_persisted_tree, parse_yaml};
