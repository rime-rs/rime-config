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
    #[default]
    Null,
    Scalar(Arc<str>),
    List(Arc<Vec<Node>>),
    Map(Arc<NodeMap>),
}

impl Node {
    pub fn scalar(value: impl Into<Arc<str>>) -> Self {
        Self::Scalar(value.into())
    }

    pub fn list(values: Vec<Self>) -> Self {
        Self::List(Arc::new(values))
    }

    pub fn map(values: NodeMap) -> Self {
        Self::Map(Arc::new(values))
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Scalar(value) => Some(value),
            _ => None,
        }
    }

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

    /// Match ConfigValue::GetInt, including decimal prefix parsing and
    /// signed 32-bit hexadecimal color values.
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

    /// Match the accepted decimal prefix, rather than requiring an entire
    /// scalar to be a number. Rime also accepts inf and nan.
    pub fn as_f64(&self) -> Option<f64> {
        let value = self.as_str()?.trim_start();
        for (end, _) in value
            .char_indices()
            .chain(std::iter::once((value.len(), '\0')))
            .rev()
        {
            if let Ok(number) = value[..end].parse::<f64>() {
                return Some(number);
            }
        }
        None
    }

    pub fn as_list(&self) -> Option<&[Self]> {
        match self {
            Self::List(values) => Some(values),
            _ => None,
        }
    }

    pub fn as_map(&self) -> Option<&NodeMap> {
        match self {
            Self::Map(values) => Some(values),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Self::Null => true,
            Self::Scalar(value) => value.is_empty(),
            Self::List(values) => values.is_empty(),
            Self::Map(values) => values.is_empty(),
        }
    }

    /// Look up a Rime slash-separated path. List selectors start with '@'.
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

    /// Replace a value or create missing containers. A failed edit leaves
    /// the original tree intact.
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
