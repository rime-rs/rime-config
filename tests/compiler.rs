//! Assertions adapted from librime's BSD-licensed config_compiler_test.cc.

use rime_config::{CompileOptions, Compiler, MemorySource, Node};

fn fixture(name: &str) -> Node {
    let mut sources = MemorySource::default();
    for (id, text) in [
        (
            "config_compiler_test",
            include_str!("fixtures/librime/config_compiler_test.yaml"),
        ),
        (
            "config_dependency_test",
            include_str!("fixtures/librime/config_dependency_test.yaml"),
        ),
        (
            "config_merge_test",
            include_str!("fixtures/librime/config_merge_test.yaml"),
        ),
        (
            "config_circular_dependency_test",
            include_str!("fixtures/librime/config_circular_dependency_test.yaml"),
        ),
        (
            "config_optional_reference_test",
            include_str!("fixtures/librime/config_optional_reference_test.yaml"),
        ),
        (
            "config_test",
            include_str!("fixtures/librime/config_test.yaml"),
        ),
        ("starcraft", include_str!("fixtures/librime/starcraft.yaml")),
    ] {
        sources.insert(id, text);
    }
    Compiler::with_options(sources, CompileOptions::directives_only())
        .compile(name)
        .unwrap()
        .root
}

fn value<'a>(node: &'a Node, path: &str) -> &'a str {
    node.get(path).and_then(Node::as_str).unwrap()
}

fn list_len(node: &Node, path: &str) -> usize {
    node.get(path).and_then(Node::as_list).unwrap().len()
}

fn absent(node: &Node, path: &str) {
    assert!(node.get(path).is_none_or(Node::is_null), "{path}");
}

#[test]
fn include_local_reference() {
    let root = fixture("config_compiler_test");
    for i in 0..4 {
        let prefix = format!("include_local_reference/@{i}/");
        absent(&root, &format!("{prefix}__include"));
        for (race, expected) in [
            ("terrans", "slayers_boxer"),
            ("protoss", "grrrr"),
            ("zerg", "yellow"),
        ] {
            assert_eq!(value(&root, &format!("{prefix}{race}/player")), expected);
        }
    }
}

#[test]
fn include_external_reference() {
    let root = fixture("config_compiler_test");
    absent(&root, "include_external_reference/terrans/__include");
    assert_eq!(
        root.get("include_external_reference/terrans/tank/cost/mineral")
            .and_then(Node::as_i32),
        Some(150)
    );
    assert_eq!(
        root.get("include_external_reference/terrans/tank/cost/gas")
            .and_then(Node::as_i32),
        Some(100)
    );
    absent(&root, "include_external_reference/protoss");
    absent(&root, "include_external_reference/zerg");
}

#[test]
fn include_external_file() {
    let root = fixture("config_compiler_test");
    absent(&root, "include_external_file/__include");
    for race in ["terrans", "protoss", "zerg"] {
        assert!(
            root.get(&format!("include_external_file/{race}"))
                .and_then(Node::as_map)
                .is_some()
        );
    }
    assert_eq!(
        root.get("include_external_file/terrans/supply/produced")
            .and_then(Node::as_i32),
        Some(28)
    );
    assert_eq!(
        list_len(&root, "include_external_file/protoss/air_force"),
        4
    );
    assert_eq!(value(&root, "include_external_file/zerg/queen"), "Kerrigan");
}

#[test]
fn patch_reference() {
    let root = fixture("config_compiler_test");
    absent(&root, "patch_reference/__patch");
    assert_eq!(list_len(&root, "patch_reference/battlefields"), 4);
    assert_eq!(
        value(&root, "patch_reference/battlefields/@3"),
        "match point"
    );
}

#[test]
fn patch_literal() {
    let root = fixture("config_compiler_test");
    absent(&root, "patch_literal/__patch");
    assert_eq!(list_len(&root, "patch_literal/zerg/ground_units"), 6);
    assert_eq!(value(&root, "patch_literal/zerg/ground_units/@5"), "lurker");
    assert_eq!(list_len(&root, "/starcraft/zerg/ground_units"), 5);
}

#[test]
fn patch_list() {
    let root = fixture("config_compiler_test");
    absent(&root, "patch_list/protoss/__patch");
    assert_eq!(list_len(&root, "patch_list/protoss/ground_units"), 8);
    assert_eq!(
        value(&root, "patch_list/protoss/ground_units/@6"),
        "dark templar"
    );
    assert_eq!(
        value(&root, "patch_list/protoss/ground_units/@7"),
        "dark archon"
    );
    assert_eq!(list_len(&root, "/starcraft/protoss/ground_units"), 6);
}

#[test]
fn dependency_chaining() {
    let root = fixture("config_dependency_test");
    for name in ["alpha", "beta", "delta"] {
        let prefix = format!("dependency_chaining/{name}");
        absent(&root, &format!("{prefix}/__include"));
        assert_eq!(value(&root, &prefix), "success");
    }
}

#[test]
fn dependency_priorities() {
    let root = fixture("config_dependency_test");
    for race in ["terrans", "protoss"] {
        for directive in ["__include", "__patch"] {
            absent(&root, &format!("dependency_priorities/{race}/{directive}"));
        }
    }
    assert_eq!(value(&root, "dependency_priorities/terrans/player"), "nada");
    assert_eq!(value(&root, "dependency_priorities/protoss/player"), "bisu");
}

#[test]
fn optional_reference() {
    let root = fixture("config_optional_reference_test");
    absent(&root, "/__include");
    absent(&root, "/__patch");
    assert_eq!(root.get("/untouched").and_then(Node::as_bool), Some(true));
}

#[test]
fn append_with_include() {
    let root = fixture("config_merge_test");
    absent(&root, "append_with_include/list/__include");
    absent(&root, "append_with_include/list/__append");
    assert_eq!(list_len(&root, "append_with_include/list"), 8);
    assert_eq!(value(&root, "append_with_include/list/@6"), "dark templar");
    assert_eq!(value(&root, "append_with_include/list/@7"), "dark archon");
    assert_eq!(list_len(&root, "/starcraft/protoss/ground_units"), 6);
}

#[test]
fn append_with_patch() {
    let root = fixture("config_merge_test");
    absent(&root, "append_with_patch/__include");
    absent(&root, "append_with_patch/__patch");
    assert_eq!(
        value(&root, "append_with_patch/terrans/player"),
        "slayers_boxer, nada"
    );
    assert_eq!(list_len(&root, "append_with_patch/terrans/air_units"), 2);
    assert_eq!(
        value(&root, "append_with_patch/terrans/air_units/@0"),
        "wraith"
    );
    assert_eq!(
        value(&root, "append_with_patch/terrans/air_units/@1"),
        "battlecruiser"
    );
    assert_eq!(list_len(&root, "append_with_patch/protoss/ground_units"), 8);
    assert_eq!(value(&root, "/starcraft/terrans/player"), "slayers_boxer");
    absent(&root, "/starcraft/terrans/air_units");
    assert_eq!(list_len(&root, "/starcraft/protoss/ground_units"), 6);
}

#[test]
fn merge_tree() {
    let root = fixture("config_merge_test");
    absent(&root, "merge_tree/__include");
    assert_eq!(value(&root, "merge_tree/terrans/player"), "slayers_boxer");
    absent(&root, "merge_tree/terrans/air_units");
    assert_eq!(list_len(&root, "merge_tree/terrans/ground_units"), 7);
    assert_eq!(value(&root, "merge_tree/terrans/ground_units/@5"), "medic");
    assert_eq!(
        value(&root, "merge_tree/terrans/ground_units/@6"),
        "goliath"
    );
    assert_eq!(value(&root, "merge_tree/protoss/player"), "grrrr");
    absent(&root, "merge_tree/protoss/ground_units/__append");
    assert_eq!(list_len(&root, "merge_tree/protoss/ground_units"), 8);
    assert_eq!(
        value(&root, "merge_tree/protoss/ground_units/@6"),
        "dark templar"
    );
    assert_eq!(
        value(&root, "merge_tree/protoss/ground_units/@7"),
        "dark archon"
    );
    assert_eq!(value(&root, "merge_tree/zerg/player"), "yellow");
    assert_eq!(list_len(&root, "merge_tree/zerg/ground_units"), 0);
    absent(&root, "/starcraft/terrans/ground_units");
    assert_eq!(list_len(&root, "/starcraft/protoss/ground_units"), 6);
    assert_eq!(list_len(&root, "/starcraft/zerg/ground_units"), 5);
}

#[test]
fn create_list_with_inplace_patch() {
    assert_eq!(
        list_len(
            &fixture("config_merge_test"),
            "create_list_with_inplace_patch/all_ground_units"
        ),
        16
    );
}

#[test]
fn best_effort_resolution() {
    let root = fixture("config_circular_dependency_test");
    absent(&root, "test/__patch");
    absent(&root, "test/work/__include");
    assert_eq!(value(&root, "test/home"), "naive");
    assert_eq!(value(&root, "test/work"), "excited");
}
