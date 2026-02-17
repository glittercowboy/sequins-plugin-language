// Integration tests for sequins-ir SFG lowering — public API surface only.
//
// Phase 3 TDD tests — RED phase has todo!() stubs that must fail before
// implementation (Task 2 GREEN phase).
//
// These tests are integration tests (outside crate boundary) so they can only
// access public API fields and methods. Tests that need pub(crate) access to
// dag/gain_idx/output_idx live inside the crate as unit tests:
//   - test_sfg_has_dag_nodes         → crates/sequins-ir/src/graph.rs #[cfg(test)]
//   - test_schedule_topological_order → crates/sequins-ir/src/graph.rs #[cfg(test)]
//   - test_cycle_detection            → crates/sequins-ir/src/validate.rs #[cfg(test)]
//
// Test coverage here:
//   - test_lower_gain_plugin: public API fields correct after lower()
//   - test_lower_preserves_plugin_name: plugin_name() matches .sqns declaration
//   - test_crate_name_kebab: crate_name() produces all-lowercase from PascalCase
//   - test_existing_lower_gain_plugin_api_stable: API stable after Phase 3 internals change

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

/// Lower a valid gain plugin AST and verify key public API fields.
///
/// NOTE: Phase 3 SfgGraph no longer derives Serialize (StableDiGraph is not
/// Serialize). We assert individual fields rather than snapshotting the whole struct.
///
/// Verifies:
///   - plugin_name is "GainPlugin"
///   - source_file is "gain.sqns"
///   - gain_node.param_name is "gain"
///   - gain_node.source_line is a valid line number (>= 1)
///
/// RED phase: panics at todo!() in lower().
#[test]
fn test_lower_gain_plugin() {
    let typed = make_gain_typed_ast();
    let graph: SfgGraph = lower(&typed, "gain.sqns");

    assert_eq!(graph.plugin_name, "GainPlugin");
    assert_eq!(graph.source_file, "gain.sqns");
    assert_eq!(graph.gain_node.param_name, "gain");
    assert!(
        graph.gain_node.source_line >= 1,
        "source_line must be >= 1, got {}",
        graph.gain_node.source_line
    );
}

/// Verify that lower() preserves the plugin name from the .sqns declaration.
///
/// The plugin name is used directly as the Rust struct name in generated code.
/// Any mismatch here would produce syntactically correct but semantically wrong output.
///
/// RED phase: panics at todo!() in lower().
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
///
/// RED phase: panics at todo!() in lower().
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

/// Verify the existing public API is stable after Phase 3 internals replacement.
///
/// This is the API stability proof: sequins-codegen accesses plugin_name(),
/// crate_name(), and gain_node — all must work exactly as in Phase 2.
///
/// RED phase: panics at todo!() in lower().
#[test]
fn test_existing_lower_gain_plugin_api_stable() {
    let typed = make_gain_typed_ast();
    let graph = lower(&typed, "gain.sqns");

    // All public API fields must be accessible and correct.
    assert_eq!(graph.plugin_name(), "GainPlugin");
    assert_eq!(graph.crate_name(), "gainplugin");
    assert_eq!(graph.source_file, "gain.sqns");
    assert_eq!(graph.gain_node.param_name, "gain");
    assert_eq!(graph.gain_node.source_line, 1);
}
