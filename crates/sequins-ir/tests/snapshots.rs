// Snapshot tests for sequins-ir SFG lowering.
//
// TDD RED phase: all tests call lower() which panics with todo!().
// After Task 2 (GREEN) implements lower(), these tests are re-run with
// INSTA_UPDATE=always to accept snapshots, then run again to verify stability.
//
// Test coverage:
//   - test_lower_gain_plugin: full parse+typecheck+lower pipeline; snapshot SfgGraph
//   - test_lower_preserves_plugin_name: plugin_name matches .sqns declaration
//   - test_crate_name_kebab: crate_name() produces all-lowercase from PascalCase

use sequins_ir::{lower, SfgGraph};

/// Parse and type-check a valid gain plugin .sqns source.
///
/// Returns the TypedAst for use in lowering tests.
/// Panics if the source fails to parse or type-check (test setup failure).
fn make_gain_typed_ast() -> sequins_types::TypedAst {
    let src = r#"plugin GainPlugin {
    input stereo
    output stereo
}"#;
    let (typed_opt, bag) = sequins_types::check(src, "gain.sqns");
    assert!(
        !bag.has_errors(),
        "test setup failed: gain plugin source has type errors: {:?}",
        bag.diagnostics()
    );
    typed_opt.expect("test setup failed: gain plugin did not produce a TypedAst")
}

/// Lower a valid gain plugin AST and snapshot the resulting SfgGraph.
///
/// Verifies:
///   - plugin_name is "GainPlugin"
///   - source_file is "gain.sqns"
///   - gain_node.param_name is "gain"
///   - gain_node.source_line is a valid line number (>= 1)
///   - The full SfgGraph is snapshot-stable (deterministic output)
#[test]
fn test_lower_gain_plugin() {
    let typed = make_gain_typed_ast();
    let graph: SfgGraph = lower(&typed, "gain.sqns");
    insta::assert_yaml_snapshot!(graph);
}

/// Verify that lower() preserves the plugin name from the .sqns declaration.
///
/// The plugin name is used directly as the Rust struct name in generated code.
/// Any mismatch here would produce syntactically correct but semantically wrong output.
#[test]
fn test_lower_preserves_plugin_name() {
    let typed = make_gain_typed_ast();
    let graph = lower(&typed, "gain.sqns");
    assert_eq!(
        graph.plugin_name(),
        "GainPlugin",
        "plugin_name() must match the .sqns declaration"
    );
}

/// Verify that crate_name() produces all-lowercase from a PascalCase plugin name.
///
/// The crate name is used in the generated Cargo.toml package name.
/// VST3 bundle naming also derives from this (via bundler.toml).
#[test]
fn test_crate_name_kebab() {
    let typed = make_gain_typed_ast();
    let graph = lower(&typed, "gain.sqns");
    assert_eq!(
        graph.crate_name(),
        "gainplugin",
        "crate_name() must be all-lowercase (no separators) for Cargo package name"
    );
}
