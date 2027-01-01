//! Evaluation of Rime patch paths and merge/append operators.

use std::sync::Arc;

use crate::{Error, Node, NodeMap, Result, path::MAX_LIST_ITEMS};

#[derive(Debug, PartialEq, Eq)]
struct Edit<'a> {
    path: &'a str,
    append: bool,
    merge: bool,
    insert_at: Option<usize>,
}

fn interpret<'a>(key: &'a str, value: &Node, merging: bool) -> Edit<'a> {
    let indexed = key.strip_suffix('+').and_then(|prefix| {
        let start = prefix.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let digits = &prefix[start..];
        if digits.is_empty() || (start != 0 && !prefix[..start].ends_with('/')) {
            return None;
        }
        let index = digits.parse::<usize>().ok()?;
        let path = prefix[..start]
            .strip_suffix('/')
            .unwrap_or(&prefix[..start]);
        Some((path, index))
    });
    if let Some((path, index)) = indexed {
        return Edit {
            path,
            append: true,
            merge: false,
            insert_at: Some(index),
        };
    }
    let plain_add = key.ends_with("/+");
    let append = key == "__append" || plain_add;
    let merge = key == "__merge"
        || plain_add
        || (merging && (value.is_null() || value.as_map().is_some()) && !key.ends_with("/="));
    let path = if matches!(key, "__append" | "__merge") {
        ""
    } else if let Some(path) = key.strip_suffix("/+").or_else(|| key.strip_suffix("/=")) {
        path
    } else {
        key
    };
    Edit {
        path,
        append,
        merge,
        insert_at: None,
    }
}

fn append(target: &mut Node, value: &Node, insert_at: Option<usize>) -> Result<bool> {
    if let (Some(before), Some(after)) = (target.as_str(), value.as_str()) {
        let mut combined = String::with_capacity(before.len() + after.len());
        combined.push_str(before);
        combined.push_str(after);
        *target = Node::scalar(combined);
        return Ok(true);
    }
    let Some(added) = value.as_list() else {
        return Ok(false);
    };
    if target.as_list().is_none() {
        if !target.is_empty() {
            return Ok(false);
        }
        *target = Node::list(Vec::new());
    }
    let Node::List(current) = target else {
        return Ok(false);
    };
    if added.is_empty() {
        return Ok(true);
    }
    let index = insert_at.unwrap_or(current.len());
    if index > current.len() {
        return Err(Error::Path(format!("list insertion index {index}")));
    }
    if added.len() > MAX_LIST_ITEMS.saturating_sub(current.len()) {
        return Err(Error::Limit("list size"));
    }
    Arc::make_mut(current).splice(index..index, added.iter().cloned());
    Ok(true)
}

fn edit(target: &mut Node, key: &str, value: &Node, merging: bool) -> Result<()> {
    let op = interpret(key, value, merging);
    let target = if op.path.is_empty() {
        target
    } else if merging {
        // MergeTree treats map keys literally. Only patch keys are paths.
        target.child_mut(op.path)?
    } else {
        target.edit_path(op.path)?
    };

    if !target.is_null() && (op.append || op.merge) {
        if value.is_null() {
            return Ok(());
        }
        if op.append && append(target, value, op.insert_at)? {
            return Ok(());
        }
        if op.merge
            && let Some(map) = value.as_map()
        {
            return merge_tree(target, map);
        }
        return Err(Error::Type(key.into()));
    }
    *target = value.clone();
    Ok(())
}

pub(crate) fn merge_tree(target: &mut Node, map: &NodeMap) -> Result<()> {
    for (key, value) in map {
        edit(target, key, value, true)?;
    }
    Ok(())
}

/// Apply a patch to a copy of the input tree. The original is retained on
/// failure. Keys are processed in Rime's lexical map order, and patch keys
/// are interpreted as paths, including append, merge, and list-edit operators.
///
/// # Errors
///
/// Returns an error if the patch is not a map, an operation is incompatible
/// with the target type, or a list operation exceeds its bounds or limits.
///
/// ```
/// use rime_config::{Node, apply_patch, parse_yaml};
/// let mut config = parse_yaml("font: 12\nitems: [a]")?;
/// let patch = parse_yaml("font: 18\nitems/@next: b")?;
/// apply_patch(&mut config, &patch)?;
/// assert_eq!(config.get("font").and_then(Node::as_i32), Some(18));
/// assert_eq!(config.get("items/@last").and_then(Node::as_str), Some("b"));
/// # Ok::<(), rime_config::Error>(())
/// ```
pub fn apply_patch(target: &mut Node, patch: &Node) -> Result<()> {
    let mut modified = target.clone();
    let map = patch
        .as_map()
        .ok_or_else(|| Error::Type("__patch".into()))?;
    for (key, value) in map {
        edit(&mut modified, key, value, false)?;
    }
    *target = modified;
    Ok(())
}
