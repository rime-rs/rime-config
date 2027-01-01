use std::{
    collections::BTreeMap,
    fs, io,
    path::{Component, Path, PathBuf},
};

use crate::{Error, Result};

/// A provider of logical Rime YAML resources. Does not access compiled
/// caches or initialize an engine.
pub trait ResourceSource {
    /// Return the UTF-8 YAML document for a logical resource ID (without the
    /// final `.yaml` suffix), or `Ok(None)` if it does not exist.
    ///
    /// The compiler uses missing-resource results to handle optional
    /// references. Return an error for unreadable or invalid resources.
    ///
    /// # Errors
    ///
    /// Providers may report IO, decoding, path, or other source errors.
    fn load(&self, resource: &str) -> Result<Option<String>>;
}

pub(crate) fn resource_id(resource: &str) -> String {
    let resource = resource.replace('\\', "/");
    resource
        .strip_suffix(".yaml")
        .unwrap_or(&resource)
        .to_owned()
}

/// In-memory resource provider for embedders and differential fixtures.
#[derive(Debug, Default, Clone)]
pub struct MemorySource {
    resources: BTreeMap<String, String>,
}

impl MemorySource {
    /// Set or replace a source document under its normalized resource ID.
    /// The argument may include the final `.yaml` suffix.
    pub fn insert(&mut self, resource: &str, text: impl Into<String>) {
        self.resources.insert(resource_id(resource), text.into());
    }
}

impl ResourceSource for MemorySource {
    fn load(&self, resource: &str) -> Result<Option<String>> {
        Ok(self.resources.get(&resource_id(resource)).cloned())
    }
}

/// Load YAML from the user directory first, then the shared directory. An
/// existing but unreadable user file is an error, not a reason to fall back.
///
/// Paths are resolved lexically under the supplied directories, and absolute
/// or parent-relative logical resource IDs are rejected. This provider is
/// not a filesystem sandbox for symlinks or other filesystem indirection.
#[derive(Debug, Clone)]
pub struct FileSource {
    user: PathBuf,
    shared: PathBuf,
}

impl FileSource {
    /// Construct the provider, with the user directory taking precedence.
    /// Paths are read at compile time; this constructor does not perform IO.
    pub fn new(user: impl Into<PathBuf>, shared: impl Into<PathBuf>) -> Self {
        Self {
            user: user.into(),
            shared: shared.into(),
        }
    }
}

fn find_file(root: &Path, name: &Path) -> Result<Option<String>> {
    let path = root.join(name);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::Io { path, source }),
    }
}

impl ResourceSource for FileSource {
    fn load(&self, resource: &str) -> Result<Option<String>> {
        let resource = resource_id(resource);
        let name = PathBuf::from(format!("{resource}.yaml"));
        // Resource providers are the IO boundary. Do not interpret external
        // absolute paths or parent traversal from untrusted YAML.
        if resource.is_empty()
            || name
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err(Error::Path(resource));
        }
        if let Some(text) = find_file(&self.user, &name)? {
            return Ok(Some(text));
        }
        find_file(&self.shared, &name)
    }
}
