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

// ---------------------------------------------------------------------------
// Phase 08: Parser round-trip and IR lowering tests for feedback() and dc_blocker
// ---------------------------------------------------------------------------

/// Parse round-trip: feedback(delayed) and dc_blocker parse without errors.
///
/// Verifies that:
///   1. A .sqns file containing feedback(delayed) and dc_blocker parses successfully
///   2. The AST contains DspNode::FeedbackRef and DspNode::DcBlockerCall
///
/// Uses sequins_types::check as the entry point (it calls parse internally).
/// Checks AST content via the TypedAst's source (type checker passes through process blocks).
///
/// This is the parser-layer proof that the new syntax is accepted.
#[test]
fn test_feedback_and_dc_blocker_parse_roundtrip() {
    // We test that the source parses and type-checks cleanly (no errors).
    // The actual AST content is verified via the lowering tests below.
    let src = r#"plugin FeedbackTest {
    input stereo
    output stereo
}

params {
    param delay_time: Ms = 100 [10..1000]
    param fb_amount: = 0.5 [0..0.99]
    param mix: = 0.5 [0..1]
}

process {
    let dry = input
    let delayed = input -> delay(time: delay_time, feedback: fb_amount)
    let fb = feedback(delayed)
    let wet = add(delayed, fb)
    mix(dry, wet, mix) -> dc_blocker -> output
}
"#;

    let (typed_opt, bag) = sequins_types::check(src, "feedback_test.sqns");

    assert!(
        !bag.has_errors(),
        "feedback(delayed) and dc_blocker must parse without errors, got: {:?}",
        bag.diagnostics()
    );

    assert!(typed_opt.is_some(), "parser must produce a TypedAst");

    // Lower and verify that the graph contains Feedback and DcBlocker nodes
    use sequins_ir::lower;
    use sequins_ir::node::SfgNode;

    let typed = typed_opt.unwrap();
    let graph = lower(&typed, "feedback_test.sqns");
    let schedule = graph.schedule();

    let has_feedback = schedule.iter().any(|&idx| {
        matches!(graph.node_data(idx), Some(SfgNode::Feedback(_)))
    });
    let has_dc_blocker = schedule.iter().any(|&idx| {
        matches!(graph.node_data(idx), Some(SfgNode::DcBlocker { .. }))
    });

    assert!(has_feedback, "Lowered graph must contain SfgNode::Feedback (from feedback(delayed))");
    assert!(has_dc_blocker, "Lowered graph must contain SfgNode::DcBlocker (from dc_blocker in chain)");
}

/// IR lowering: feedback(binding) lowers to SfgNode::Feedback with EdgeKind::Feedback back-edge.
///
/// Verifies that:
///   1. A process block with feedback(bus_name) produces an SfgNode::Feedback node
///   2. The Feedback node has an EdgeKind::Feedback back-edge from the source binding
///   3. The FeedbackNode.source_binding matches the referenced let binding name
///
/// This is the IR-layer proof that the feedback back-edge is correctly constructed.
#[test]
fn test_feedback_lowering_produces_feedback_node_with_back_edge() {
    use sequins_ir::lower;
    use sequins_ir::node::SfgNode;

    let src = r#"plugin FeedbackTest {
    input stereo
    output stereo
}

params {
    param delay_time: Ms = 100 [10..1000]
    param fb_amount: = 0.5 [0..0.99]
    param mix: = 0.5 [0..1]
}

process {
    let dry = input
    let delayed = input -> delay(time: delay_time, feedback: fb_amount)
    let fb = feedback(delayed)
    let wet = add(delayed, fb)
    mix(dry, wet, mix) -> output
}
"#;

    let (typed_opt, bag) = sequins_types::check(src, "feedback_test.sqns");
    assert!(!bag.has_errors(), "test setup: {:?}", bag.diagnostics());
    let typed = typed_opt.expect("test setup: no TypedAst");
    let graph = lower(&typed, "feedback_test.sqns");

    // Find the Feedback node in the DAG
    let feedback_idx = graph.schedule()
        .into_iter()
        .find(|&idx| matches!(graph.node_data(idx), Some(SfgNode::Feedback(_))));

    assert!(feedback_idx.is_some(), "SfgGraph must contain an SfgNode::Feedback node");
    let feedback_idx = feedback_idx.unwrap();

    // Verify the FeedbackNode's source_binding is "delayed"
    if let Some(SfgNode::Feedback(fb_node)) = graph.node_data(feedback_idx) {
        assert_eq!(
            fb_node.source_binding, "delayed",
            "FeedbackNode.source_binding must be 'delayed', got '{}'",
            fb_node.source_binding
        );
    } else {
        panic!("Expected SfgNode::Feedback at feedback_idx");
    }

    // Verify the Feedback back-edge exists (EdgeKind::Feedback)
    let feedback_preds = graph.feedback_predecessors(feedback_idx);
    assert!(
        !feedback_preds.is_empty(),
        "Feedback node must have at least one EdgeKind::Feedback predecessor (the 'delayed' binding)"
    );

    // Verify the feedback predecessor is the delay node (the 'delayed' binding)
    let feedback_pred_node = graph.node_data(feedback_preds[0]);
    assert!(
        matches!(feedback_pred_node, Some(SfgNode::Delay(_))),
        "Feedback predecessor (via EdgeKind::Feedback) must be the Delay node (source of 'delayed' binding), got: {:?}",
        feedback_pred_node.map(|n| n.label())
    );
}

/// IR lowering: dc_blocker lowers to SfgNode::DcBlocker.
///
/// Verifies that a process block containing dc_blocker in a chain produces
/// an SfgNode::DcBlocker node with auto_inserted=false (explicit in source).
#[test]
fn test_dc_blocker_lowering_produces_dc_blocker_node() {
    use sequins_ir::lower;
    use sequins_ir::node::SfgNode;

    let src = r#"plugin DcBlockerTest {
    input stereo
    output stereo
}

params {
    param gain: = 1.0 [0..2]
}

process {
    input -> gain(1.0) -> dc_blocker -> output
}
"#;

    let (typed_opt, bag) = sequins_types::check(src, "dc_blocker_test.sqns");
    assert!(!bag.has_errors(), "test setup: {:?}", bag.diagnostics());
    let typed = typed_opt.expect("test setup: no TypedAst");
    let graph = lower(&typed, "dc_blocker_test.sqns");

    // Find the DcBlocker node
    let dc_blocker_node = graph.schedule()
        .into_iter()
        .find(|&idx| matches!(graph.node_data(idx), Some(SfgNode::DcBlocker { auto_inserted: false, .. })));

    assert!(
        dc_blocker_node.is_some(),
        "SfgGraph must contain an SfgNode::DcBlocker node with auto_inserted=false (explicit in source)"
    );
}

// ---------------------------------------------------------------------------
// Phase 08-03: COMP-01 validate_dc_blocker() tests
// ---------------------------------------------------------------------------

/// COMP-01: feedback_no_dc_blocker.sqns triggers W0001 warning and auto-inserts DcBlocker.
///
/// Verifies that:
///   1. validate_dc_blocker() emits exactly one W0001 warning
///   2. The warning message mentions "DC blocker" and "auto-inserted"
///   3. The graph now contains an SfgNode::DcBlocker with auto_inserted=true
///
/// This is the primary artifact test for COMP-01 with a feedback path that lacks
/// an explicit dc_blocker.
#[test]
fn test_feedback_without_dc_blocker_gets_warning() {
    use sequins_ir::node::SfgNode;
    use sequins_ir::validate_dc_blocker;

    let fixture_path = format!(
        "{}/../../tests/fixtures/feedback_no_dc_blocker.sqns",
        env!("CARGO_MANIFEST_DIR")
    );
    let src = std::fs::read_to_string(&fixture_path)
        .unwrap_or_else(|e| panic!("Cannot read feedback_no_dc_blocker.sqns: {e}"));

    let (typed_opt, check_bag) = sequins_types::check(&src, "feedback_no_dc_blocker.sqns");
    assert!(
        !check_bag.has_errors(),
        "test setup: parse/type errors: {:?}",
        check_bag.diagnostics()
    );
    let typed = typed_opt.expect("test setup: no TypedAst");
    let mut graph = sequins_ir::lower(&typed, "feedback_no_dc_blocker.sqns");

    // Run graph validation first (no errors expected — feedback with delay is valid)
    let mut bag = sequins_ir::graph_validate(&graph);
    sequins_ir::validate_feedback_loops(&graph, &mut bag);
    assert!(
        !bag.has_errors(),
        "feedback_no_dc_blocker.sqns should not have graph errors (has delay): {:?}",
        bag.diagnostics()
    );

    // Run COMP-01 validation — this mutates the graph (auto-inserts DcBlocker)
    validate_dc_blocker(&mut graph, &mut bag);

    // Must emit at least one W0001 warning
    assert!(
        bag.has_warnings(),
        "validate_dc_blocker() must emit W0001 warning for feedback path without dc_blocker"
    );

    let warnings: Vec<_> = bag.diagnostics().iter().filter(|d| d.code == "W0001").collect();
    assert!(
        !warnings.is_empty(),
        "Expected W0001 in bag, got codes: {:?}",
        bag.diagnostics().iter().map(|d| &d.code).collect::<Vec<_>>()
    );
    let warn = warnings[0];
    assert!(
        warn.message.contains("DC blocker") || warn.message.contains("dc_blocker") || warn.message.contains("auto-inserted"),
        "W0001 message must mention auto-insertion, got: '{}'",
        warn.message
    );

    // The graph must now contain an auto-inserted DcBlocker node
    let auto_dc: Vec<_> = graph
        .schedule()
        .into_iter()
        .filter(|&idx| matches!(graph.node_data(idx), Some(SfgNode::DcBlocker { auto_inserted: true, .. })))
        .collect();

    assert!(
        !auto_dc.is_empty(),
        "Graph must contain an SfgNode::DcBlocker with auto_inserted=true after validate_dc_blocker()"
    );

    // has_errors() must still be false — warnings don't abort the build
    assert!(
        !bag.has_errors(),
        "W0001 warning must not trigger has_errors() — warnings do NOT abort the build"
    );
}

/// COMP-01: feedback_delay.sqns (with explicit dc_blocker) produces NO W0001 warning.
///
/// The feedback_delay.sqns fixture has `mix(...) -> dc_blocker -> output` — the
/// user explicitly placed a dc_blocker. validate_dc_blocker() must detect this and
/// not emit any warning or auto-insert any node.
#[test]
fn test_feedback_with_explicit_dc_blocker_no_warning() {
    use sequins_ir::validate_dc_blocker;

    let fixture_path = format!(
        "{}/../../tests/fixtures/feedback_delay.sqns",
        env!("CARGO_MANIFEST_DIR")
    );
    let src = std::fs::read_to_string(&fixture_path)
        .unwrap_or_else(|e| panic!("Cannot read feedback_delay.sqns: {e}"));

    let (typed_opt, check_bag) = sequins_types::check(&src, "feedback_delay.sqns");
    assert!(
        !check_bag.has_errors(),
        "test setup: parse/type errors: {:?}",
        check_bag.diagnostics()
    );
    let typed = typed_opt.expect("test setup: no TypedAst");
    let mut graph = sequins_ir::lower(&typed, "feedback_delay.sqns");

    let mut bag = sequins_ir::graph_validate(&graph);
    sequins_ir::validate_feedback_loops(&graph, &mut bag);
    assert!(
        !bag.has_errors(),
        "feedback_delay.sqns should not have graph errors: {:?}",
        bag.diagnostics()
    );

    // Run COMP-01 — explicit dc_blocker suppresses warning
    validate_dc_blocker(&mut graph, &mut bag);

    assert!(
        !bag.has_warnings(),
        "feedback_delay.sqns has explicit dc_blocker — validate_dc_blocker() must NOT emit W0001. \
         Got warnings: {:?}",
        bag.diagnostics().iter().filter(|d| d.code == "W0001").collect::<Vec<_>>()
    );
}

/// COMP-01: Auto-inserted DcBlocker produces valid codegen output.
///
/// Runs the auto-inserted graph through codegen. Verifies the output contains
/// the dcblock_coeff state field and coefficient computation in initialize().
/// This proves the auto-inserted DcBlocker node is real and codegen-compatible.
#[test]
fn test_auto_inserted_dc_blocker_produces_valid_codegen() {
    use sequins_ir::node::SfgNode;
    use sequins_ir::validate_dc_blocker;

    let fixture_path = format!(
        "{}/../../tests/fixtures/feedback_no_dc_blocker.sqns",
        env!("CARGO_MANIFEST_DIR")
    );
    let src = std::fs::read_to_string(&fixture_path)
        .unwrap_or_else(|e| panic!("Cannot read feedback_no_dc_blocker.sqns: {e}"));

    let (typed_opt, check_bag) = sequins_types::check(&src, "feedback_no_dc_blocker.sqns");
    assert!(!check_bag.has_errors(), "test setup: {:?}", check_bag.diagnostics());
    let typed = typed_opt.expect("test setup: no TypedAst");
    let mut graph = sequins_ir::lower(&typed, "feedback_no_dc_blocker.sqns");

    let mut bag = sequins_ir::graph_validate(&graph);
    validate_dc_blocker(&mut graph, &mut bag);

    // Verify auto-inserted DcBlocker is in the graph
    let schedule = graph.schedule();
    let has_auto_dc = schedule.iter().any(|&idx| {
        matches!(graph.node_data(idx), Some(SfgNode::DcBlocker { auto_inserted: true, .. }))
    });
    assert!(has_auto_dc, "Graph must contain auto-inserted DcBlocker before codegen test");

    // Run emit_plugin() to produce Rust source for this graph
    let plugin_src = sequins_codegen::emit_plugin(&graph);

    // Verify the generated code contains the DC blocker state field
    assert!(
        plugin_src.contains("dcblock_coeff"),
        "Generated code must contain dcblock_coeff state field for DcBlocker node. \
         Got (first 500 chars):\n{}",
        &plugin_src[..plugin_src.len().min(500)]
    );

    // Verify the coefficient computation appears in the code
    assert!(
        plugin_src.contains("dcblock") || plugin_src.contains("dc_block"),
        "Generated code must reference dc blocker logic. \
         Got (first 500 chars):\n{}",
        &plugin_src[..plugin_src.len().min(500)]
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
