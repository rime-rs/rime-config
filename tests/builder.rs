use rime_config::{Compiler, MemorySource, Node};

#[test]
fn automatic_patches_apply_to_all_loaded_resources() {
    let mut source = MemorySource::default();
    source.insert("base", "style: {font: 12, color: red}");
    source.insert("base.custom", "patch: {style/font: 13}");
    source.insert("frontend", "__include: base:/\nstyle: {color: blue}");
    source.insert("frontend.custom", "patch: {style/font: 22}");
    let config = Compiler::new(source).compile("frontend.yaml").unwrap();
    assert_eq!(
        config.root.get("style/font").and_then(Node::as_i32),
        Some(22)
    );
    assert_eq!(
        config.root.get("style/color").and_then(Node::as_str),
        Some("blue")
    );
    assert!(config.dependencies.contains("base.custom"));
    assert!(config.dependencies.contains("frontend.custom"));
}

#[test]
fn explicit_root_patch_overrides_automatic_patch() {
    let mut source = MemorySource::default();
    source.insert("frontend", "__patch: {font: 12}");
    source.insert("frontend.custom", "patch: {font: 22}");
    let config = Compiler::new(source).compile("frontend").unwrap();
    assert_eq!(config.root.get("font").and_then(Node::as_i32), Some(12));
    assert!(!config.dependencies.contains("frontend.custom"));
}

#[test]
fn schema_default_and_legacy_preset() {
    let mut source = MemorySource::default();
    source.insert("default", "menu: {page_size: 5, alternative_select_keys: abc}\nnavigator: {a: left}\nkey_binder: {bindings: [first]}");
    source.insert(
        "foo.schema",
        "menu: {page_size: 6}\nkey_binder: {import_preset: default, bindings: [second]}",
    );
    source.insert("foo.custom", "patch: {menu/page_size: 9}");
    let root = Compiler::new(source).compile("foo.schema").unwrap().root;
    assert_eq!(root.get("menu/page_size").and_then(Node::as_i32), Some(9));
    assert_eq!(
        root.get("menu/alternative_select_keys")
            .and_then(Node::as_str),
        Some("abc")
    );
    assert_eq!(root.get("navigator/a").and_then(Node::as_str), Some("left"));
    assert_eq!(
        root.get("key_binder/bindings/@0").and_then(Node::as_str),
        Some("first")
    );
    assert_eq!(
        root.get("key_binder/bindings/@1").and_then(Node::as_str),
        Some("second")
    );
}

#[test]
fn missing_and_cycles_fail_without_panic() {
    let mut source = MemorySource::default();
    source.insert("missing", "__include: nonexistent:/");
    source.insert("cycle", "__include: cycle:/");
    let compiler = Compiler::new(source);
    assert!(compiler.compile("missing").is_err());
    assert!(compiler.compile("cycle").is_err());
}

#[test]
fn duplicate_patch_directives_are_applied_in_source_order() {
    let mut source = MemorySource::default();
    source.insert(
        "repeated",
        "list: [base]\n__patch: {list/@next: first}\n__patch: {list/@next: second}\n",
    );
    let root = Compiler::new(source).compile("repeated").unwrap().root;
    assert_eq!(root.get("list").unwrap().as_list().unwrap().len(), 3);
    assert_eq!(root.get("list/@1").and_then(Node::as_str), Some("first"));
    assert_eq!(root.get("list/@2").and_then(Node::as_str), Some("second"));
}
