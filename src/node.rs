use std::{collections::BTreeMap, sync::Arc};

use crate::{Error, Result, path};

/// Maps iterate in lexical order, as they do in librime.
pub type NodeMap = BTreeMap<String, Node>;

/// The four Rime configuration item types. Scalars retain their lexical text.
///
/// Shared subtrees are immutable until edited. Copy-on-write keeps includes
/// cheap without letting patches modify the original resource.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Node {
    /// An explicit null value, also used for uninitialized list positions.
    #[default]
    Null,
    /// Scalar text with its decoded YAML spelling retained (for example, `001`).
    Scalar(Arc<str>),
    /// An ordered sequence of configuration items, potentially containing nulls.
    List(Arc<Vec<Node>>),
    /// A lexically ordered map with string keys.
    Map(Arc<NodeMap>),
}

impl Node {
    /// Construct a scalar without interpreting its text as a number or boolean.
    pub fn scalar(value: impl Into<Arc<str>>) -> Self {
        Self::Scalar(value.into())
    }

    /// Construct an ordered list from the supplied items.
    pub fn list(values: Vec<Self>) -> Self {
        Self::List(Arc::new(values))
    }

    /// Construct a map from the supplied string-keyed entries.
    pub fn map(values: NodeMap) -> Self {
        Self::Map(Arc::new(values))
    }

    /// Borrow the original scalar text; returns `None` for non-scalars.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Scalar(value) => Some(value),
            _ => None,
        }
    }

    /// Interpret a scalar as a case-insensitive `true` or `false`.
    /// Values such as `yes`, `1`, and non-scalars return `None`.
    pub fn as_bool(&self) -> Option<bool> {
        let value = self.as_str()?;
        if value.eq_ignore_ascii_case("true") {
            Some(true)
        } else if value.eq_ignore_ascii_case("false") {
            Some(false)
        } else {
            None
        }
    }

    /// Interpret the scalar as a signed 32-bit integer.
    ///
    /// Like Rime, decimal parsing accepts an initial numeric prefix, and a
    /// full `0x` hexadecimal scalar can represent a signed 32-bit color.
    /// Invalid or out-of-range decimal values return `None`.
    ///
    /// ```
    /// use rime_config::Node;
    /// assert_eq!(Node::scalar("0xFFFFFFFF").as_i32(), Some(-1));
    /// assert_eq!(Node::scalar("30 seconds").as_i32(), Some(30));
    /// ```
    pub fn as_i32(&self) -> Option<i32> {
        let value = self.as_str()?;
        if let Some(hex) = value.strip_prefix("0x")
            && !hex.is_empty()
            && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return u32::from_str_radix(hex, 16)
                .ok()
                .map(|number| number as i32);
        }

        let value = value.trim_start();
        let sign = usize::from(value.starts_with(['+', '-']));
        let digits = value[sign..].bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        value[..sign + digits].parse().ok()
    }

    /// Interpret the scalar as a floating-point numeric prefix.
    ///
    /// Decimal and hexadecimal float spellings, infinity, and NaN are
    /// supported. Returns `None` for non-scalars or invalid numeric input.
    /// Extreme-value rounding and overflow may differ from platform C libraries.
    pub fn as_f64(&self) -> Option<f64> {
        crate::scalar::float_prefix(self.as_str()?)
    }

    /// Borrow the items of a list; returns `None` for other node types.
    pub fn as_list(&self) -> Option<&[Self]> {
        match self {
            Self::List(values) => Some(values),
            _ => None,
        }
    }

    /// Borrow a map's entries; returns `None` for other node types.
    pub fn as_map(&self) -> Option<&NodeMap> {
        match self {
            Self::Map(values) => Some(values),
            _ => None,
        }
    }

    /// Whether this node is explicitly null. Missing paths are represented
    /// separately by `None` from [`Self::get`].
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// Whether this node is null, an empty scalar, or an empty collection.
    /// A nonempty collection containing only null values is not empty.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Null => true,
            Self::Scalar(value) => value.is_empty(),
            Self::List(values) => values.is_empty(),
            Self::Map(values) => values.is_empty(),
        }
    }

    /// Look up a Rime slash-separated path without editing the tree.
    ///
    /// An empty path or `/` selects the entire node. A leading slash is
    /// optional. List selectors include `@0` and `@last`; a missing or
    /// incompatible path returns `None`.
    ///
    /// ```
    /// use rime_config::{Node, parse_yaml};
    /// let node = parse_yaml("schema_list: [first, second]")?;
    /// assert_eq!(node.get("/schema_list/@last").and_then(Node::as_str), Some("second"));
    /// # Ok::<(), rime_config::Error>(())
    /// ```
    pub fn get(&self, key: &str) -> Option<&Self> {
        let mut node = self;
        for part in path::split(key) {
            node = if path::is_list_ref(part) {
                let list = node.as_list()?;
                list.get(path::index(part, list.len())?.position)?
            } else {
                node.as_map()?.get(part)?
            };
        }
        Some(node)
    }

    /// Replace a value or create missing containers at a Rime path.
    ///
    /// `@next` appends, while `@before N` and `@after N` insert at the
    /// corresponding list position. Editing uses copy-on-write: a failed
    /// edit leaves the original tree intact, and other clones are unaffected.
    ///
    /// # Errors
    ///
    /// Returns an error for an incompatible container type, invalid list
    /// position, or exceeded allocation limit.
    ///
    /// ```
    /// use rime_config::{Node, parse_yaml};
    /// let original = parse_yaml("list: [a, b]")?;
    /// let mut edited = original.clone();
    /// edited.set("list/@next", Node::scalar("c"))?;
    /// assert_eq!(edited.get("list/@last").and_then(Node::as_str), Some("c"));
    /// assert_eq!(original.get("list/@last").and_then(Node::as_str), Some("b"));
    /// # Ok::<(), rime_config::Error>(())
    /// ```
    pub fn set(&mut self, key: &str, value: Self) -> Result<()> {
        let mut tree = self.clone();
        *tree.edit_path(key)? = value;
        *self = tree;
        Ok(())
    }

    pub(crate) fn edit_path(&mut self, key: &str) -> Result<&mut Self> {
        let mut node = self;
        for part in path::split(key) {
            node = node.child_mut(part)?;
        }
        Ok(node)
    }

    pub(crate) fn child_mut(&mut self, key: &str) -> Result<&mut Self> {
        if path::is_list_ref(key) {
            if self.is_null() {
                *self = Self::list(Vec::new());
            }
            let Self::List(values) = self else {
                return Err(Error::Type(key.into()));
            };
            let values = Arc::make_mut(values);
            let index = path::index(key, values.len()).ok_or_else(|| Error::Path(key.into()))?;
            if index.position >= path::MAX_LIST_ITEMS {
                return Err(Error::Limit("list index"));
            }
            if index.insert {
                if values.len() >= path::MAX_LIST_ITEMS {
                    return Err(Error::Limit("list size"));
                }
                if index.position > values.len() {
                    values.resize(index.position, Self::Null);
                }
                values.insert(index.position, Self::Null);
            } else if index.position >= values.len() {
                values.resize(index.position + 1, Self::Null);
            }
            Ok(&mut values[index.position])
        } else {
            if self.is_null() {
                *self = Self::map(NodeMap::new());
            }
            let Self::Map(values) = self else {
                return Err(Error::Type(key.into()));
            };
            Ok(Arc::make_mut(values).entry(key.into()).or_default())
        }
    }
}
