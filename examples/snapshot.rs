//! Emit normalized configuration trees for the native differential harness.

use std::{env, fs, process::ExitCode};

use rime_config::{Compiler, FileSource, Node, legacy_persisted_tree, parse_yaml};
use serde_json::Value;

fn snapshot(node: &Node, root: bool) -> Value {
    match node {
        Node::Null => Value::Null,
        Node::Scalar(value) => Value::String(value.to_string()),
        Node::List(values) => Value::Array(
            values
                .iter()
                .filter(|node| !node.is_null())
                .map(|node| snapshot(node, false))
                .collect(),
        ),
        Node::Map(values) => Value::Object(
            values
                .iter()
                .filter(|(key, value)| !(value.is_null() || root && *key == "__build_info"))
                .map(|(key, value)| (key.clone(), snapshot(value, false)))
                .collect(),
        ),
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let root = match args.as_slice() {
        [mode, file] if mode == "raw" => parse_yaml(&fs::read_to_string(file)?)?,
        [mode, shared, user, id] if mode == "compile" => {
            Compiler::new(FileSource::new(user, shared))
                .compile(id)?
                .root
        }
        _ => return Err("usage: snapshot raw FILE | snapshot compile SHARED USER ID".into()),
    };
    println!(
        "{}",
        serde_json::to_string(&snapshot(
            &if args[0] == "compile" {
                legacy_persisted_tree(&root)?
            } else {
                root
            },
            true
        ))?
    );
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
