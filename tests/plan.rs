//! Ordered application-layer compilation, independent of YAML entry files.
use rime_config::{CompilePlan, Compiler, Error, MemorySource, Node};

fn scalar<'a>(root: &'a Node, path: &str) -> &'a str {
    root.get(path).and_then(Node::as_str).unwrap()
}

fn sources() -> MemorySource {
    let mut source = MemorySource::default();
    let base =
        "version: 1\nitems: [base]\nstyle: {font: 12, layout: stock}\nlocal: {__include: :style}\n";
    let overlay = "style: {font: 14}\nlocal_overlay: {__include: :style}\n";
    source.insert("base", base);
    source.insert("base-raw.custom", base);
    source.insert("overlay", overlay);
    source.insert("overlay-raw.custom", overlay);
    source.insert("base.custom", "patch: {items/@next: stock, style/font: 18}");
    source.insert("overlay.custom", "patch: {items/@next: overlay, style/font: 25, normal_base: {__include: base:/style}, assembled: {__include: overlay:/style}}");
    source
}

#[test]
fn explicit_plan_matches_declarative_wrapper_and_does_not_duplicate_patches() {
    let mut legacy = sources();
    legacy.insert("overlay", "__include: base-raw.custom:/\n__patch:\n  - __merge: {__include: overlay-raw.custom:/}\n  - base.custom:/patch?\n  - overlay.custom:/patch?\n");
    let oracle = Compiler::new(legacy).compile("overlay").unwrap();
    let compiler = Compiler::new(sources());
    let plan = CompilePlan::new("overlay")
        .include("base.yaml")
        .merge("overlay")
        .patch_optional("base.custom", "patch")
        .patch_optional("overlay.custom", "patch")
        .patch_optional("missing", "patch");
    let compiled = compiler.compile_plan(&plan).unwrap();
    assert_eq!(oracle.root, compiled.root);
    for (index, value) in ["base", "stock", "overlay"].into_iter().enumerate() {
        assert_eq!(scalar(&compiled.root, &format!("items/@{index}")), value);
    }
    assert_eq!(
        compiled.root.get("items").unwrap().as_list().unwrap().len(),
        3
    );
    assert_eq!(scalar(&compiled.root, "style/font"), "25");
    assert_eq!(scalar(&compiled.root, "local/font"), "12");
    assert_eq!(scalar(&compiled.root, "local_overlay/font"), "14");
    assert_eq!(scalar(&compiled.root, "normal_base/font"), "18");
    assert_eq!(scalar(&compiled.root, "assembled/font"), "18");
    assert_eq!(
        compiled.dependencies.into_iter().collect::<Vec<_>>(),
        [
            "base",
            "base.custom",
            "missing",
            "overlay",
            "overlay.custom"
        ]
    );
    assert_eq!(
        scalar(&compiler.compile("base").unwrap().root, "style/font"),
        "18"
    );
}

#[test]
fn plan_root_is_not_a_source_dependency_and_never_gets_implicit_patch() {
    let mut source = sources();
    source.insert("result.custom", "patch: {unexpected: true}");
    let plan = CompilePlan::new("result").include("base").merge("overlay");
    let config = Compiler::new(source).compile_plan(&plan).unwrap();
    assert_eq!(scalar(&config.root, "style/font"), "14");
    assert!(config.root.get("unexpected").is_none());
    assert_eq!(
        config.dependencies.into_iter().collect::<Vec<_>>(),
        ["base", "overlay"]
    );
}

#[test]
fn plan_errors_and_optional_references_are_explicit() {
    let mut source = sources();
    source.insert("scalar", "value");
    source.insert("bad", "patch: [bad]");
    source.insert("cycle", "__include: :/");
    let compiler = Compiler::new(source);
    let plan = CompilePlan::new("result").include("base");
    assert!(matches!(
        compiler.compile_plan(&plan.clone().merge("missing")),
        Err(Error::Missing(_))
    ));
    assert!(matches!(
        compiler.compile_plan(&plan.clone().merge("scalar")),
        Err(Error::Type(_))
    ));
    assert!(matches!(
        compiler.compile_plan(&plan.clone().patch("base.custom", "absent")),
        Err(Error::Reference(_))
    ));
    assert!(
        compiler
            .compile_plan(&plan.clone().patch_optional("base.custom", "absent"))
            .is_ok()
    );
    assert!(matches!(
        compiler.compile_plan(&plan.clone().patch_optional("bad", "patch")),
        Err(Error::Type(_))
    ));
    assert!(matches!(
        compiler.compile_plan(&plan.merge("cycle")),
        Err(Error::Cycle(_))
    ));
}
