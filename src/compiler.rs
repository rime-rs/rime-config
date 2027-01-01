//! Compile and link configuration resources without global state.
//!
//! The private draft arena preserves stable identities for pending children
//! and directive literals. Linked values use the public copy-on-write tree.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    Error, Node, Result,
    patch::{apply_patch, merge_tree},
    path,
    source::{ResourceSource, resource_id},
    yaml::{Raw, parse_raw},
};

const MAX_NODES: usize = 1_000_000;
const MAX_RESOURCES: usize = 4096;
const MAX_LINK_DEPTH: usize = 256;

/// Controls the optional built-in compatibility transformations.
///
/// The default enables automatic custom patches, schema defaults, and
/// legacy preset imports. Use [`Self::directives_only`] for just the
/// generic Rime directive language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompileOptions {
    /// Apply the implicit resource.custom:/patch? plugin.
    pub auto_patch: bool,
    /// Apply schema defaults and legacy import_preset compatibility.
    pub schema_compatibility: bool,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            auto_patch: true,
            schema_compatibility: true,
        }
    }
}

impl CompileOptions {
    /// Generic ConfigCompiler semantics without librime's builder plugins.
    pub const fn directives_only() -> Self {
        Self {
            auto_patch: false,
            schema_compatibility: false,
        }
    }
}

/// A fully linked configuration and the logical resources it depended on.
///
/// This value contains no engine runtime handles or cache paths.
#[derive(Debug, Clone)]
pub struct CompiledConfig {
    /// Compiled configuration tree before optional legacy YAML projection.
    pub root: Node,
    /// Every loaded or attempted logical resource ID (without the YAML suffix),
    /// including missing optional patches. Applications can use this set
    /// to track invalidation, but it does not include file modification times.
    pub dependencies: BTreeSet<String>,
}

// Explicit layers have a separate graph identity from normally compiled
// resources. Relative references stay in their own view; explicit named
// references still obey normal builder semantics.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum ResourceKey {
    Named(String),
    Layer(String),
}

impl ResourceKey {
    fn named(resource: &str) -> Self {
        Self::Named(resource_id(resource))
    }
    fn layer(resource: &str) -> Self {
        Self::Layer(resource_id(resource))
    }
    fn name(&self) -> &str {
        match self {
            Self::Named(name) | Self::Layer(name) => name,
        }
    }
}

#[derive(Debug, Clone)]
struct Reference {
    resource: ResourceKey,
    path: String,
    optional: bool,
}

impl Reference {
    fn parse(current: &ResourceKey, text: &str) -> Self {
        let (text, optional) = text
            .rsplit_once('?')
            .map_or((text, false), |(text, _)| (text, true));
        let (resource, path) = text.split_once(':').unwrap_or(("", text));
        Self {
            resource: if resource.is_empty() {
                current.clone()
            } else {
                ResourceKey::named(resource)
            },
            path: path.into(),
            optional,
        }
    }

    fn display(&self) -> String {
        format!("{}:{}", self.resource.name(), self.path)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct SlotId(usize);

#[derive(Debug)]
enum Value {
    Ready(Node),
    List(Vec<SlotId>),
    Map(BTreeMap<String, SlotId>),
}

#[derive(Debug, Clone)]
enum Operation {
    Include(Reference),
    Merge(Reference),
    PatchReference(Reference),
    PatchLiteral(SlotId),
}

#[derive(Debug)]
struct Slot {
    value: Value,
    children: Vec<SlotId>,
    operations: Vec<Operation>,
    next: usize,
    linked: bool,
}

impl Slot {
    fn blocking(&self) -> bool {
        self.next < self.operations.len()
    }
}

/// An ordered, application-defined configuration compilation entry point.
///
/// Layers are linked as source resources without automatic custom patches.
/// Named references in their YAML still use the normal compiler rules. The
/// plan's output ID is available to named references during linking, without
/// reading or writing a synthetic YAML file. Relative references within each
/// layer resolve against that layer itself.
///
/// Operations execute in the order in which they are added.
///
/// ```
/// use rime_config::{CompilePlan, Compiler, MemorySource, Node};
///
/// let mut source = MemorySource::default();
/// source.insert("base", "style: {font: 12, horizontal: true}");
/// source.insert("overlay", "style: {font: 14}");
/// source.insert("base.custom", "patch: {style/font: 18}");
/// let plan = CompilePlan::new("frontend")
///     .include("base")
///     .merge("overlay")
///     .patch_optional("base.custom", "patch")
///     .patch_optional("overlay.custom", "patch");
/// let config = Compiler::new(source).compile_plan(&plan)?;
/// assert_eq!(config.root.get("style/font").and_then(Node::as_i32), Some(18));
/// assert!(config.dependencies.contains("overlay.custom"));
/// # Ok::<(), rime_config::Error>(())
/// ```
#[derive(Debug, Clone)]
pub struct CompilePlan {
    output: String,
    operations: Vec<Operation>,
}

impl CompilePlan {
    /// Create an empty plan whose assembled result has the given logical ID.
    /// The ID may coincide with a raw layer's source ID.
    pub fn new(output: &str) -> Self {
        Self {
            output: resource_id(output),
            operations: Vec::new(),
        }
    }

    /// Include a required source root, retaining the accumulated map as
    /// overrides of that root (Rime's regular include semantics).
    /// Typically this is the first operation.
    #[must_use]
    pub fn include(mut self, resource: &str) -> Self {
        self.operations.push(Operation::Include(Reference {
            resource: ResourceKey::layer(resource),
            path: String::new(),
            optional: false,
        }));
        self
    }

    /// Recursively merge a required source map over the accumulated root,
    /// using Rime merge operators and literal mapping keys.
    #[must_use]
    pub fn merge(mut self, resource: &str) -> Self {
        self.operations.push(Operation::Merge(Reference {
            resource: ResourceKey::layer(resource),
            path: String::new(),
            optional: false,
        }));
        self
    }

    /// Apply a required patch map at the given Rime path in a named resource.
    #[must_use]
    pub fn patch(mut self, resource: &str, path: &str) -> Self {
        self.operations.push(Operation::PatchReference(Reference {
            resource: ResourceKey::named(resource),
            path: path.into(),
            optional: false,
        }));
        self
    }

    /// Apply a patch if its resource and path exist, like a Rime optional
    /// reference. Parse and patch errors still propagate.
    #[must_use]
    pub fn patch_optional(mut self, resource: &str, path: &str) -> Self {
        self.operations.push(Operation::PatchReference(Reference {
            resource: ResourceKey::named(resource),
            path: path.into(),
            optional: true,
        }));
        self
    }
}

/// Builds Rime resources using a caller-supplied [`ResourceSource`].
///
/// A compiler owns its provider and options. Each [`Self::compile`] call
/// creates a fresh dependency graph, so repeated calls do not reuse stale
/// linked data. It is not an input method engine.
pub struct Compiler<S> {
    source: S,
    options: CompileOptions,
}

impl<S: ResourceSource> Compiler<S> {
    /// Construct a compiler with the normal Rime builder compatibility rules.
    pub fn new(source: S) -> Self {
        Self {
            source,
            options: CompileOptions::default(),
        }
    }

    /// Construct a compiler with explicit compatibility options.
    pub fn with_options(source: S, options: CompileOptions) -> Self {
        Self { source, options }
    }

    /// Build and link a logical YAML configuration resource.
    ///
    /// IDs may be written as `default`, `default.yaml`, or
    /// `luna_pinyin.schema`. The provider receives normalized resource IDs.
    /// Every invocation uses its own dependency graph, and neither source
    /// files nor previously returned trees are modified.
    ///
    /// # Errors
    ///
    /// Returns an error on a missing required resource, invalid YAML, an
    /// incompatible patch, an unresolved dependency, or an exceeded limit.
    pub fn compile(&self, id: &str) -> Result<CompiledConfig> {
        let id = ResourceKey::named(id);
        let mut linker = self.linker();
        let slot = linker
            .load(&id)?
            .ok_or_else(|| Error::Missing(id.name().into()))?;
        self.finish(linker, slot, id.name(), false)
    }

    /// Compile a typed sequence of source layers and patches in one dependency
    /// graph. Explicit source layers bypass implicit root custom patches;
    /// all other builder rules and the resource provider remain unchanged.
    /// The assembled root does not acquire an additional automatic patch.
    ///
    /// # Errors
    ///
    /// Reports the same resource, link and patch errors as [Self::compile],
    /// plus an invalid empty output ID or excessive plan size.
    pub fn compile_plan(&self, plan: &CompilePlan) -> Result<CompiledConfig> {
        if plan.output.is_empty() {
            return Err(Error::Path(plan.output.clone()));
        }
        if plan.operations.len() > MAX_RESOURCES {
            return Err(Error::Limit("compile plan operations"));
        }
        let mut linker = self.linker();
        let id = ResourceKey::Named(plan.output.clone());
        let slot = linker.allocate(Raw::Map(Vec::new()), &id)?;
        linker.slot_mut(slot).operations = plan.operations.clone();
        linker.resources.insert(id, Some(slot));
        self.finish(linker, slot, &plan.output, true)
    }

    fn linker(&self) -> Linker<'_, S> {
        Linker {
            source: &self.source,
            options: self.options,
            arena: Vec::new(),
            resources: BTreeMap::new(),
            active: BTreeSet::new(),
        }
    }

    fn finish(
        &self,
        mut linker: Linker<'_, S>,
        slot: SlotId,
        output: &str,
        synthetic_root: bool,
    ) -> Result<CompiledConfig> {
        linker.resolve(slot)?;
        let mut root = linker.snapshot(slot)?;
        if self.options.schema_compatibility && output.ends_with(".schema") {
            linker.schema_defaults(&mut root)?;
        }
        Ok(CompiledConfig {
            root,
            dependencies: linker
                .resources
                .into_keys()
                .filter_map(|key| match key {
                    ResourceKey::Named(name) if synthetic_root && name == output => None,
                    ResourceKey::Named(name) | ResourceKey::Layer(name) => Some(name),
                })
                .collect(),
        })
    }
}

struct Linker<'a, S> {
    source: &'a S,
    options: CompileOptions,
    arena: Vec<Slot>,
    resources: BTreeMap<ResourceKey, Option<SlotId>>,
    active: BTreeSet<SlotId>,
}

impl<S: ResourceSource> Linker<'_, S> {
    fn slot(&self, id: SlotId) -> &Slot {
        &self.arena[id.0]
    }
    fn slot_mut(&mut self, id: SlotId) -> &mut Slot {
        &mut self.arena[id.0]
    }

    fn allocate(&mut self, raw: Raw, resource: &ResourceKey) -> Result<SlotId> {
        if self.arena.len() >= MAX_NODES {
            return Err(Error::Limit("configuration nodes"));
        }
        let mut children = Vec::new();
        let mut includes = Vec::new();
        let mut patches = Vec::new();
        let value = match raw {
            Raw::Null => Value::Ready(Node::Null),
            Raw::Scalar(value) => Value::Ready(Node::scalar(value)),
            Raw::List(values) => {
                for value in values {
                    children.push(self.allocate(value, resource)?);
                }
                Value::List(children.clone())
            }
            Raw::Map(values) => {
                let mut map = BTreeMap::new();
                for (key, value) in values {
                    let child = self.allocate(value, resource)?;
                    children.push(child);
                    if key == "__include"
                        && let Some(reference) = self.scalar(child)
                    {
                        includes.push(Operation::Include(Reference::parse(resource, reference)));
                    } else if key == "__patch"
                        && let Some(ops) = self.patch_operations(child, resource)
                    {
                        patches.extend(ops);
                    } else {
                        map.insert(key, child);
                    }
                }
                Value::Map(map)
            }
        };
        includes.extend(patches);
        let id = SlotId(self.arena.len());
        self.arena.push(Slot {
            value,
            children,
            operations: includes,
            next: 0,
            linked: false,
        });
        Ok(id)
    }

    fn scalar(&self, id: SlotId) -> Option<&str> {
        match &self.slot(id).value {
            Value::Ready(node) => node.as_str(),
            _ => None,
        }
    }

    fn patch_operations(&self, id: SlotId, resource: &ResourceKey) -> Option<Vec<Operation>> {
        let one = |id: SlotId| match &self.slot(id).value {
            Value::Map(_) => Some(Operation::PatchLiteral(id)),
            _ => self
                .scalar(id)
                .map(|text| Operation::PatchReference(Reference::parse(resource, text))),
        };
        match &self.slot(id).value {
            Value::List(values) => values.iter().copied().map(one).collect(),
            _ => one(id).map(|op| vec![op]),
        }
    }

    fn load(&mut self, id: &ResourceKey) -> Result<Option<SlotId>> {
        if let Some(root) = self.resources.get(id) {
            return Ok(*root);
        }
        if self.resources.len() >= MAX_RESOURCES {
            return Err(Error::Limit("resources"));
        }
        self.resources.insert(id.clone(), None);
        let Some(text) = self.source.load(id.name())? else {
            return Ok(None);
        };
        let root = self.allocate(parse_raw(&text)?, id)?;
        self.resources.insert(id.clone(), Some(root));
        if self.options.auto_patch
            && matches!(id, ResourceKey::Named(_))
            && !id.name().ends_with(".custom")
            && !self.slot(root).operations.iter().any(|op| {
                matches!(
                    op,
                    Operation::PatchLiteral(_) | Operation::PatchReference(_)
                )
            })
        {
            let base = id.name().strip_suffix(".schema").unwrap_or(id.name());
            self.slot_mut(root)
                .operations
                .push(Operation::PatchReference(Reference {
                    resource: ResourceKey::named(&format!("{base}.custom")),
                    path: "patch".into(),
                    optional: true,
                }));
        }
        Ok(Some(root))
    }

    fn snapshot(&self, root: SlotId) -> Result<Node> {
        self.snapshot_inner(root, 0)
    }

    fn snapshot_inner(&self, root: SlotId, depth: usize) -> Result<Node> {
        if depth > MAX_LINK_DEPTH {
            return Err(Error::Limit("configuration nesting"));
        }
        Ok(match &self.slot(root).value {
            Value::Ready(node) => node.clone(),
            Value::List(ids) => Node::list(
                ids.iter()
                    .map(|&id| self.snapshot_inner(id, depth + 1))
                    .collect::<Result<_>>()?,
            ),
            Value::Map(ids) => Node::map(
                ids.iter()
                    .map(|(key, &id)| Ok((key.clone(), self.snapshot_inner(id, depth + 1)?)))
                    .collect::<Result<_>>()?,
            ),
        })
    }

    fn resolve(&mut self, id: SlotId) -> Result<()> {
        if self.slot(id).linked {
            return Ok(());
        }
        if self.active.len() >= MAX_LINK_DEPTH {
            return Err(Error::Limit("link depth"));
        }
        if !self.active.insert(id) {
            return Err(Error::Cycle(format!("node {}", id.0)));
        }
        let result = self.resolve_inner(id);
        self.active.remove(&id);
        if result.is_ok() {
            self.slot_mut(id).linked = true;
        }
        result
    }

    fn resolve_inner(&mut self, id: SlotId) -> Result<()> {
        // Rime's priority order is pending children, include, patch.
        let children = self.slot(id).children.clone();
        for child in children {
            self.resolve(child)?;
        }
        while let Some(op) = self.slot(id).operations.get(self.slot(id).next).cloned() {
            match op {
                Operation::Include(reference) => {
                    if let Some(mut included) = self.reference(&reference)? {
                        let overrides = self.snapshot(id)?;
                        if let Some(map) = overrides.as_map()
                            && !map.is_empty()
                        {
                            merge_tree(&mut included, map)?;
                        }
                        self.slot_mut(id).value = Value::Ready(included);
                    }
                }
                Operation::Merge(reference) => {
                    if let Some(overlay) = self.reference(&reference)? {
                        let map = overlay
                            .as_map()
                            .ok_or_else(|| Error::Type(reference.display()))?;
                        let mut target = self.snapshot(id)?;
                        merge_tree(&mut target, map)?;
                        self.slot_mut(id).value = Value::Ready(target);
                    }
                }
                Operation::PatchReference(reference) => {
                    if let Some(patch) = self.reference(&reference)? {
                        let mut target = self.snapshot(id)?;
                        apply_patch(&mut target, &patch)?;
                        self.slot_mut(id).value = Value::Ready(target);
                    }
                }
                Operation::PatchLiteral(patch) => {
                    let patch = self.snapshot(patch)?;
                    let mut target = self.snapshot(id)?;
                    apply_patch(&mut target, &patch)?;
                    self.slot_mut(id).value = Value::Ready(target);
                }
            }
            self.slot_mut(id).next += 1;
        }
        let value = self.snapshot(id)?;
        let slot = self.slot_mut(id);
        slot.value = Value::Ready(value);
        slot.children.clear();
        Ok(())
    }

    fn reference(&mut self, reference: &Reference) -> Result<Option<Node>> {
        let Some(mut id) = self.load(&reference.resource)? else {
            return if reference.optional {
                Ok(None)
            } else {
                Err(Error::Missing(reference.resource.name().into()))
            };
        };
        let keys: Vec<_> = path::split(&reference.path).collect();
        for (position, key) in keys.iter().enumerate() {
            // librime permits best-effort traversal of a blocking ancestor
            // during a cycle, exposing its current (not yet patched) value.
            if self.slot(id).blocking() && !self.active.contains(&id) {
                let _ = self.resolve(id);
            }
            id = match &self.slot(id).value {
                Value::Ready(node) => {
                    let value = node
                        .get(&keys[position..].join("/"))
                        .filter(|v| !v.is_null())
                        .cloned();
                    return missing_reference(reference, value);
                }
                Value::List(ids) if path::is_list_ref(key) => {
                    let Some(index) = path::index(key, ids.len()) else {
                        return missing_reference(reference, None);
                    };
                    let Some(id) = ids.get(index.position) else {
                        return missing_reference(reference, None);
                    };
                    *id
                }
                Value::Map(ids) if !path::is_list_ref(key) => {
                    let Some(id) = ids.get(*key) else {
                        return missing_reference(reference, None);
                    };
                    *id
                }
                _ => return missing_reference(reference, None),
            };
        }
        self.resolve(id)?;
        let value = self.snapshot(id)?;
        missing_reference(reference, (!value.is_null()).then_some(value))
    }

    fn schema_defaults(&mut self, root: &mut Node) -> Result<()> {
        for section in ["menu", "navigator", "selector"] {
            let reference = Reference {
                resource: ResourceKey::named("default"),
                path: section.into(),
                optional: true,
            };
            if let Some(mut included) = self.reference(&reference)? {
                if let Some(map) = root.get(section).and_then(Node::as_map) {
                    merge_tree(&mut included, map)?;
                }
                root.set(section, included)?;
            }
        }
        for section in ["key_binder", "punctuator", "recognizer"] {
            let path = format!("{section}/import_preset");
            let Some(preset) = root.get(&path).filter(|node| !node.is_null()) else {
                continue;
            };
            let preset = preset.as_str().ok_or_else(|| Error::Type(path.clone()))?;
            let reference = Reference {
                resource: ResourceKey::named(preset),
                path: section.into(),
                optional: false,
            };
            let Some(mut included) = self.reference(&reference)? else {
                continue;
            };
            if let Some(local) = root.get(section) {
                let mut overrides = local.as_map().cloned().unwrap_or_default();
                if section == "key_binder"
                    && let Some(bindings) = overrides.get("bindings").cloned()
                {
                    overrides.insert("bindings/+".into(), bindings);
                    overrides.insert("bindings".into(), Node::Null);
                }
                merge_tree(&mut included, &overrides)?;
            }
            root.set(section, included)?;
        }
        Ok(())
    }
}

fn missing_reference(reference: &Reference, value: Option<Node>) -> Result<Option<Node>> {
    if value.is_none() && !reference.optional {
        Err(Error::Reference(reference.display()))
    } else {
        Ok(value)
    }
}
