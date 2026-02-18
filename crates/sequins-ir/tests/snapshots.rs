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
//
// Phase 07-04 E2E signal type enforcement tests:
//   - test_e0420_control_to_output_fixture: control_to_output.sqns triggers E0420
//   - test_e0420_happy_path_multiply_pattern: multiply(sig, lfo) → output compiles clean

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

// ---------------------------------------------------------------------------
// Phase 07-04: End-to-end signal type enforcement (TYPE-02)
// ---------------------------------------------------------------------------

/// Helper: run the full check → lower → graph_validate + validate_signal_types pipeline
/// on the given source string. Returns the combined DiagnosticBag (graph + signal types).
///
/// Unlike emit_from_fixture, this does NOT assert no errors — it returns the bag
/// so tests can assert on E0420 presence or absence.
fn check_signal_types(src: &str, filename: &str) -> sequins_diagnostics::DiagnosticBag {
    // Phase 1: parse + type-check
    let (typed_opt, check_bag) = sequins_types::check(src, filename);
    if check_bag.has_errors() {
        return check_bag;
    }
    let typed = typed_opt.expect("check() returned no TypedAst despite no parse/type errors");

    // Phase 2: lower to IR
    let graph = lower(&typed, filename);

    // Phase 3: graph structure validation (cycle detection)
    let mut bag = sequins_ir::graph_validate(&graph);

    // Phase 4: signal type enforcement (TYPE-02)
    sequins_ir::validate_signal_types(&graph, &mut bag);

    bag
}

/// TYPE-02 end-to-end: control_to_output.sqns triggers E0420.
///
/// Reads the fixture from tests/fixtures/control_to_output.sqns and runs it
/// through the full pipeline. Verifies:
///   1. E0420 is emitted (control signal → output is caught)
///   2. The error message mentions "control signal"
///   3. The hint mentions "multiply" as the fix
///
/// This is the primary artifact check for the must_haves.artifacts contract.
#[test]
fn test_e0420_control_to_output_fixture() {
    let fixture_path = format!(
        "{}/../../tests/fixtures/control_to_output.sqns",
        env!("CARGO_MANIFEST_DIR")
    );
    let src = std::fs::read_to_string(&fixture_path)
        .unwrap_or_else(|e| panic!("Cannot read control_to_output.sqns fixture: {e}"));

    let bag = check_signal_types(&src, "control_to_output.sqns");

    assert!(
        bag.has_errors(),
        "control_to_output.sqns must trigger E0420 — osc sine(freq: rate) → output \
         routes a control signal to audio output"
    );

    // Find the E0420 diagnostic
    let e0420_diags: Vec<_> = bag.diagnostics()
        .iter()
        .filter(|d| d.code == "E0420")
        .collect();

    assert!(
        !e0420_diags.is_empty(),
        "Expected E0420 diagnostic in bag, got codes: {:?}",
        bag.diagnostics().iter().map(|d| &d.code).collect::<Vec<_>>()
    );

    let diag = e0420_diags[0];

    assert!(
        diag.message.contains("control signal"),
        "E0420 message must mention 'control signal', got: '{}'",
        diag.message
    );

    assert!(
        diag.hint.contains("multiply"),
        "E0420 hint must mention 'multiply' as the fix, got: '{}'",
        diag.hint
    );
}

/// TYPE-02 happy path: multiply(sig, lfo) → output compiles clean (no E0420).
///
/// The pattern `let sig = input; let lfo = osc sine(freq: rate); multiply(sig, lfo) → output`
/// must compile without errors. The Multiply node's output is Audio (primary input is Audio),
/// so it passes the TYPE-02 check even though the modulator is a control signal.
#[test]
fn test_e0420_happy_path_multiply_pattern() {
    let src = r#"plugin LfoModulator {
    input stereo
    output stereo
}

params {
    param rate: Hz = 2 [0.1..20]
}

process {
    let sig = input
    let lfo = osc sine(freq: rate)
    multiply(sig, lfo) -> output
}"#;

    let bag = check_signal_types(src, "lfo_modulator.sqns");

    assert!(
        !bag.has_errors(),
        "multiply(sig, lfo) → output must compile clean (no E0420). \
         Multiply node output is Audio when primary input is Audio. \
         Errors: {:?}",
        bag.diagnostics()
    );
}
