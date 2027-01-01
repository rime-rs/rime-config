//! Configuration tree compatibility and failure behavior.

use rime_config::{Node, apply_patch, emit_yaml, parse_yaml};

#[test]
fn scalar_text_is_not_normalized() {
    let node = parse_yaml(
        "leading: 001\ncolor: 0xFFFFFFFF\nflag: TRUE\nfloat: 1.00\nversion: 2026-01-01\n",
    )
    .unwrap();
    assert_eq!(node.get("leading").and_then(Node::as_str), Some("001"));
    assert_eq!(node.get("color").and_then(Node::as_i32), Some(-1));
    assert_eq!(node.get("flag").and_then(Node::as_bool), Some(true));
    assert_eq!(node.get("float").and_then(Node::as_str), Some("1.00"));
    assert_eq!(
        node.get("version").and_then(Node::as_str),
        Some("2026-01-01")
    );
}

#[test]
fn null_and_quoted_null_are_distinct() {
    let node = parse_yaml(
        "nil: null\nempty:\nquoted: 'null'\nquoted_empty: ''\nlist: [~, 'null', '', 001]\n",
    )
    .unwrap();
    assert!(node.get("nil").unwrap().is_null());
    assert!(node.get("empty").unwrap().is_null());
    assert_eq!(node.get("quoted").and_then(Node::as_str), Some("null"));
    assert_eq!(node.get("quoted_empty").and_then(Node::as_str), Some(""));
    let persisted = parse_yaml(&emit_yaml(&node).unwrap()).unwrap();
    assert!(persisted.get("nil").is_none());
    assert_eq!(persisted.get("list").unwrap().as_list().unwrap().len(), 3);
    assert_eq!(persisted.get("quoted").and_then(Node::as_str), Some("null"));
}

#[test]
fn yaml_aliases_are_resolved() {
    let node = parse_yaml("a: &aa {x: 001}\nb: *aa\n").unwrap();
    assert_eq!(node.get("b/x").and_then(Node::as_str), Some("001"));
}

#[test]
fn config_types_match_fixtures() {
    let node = parse_yaml(include_str!("fixtures/librime/config_test.yaml")).unwrap();
    assert!(node.get("protoss/tank").is_none());
    assert_eq!(
        node.get("terrans/tank/seiged").and_then(Node::as_bool),
        Some(false)
    );
    assert_eq!(
        node.get("zerg/lurker/burrowed").and_then(Node::as_bool),
        Some(true)
    );
    assert_eq!(
        node.get("terrans/supply/produced").and_then(Node::as_i32),
        Some(28)
    );
    assert_eq!(
        node.get("zerg/zergling/lost").and_then(Node::as_i32),
        Some(1234)
    );
    assert_eq!(
        node.get("terrans/tank/cost/time").and_then(Node::as_i32),
        Some(30)
    );
    assert_eq!(
        node.get("terrans/math/pi").and_then(Node::as_f64),
        Some("3.1415926".parse::<f64>().unwrap())
    );
    assert_eq!(
        node.get("protoss/battery/energy").and_then(Node::as_f64),
        Some(10.111)
    );
    assert_eq!(
        node.get("protoss/residence").and_then(Node::as_str),
        Some("Aiur")
    );
    assert_eq!(
        node.get("zerg/queen").and_then(Node::as_str),
        Some("Kerrigan")
    );
    assert_eq!(
        node.get("protoss/air_force/@last").and_then(Node::as_str),
        Some("arbiter")
    );
    assert_eq!(
        node.get("terrans/tank/cost")
            .unwrap()
            .as_map()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn path_edit_and_copy_on_write() {
    let original = parse_yaml("a: {b: 42}\nlist: [zero, one, two]\n").unwrap();
    let mut node = original.clone();
    node.set("a/b", Node::scalar("43")).unwrap();
    node.set("list/@before 1", Node::scalar("insert")).unwrap();
    node.set("list/@after last", Node::scalar("append"))
        .unwrap();
    assert_eq!(node.get("list/@1").and_then(Node::as_str), Some("insert"));
    assert_eq!(
        node.get("list/@last").and_then(Node::as_str),
        Some("append")
    );
    assert_eq!(original.get("a/b").and_then(Node::as_str), Some("42"));
    assert_eq!(original.get("list").unwrap().as_list().unwrap().len(), 3);
    let before = node.clone();
    assert!(node.set("a/b/c", Node::scalar("bad")).is_err());
    assert!(node.set("list/@999999999", Node::scalar("bad")).is_err());
    assert_eq!(before, node);
}

#[test]
fn patch_operators() {
    let mut node = parse_yaml("list: [a, b, c]\nmap: {a: 1, b: 2}\ns: foo\n").unwrap();
    let patch = parse_yaml("list/1+: [x, y]\nmap/=: {c: 3}\ns/+: bar\n").unwrap();
    apply_patch(&mut node, &patch).unwrap();
    assert_eq!(node.get("list/@1").and_then(Node::as_str), Some("x"));
    assert_eq!(node.get("list/@2").and_then(Node::as_str), Some("y"));
    assert_eq!(node.get("list/@3").and_then(Node::as_str), Some("b"));
    assert!(node.get("map/a").is_none());
    assert_eq!(node.get("map/c").and_then(Node::as_str), Some("3"));
    assert_eq!(node.get("s").and_then(Node::as_str), Some("foobar"));
}
