use std::borrow::Cow;

use saphyr::{Scalar, ScalarStyle, Yaml, YamlEmitter, YamlLoader};
use saphyr_parser::Parser;

use crate::{Error, Node, Result};

pub(crate) const MAX_DEPTH: usize = 256;

/// Keep source mapping order until compiler dependencies have been recorded.
#[derive(Debug)]
pub(crate) enum Raw {
    Null,
    Scalar(String),
    List(Vec<Raw>),
    Map(Vec<(String, Raw)>),
}

impl Raw {
    pub(crate) fn into_node(self) -> Node {
        match self {
            Self::Null => Node::Null,
            Self::Scalar(value) => Node::scalar(value),
            Self::List(values) => Node::list(values.into_iter().map(Self::into_node).collect()),
            Self::Map(values) => Node::map(
                values
                    .into_iter()
                    .map(|(key, value)| (key, value.into_node()))
                    .collect(),
            ),
        }
    }
}

pub(crate) fn parse_raw(input: &str) -> Result<Raw> {
    let mut loader = YamlLoader::<Yaml<'_>>::default();
    loader.early_parse(false);
    loader.allow_duplicate_keys(true);
    // YAML::Load consumes the first document, not an entire stream.
    Parser::new_from_str(input)
        .load(&mut loader, false)
        .map_err(|error| Error::Yaml(error.to_string()))?;
    if let Some(error) = loader.error() {
        return Err(Error::Yaml(error.to_string()));
    }
    match loader.into_documents().into_iter().next() {
        Some(value) => convert(value, 0),
        None => Ok(Raw::Null),
    }
}

fn convert(value: Yaml<'_>, depth: usize) -> Result<Raw> {
    if depth > MAX_DEPTH {
        return Err(Error::Limit("YAML nesting"));
    }
    Ok(match value {
        Yaml::Representation(text, style, tag) => {
            let null = tag.is_none()
                && style == ScalarStyle::Plain
                && matches!(text.as_ref(), "" | "~" | "null" | "Null" | "NULL");
            if null {
                Raw::Null
            } else {
                Raw::Scalar(text.into_owned())
            }
        }
        Yaml::Value(Scalar::Null) => Raw::Null,
        Yaml::Value(Scalar::String(text)) => Raw::Scalar(text.into_owned()),
        Yaml::Tagged(_, node) => return convert(*node, depth + 1),
        Yaml::Sequence(values) => Raw::List(
            values
                .into_iter()
                .map(|value| convert(value, depth + 1))
                .collect::<Result<_>>()?,
        ),
        Yaml::Mapping(values) => {
            let mut items = Vec::with_capacity(values.len());
            for (key, value) in values {
                let key = match convert(key, depth + 1)? {
                    Raw::Scalar(key) => key,
                    // yaml-cpp permits null keys through its string accessor.
                    Raw::Null => "null".to_owned(),
                    _ => return Err(Error::Yaml("Rime map keys must be scalars".into())),
                };
                items.push((key, convert(value, depth + 1)?));
            }
            Raw::Map(items)
        }
        _ => return Err(Error::Yaml("unresolved YAML value".into())),
    })
}

/// Parse YAML without evaluating Rime compiler directives or converting
/// numeric and boolean scalars.
pub fn parse_yaml(input: &str) -> Result<Node> {
    Ok(parse_raw(input)?.into_node())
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
