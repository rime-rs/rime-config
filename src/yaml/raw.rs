//! Project Saphyr's event stream directly into Rime's ordered source tree.
//! A generic YAML mapping would collapse repeated __patch/__include keys.

use std::collections::BTreeMap;

use saphyr_parser::{Event, Parser, ScalarStyle, StrInput};

use crate::{Error, Node, Result};

const MAX_DEPTH: usize = 256;
const MAX_NODES: usize = 1_000_000;
const MAX_BYTES: usize = 128 * 1024 * 1024;

#[derive(Clone, Debug)]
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

    fn footprint(&self) -> Footprint {
        let mut result = Footprint {
            nodes: 1,
            bytes: 0,
            height: 0,
        };
        match self {
            Self::Null => (),
            Self::Scalar(text) => result.bytes = text.len(),
            Self::List(items) => {
                for item in items {
                    result.add_child(item.footprint());
                }
            }
            Self::Map(items) => {
                for (key, value) in items {
                    result.bytes = result.bytes.saturating_add(key.len());
                    result.add_child(value.footprint());
                }
            }
        }
        result
    }
}

#[derive(Clone, Copy)]
struct Footprint {
    nodes: usize,
    bytes: usize,
    height: usize,
}

impl Footprint {
    fn add_child(&mut self, child: Self) {
        self.nodes = self.nodes.saturating_add(child.nodes);
        self.bytes = self.bytes.saturating_add(child.bytes);
        self.height = self.height.max(child.height.saturating_add(1));
    }
}

struct Anchor {
    value: Raw,
    footprint: Footprint,
}

struct Reader<'a> {
    parser: Parser<'a, StrInput<'a>>,
    anchors: BTreeMap<usize, Anchor>,
    nodes: usize,
    bytes: usize,
}

impl<'a> Reader<'a> {
    fn event(&mut self) -> Result<Event<'a>> {
        self.parser
            .next()
            .ok_or_else(|| Error::Yaml("unexpected end of YAML".into()))?
            .map(|(event, _)| event)
            .map_err(|error| Error::Yaml(error.to_string()))
    }

    fn consume(&mut self, nodes: usize, bytes: usize) -> Result<()> {
        self.nodes = self.nodes.saturating_add(nodes);
        self.bytes = self.bytes.saturating_add(bytes);
        if self.nodes > MAX_NODES || self.bytes > MAX_BYTES {
            return Err(Error::Limit("YAML alias expansion or size"));
        }
        Ok(())
    }

    fn node(&mut self, event: Event<'a>, depth: usize) -> Result<Raw> {
        if depth > MAX_DEPTH {
            return Err(Error::Limit("YAML nesting"));
        }
        self.consume(1, 0)?;
        let (raw, anchor) = match event {
            Event::Scalar(text, style, anchor, tag) => {
                self.consume(0, text.len())?;
                let null = tag.is_none()
                    && style == ScalarStyle::Plain
                    && matches!(text.as_ref(), "" | "~" | "null" | "Null" | "NULL");
                (
                    if null {
                        Raw::Null
                    } else {
                        Raw::Scalar(text.into_owned())
                    },
                    anchor,
                )
            }
            Event::SequenceStart(anchor, _) => {
                let mut items = Vec::new();
                loop {
                    let event = self.event()?;
                    if event == Event::SequenceEnd {
                        break;
                    }
                    items.push(self.node(event, depth + 1)?);
                }
                (Raw::List(items), anchor)
            }
            Event::MappingStart(anchor, _) => {
                let mut items = Vec::new();
                loop {
                    let event = self.event()?;
                    if event == Event::MappingEnd {
                        break;
                    }
                    let key = match self.node(event, depth + 1)? {
                        Raw::Scalar(key) => key,
                        Raw::Null => "null".to_owned(),
                        _ => return Err(Error::Yaml("Rime map keys must be scalars".into())),
                    };
                    let event = self.event()?;
                    items.push((key, self.node(event, depth + 1)?));
                }
                (Raw::Map(items), anchor)
            }
            Event::Alias(id) => {
                let footprint = self
                    .anchors
                    .get(&id)
                    .ok_or_else(|| Error::Yaml("recursive or unresolved YAML anchor".into()))?
                    .footprint;
                if depth.saturating_add(footprint.height) > MAX_DEPTH {
                    return Err(Error::Limit("YAML alias nesting"));
                }
                self.consume(footprint.nodes, footprint.bytes)?;
                return Ok(self
                    .anchors
                    .get(&id)
                    .ok_or_else(|| Error::Yaml("missing YAML anchor".into()))?
                    .value
                    .clone());
            }
            _ => return Err(Error::Yaml("unexpected YAML event".into())),
        };
        if anchor != 0 {
            let footprint = raw.footprint();
            self.consume(footprint.nodes, footprint.bytes)?;
            self.anchors.insert(
                anchor,
                Anchor {
                    value: raw.clone(),
                    footprint,
                },
            );
        }
        Ok(raw)
    }
}

pub(crate) fn parse_raw(input: &str) -> Result<Raw> {
    if input.len() > MAX_BYTES {
        return Err(Error::Limit("YAML input size"));
    }
    let mut reader = Reader {
        parser: Parser::new_from_str(input),
        anchors: BTreeMap::new(),
        nodes: 0,
        bytes: 0,
    };
    if reader.event()? != Event::StreamStart {
        return Err(Error::Yaml("expected YAML stream".into()));
    }
    match reader.event()? {
        Event::StreamEnd => Ok(Raw::Null),
        Event::DocumentStart(_) => {
            let event = reader.event()?;
            let root = reader.node(event, 0)?;
            if reader.event()? != Event::DocumentEnd {
                return Err(Error::Yaml("expected end of YAML document".into()));
            }
            Ok(root)
        }
        _ => Err(Error::Yaml("expected YAML document".into())),
    }
}
