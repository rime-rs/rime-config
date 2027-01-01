use std::borrow::Cow;

use saphyr::{Scalar, Yaml, YamlEmitter};

use crate::{Error, Node, Result};

mod raw;
pub(crate) use raw::{Raw, parse_raw};

/// Parse YAML without evaluating Rime compiler directives or converting
/// numeric and boolean scalars.
pub fn parse_yaml(input: &str) -> Result<Node> {
    Ok(parse_raw(input)?.into_node())
}

/// Model the legacy persisted YAML view for LF-only scalar strings. Rime's
/// block literal emitter clips trailing line breaks at shallow depths, while
/// nested flow collections retain their strings. Null children are omitted.
///
/// This is intentionally separate from compilation: callers which consume
/// the tree directly can retain the original scalar text. Bare CR and CRLF
/// were inconsistently emitted by yaml-cpp and are not silently rewritten.
pub fn legacy_persisted_tree(root: &Node) -> Result<Node> {
    fn project(node: &Node, depth: usize, flow: bool) -> Result<Node> {
        match node {
            Node::Scalar(value) if !flow && value.contains('\r') => Err(Error::Yaml(
                "legacy block emitter does not reliably preserve carriage returns".into(),
            )),
            Node::Scalar(value) if !flow && value.contains('\n') => {
                let trimmed = value.trim_end_matches('\n');
                if trimmed.is_empty() {
                    Ok(Node::scalar(""))
                } else {
                    Ok(Node::scalar(format!("{trimmed}\n")))
                }
            }
            Node::List(values) => Ok(Node::list(
                values
                    .iter()
                    .filter(|node| !node.is_null())
                    .map(|node| project(node, depth + 1, flow || depth >= 3))
                    .collect::<Result<_>>()?,
            )),
            Node::Map(values) => Ok(Node::map(
                values
                    .iter()
                    .filter(|(_, node)| !node.is_null())
                    .map(|(key, node)| {
                        Ok((key.clone(), project(node, depth + 1, flow || depth >= 3)?))
                    })
                    .collect::<Result<_>>()?,
            )),
            _ => Ok(node.clone()),
        }
    }
    project(root, 0, false)
}

/// Serialize a configuration tree as YAML. Like the legacy Rime emitter,
/// omit null map entries and list elements. Formatting is not byte-identical.
pub fn emit_yaml(node: &Node) -> Result<String> {
    fn project(node: &Node) -> Yaml<'_> {
        match node {
            Node::Null => Yaml::Value(Scalar::Null),
            Node::Scalar(value) => Yaml::Value(Scalar::String(Cow::Borrowed(value))),
            Node::List(values) => Yaml::Sequence(
                values
                    .iter()
                    .filter(|node| !node.is_null())
                    .map(project)
                    .collect(),
            ),
            Node::Map(values) => Yaml::Mapping(
                values
                    .iter()
                    .filter(|(_, value)| !value.is_null())
                    .map(|(key, value)| {
                        (
                            Yaml::Value(Scalar::String(Cow::Borrowed(key))),
                            project(value),
                        )
                    })
                    .collect(),
            ),
        }
    }
    let mut output = String::new();
    YamlEmitter::new(&mut output)
        .dump(&project(node))
        .map_err(|error| Error::Yaml(error.to_string()))?;
    Ok(output)
}
