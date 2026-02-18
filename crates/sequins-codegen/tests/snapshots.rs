// Snapshot tests for sequins-codegen output.
//
// TDD RED phase: all tests call stub functions that panic with todo!().
// After Task 2 (GREEN) implements the functions, these tests are re-run with
// INSTA_UPDATE=always to accept snapshots, then run again to verify stability.
//
// Test coverage:
//   - test_emit_gain_plugin: full pipeline snapshot of generated Rust source
//   - test_class_id_deterministic: same name → same ID across calls
//   - test_class_id_different_names: different names → different IDs
//   - test_cargo_toml_template: snapshot Cargo.toml output
//   - test_bundler_toml_template: snapshot bundler.toml output
//
// Phase 4 additional tests:
//   - test_emit_params_hz: FloatParam with Skewed range and " Hz" unit
//   - test_emit_params_linear: FloatParam with Linear range and no unit
//   - test_emit_process_gain: correct per-sample gain code
//   - test_emit_process_filter: biquad coefficients + stereo state variables
//   - test_no_mutex_in_generated_code: generated code never contains "Mutex"

use sequins_codegen::{emit_params_from_decls, emit_plugin, emit_plugin_au, emit_process_from_sfg};
use sequins_codegen::class_id::plugin_class_id;
use sequins_codegen::template::{cargo_toml, bundler_toml};

/// Parse and type-check a valid gain plugin .sqns source.
///
/// Returns a lower()'d SfgGraph for use in codegen tests.
/// Panics if the source fails to parse, type-check, or lower.
fn make_gain_graph() -> sequins_ir::SfgGraph {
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
    let typed = typed_opt.expect("test setup failed: gain plugin did not produce a TypedAst");
    sequins_ir::lower(&typed, "gain.sqns")
}

/// Emit a complete nih-plug plugin source from the gain graph and snapshot it.
///
/// Verifies all required elements are present in the generated source:
///   - GENERATED: origin-mapping comment
///   - Plugin trait impl for GainPlugin
///   - Auto-bypass via make_bypass() (TOOL-03, no .sqns declaration needed)
///   - #[id = "gain"] for DAW state serialization (TOOL-04)
///   - SmoothingStyle::Logarithmic for the gain parameter (DSP-01)
///   - FloatRange::Skewed for dB gain range (DSP-01)
///   - nih_export_vst3! macro for VST3 loading
#[test]
fn test_emit_gain_plugin() {
    let graph = make_gain_graph();
    let source = emit_plugin(&graph);

    // Snapshot the full generated source for regression testing.
    insta::assert_snapshot!(source);

    // Assert required elements are present — these are the contract guarantees
    // from must_haves.truths in the plan.
    assert!(
        source.contains("// GENERATED:"),
        "generated source must contain GENERATED: origin-mapping comment"
    );
    assert!(
        source.contains("impl Plugin for GainPlugin"),
        "generated source must implement Plugin trait for GainPlugin"
    );
    assert!(
        source.contains("make_bypass()"),
        "generated source must include auto-bypass (TOOL-03)"
    );
    assert!(
        source.contains("#[id = \"gain\"]"),
        "generated source must include #[id] for DAW state serialization (TOOL-04)"
    );
    assert!(
        source.contains("SmoothingStyle::Logarithmic"),
        "gain parameter must use Logarithmic smoothing (DSP-01)"
    );
    assert!(
        source.contains("FloatRange::Skewed"),
        "gain parameter must use Skewed float range for dB scale (DSP-01)"
    );
    assert!(
        source.contains("nih_export_vst3!"),
        "generated source must export VST3 plugin"
    );
}

/// Verify that plugin_class_id() is deterministic — same name always produces same ID.
///
/// VST3 requires a stable class ID. If it changed between builds, the DAW would
/// treat it as a different plugin and lose preset associations.
#[test]
fn test_class_id_deterministic() {
    let id1 = plugin_class_id("GainPlugin");
    let id2 = plugin_class_id("GainPlugin");
    assert_eq!(
        id1, id2,
        "plugin_class_id must be deterministic: same name must produce same ID"
    );
}

/// Verify that plugin_class_id() produces different IDs for different names.
///
/// Without this guarantee, two different plugins could have the same class ID
/// causing them to collide in the DAW plugin registry.
#[test]
fn test_class_id_different_names() {
    let id_gain = plugin_class_id("GainPlugin");
    let id_comp = plugin_class_id("CompressorPlugin");
    assert_ne!(
        id_gain, id_comp,
        "plugin_class_id must produce different IDs for different plugin names"
    );
}

/// Snapshot the generated Cargo.toml to lock the template output.
///
/// Verifies the Cargo.toml is structurally correct for a nih-plug plugin project:
/// cdylib crate type, nih_plug dependency, xtask workspace member.
#[test]
fn test_cargo_toml_template() {
    let output = cargo_toml("gainplugin", false);
    insta::assert_snapshot!(output);
}

/// Snapshot the AU-enabled Cargo.toml (contains clap-wrapper dependency).
///
/// Phase 9 (FMT-02): when `--au` is specified, the generated Cargo.toml must include
/// `clap-wrapper = { version = "0.2.1", features = ["auv2"] }`.
/// Default builds must NOT include this dependency.
#[test]
fn test_cargo_toml_au_template() {
    let output = cargo_toml("gainplugin", true);
    insta::assert_snapshot!(output);
    assert!(output.contains("clap-wrapper"), "AU Cargo.toml must contain clap-wrapper dependency");
}

/// Snapshot the AU-enabled lib.rs (contains export_auv2!() macro).
///
/// Phase 9 (FMT-02): when `--au` is specified, the generated lib.rs must include
/// `clap_wrapper::export_auv2!()` after the CLAP export.
/// Default builds must NOT include this macro.
#[test]
fn test_emit_plugin_au_lib_rs() {
    let graph = make_gain_graph();

    // AU-enabled: must contain export_auv2!()
    let au_source = emit_plugin_au(&graph, true);
    insta::assert_snapshot!("emit_plugin_au", au_source);
    assert!(
        au_source.contains("clap_wrapper::export_auv2!()"),
        "AU-enabled lib.rs must contain clap_wrapper::export_auv2!()"
    );
    assert!(
        au_source.contains("nih_export_clap!"),
        "AU-enabled lib.rs must still contain nih_export_clap! (clap-wrapper requires it)"
    );

    // Default build: must NOT contain export_auv2!()
    let default_source = emit_plugin(&graph);
    assert!(
        !default_source.contains("clap_wrapper::export_auv2!()"),
        "Default lib.rs must NOT contain clap_wrapper::export_auv2!()"
    );
}

/// Snapshot the generated bundler.toml to lock the template output.
///
/// Verifies the bundler.toml maps the crate name to the VST3 display name
/// following the nih-plug bundler convention.
#[test]
fn test_bundler_toml_template() {
    let output = bundler_toml("gainplugin", "GainPlugin");
    insta::assert_snapshot!(output);
}

/// Verify that plugin_class_id() produces a stable (deterministic) 16-byte ID.
///
/// The Phase 3 implementation switches from DefaultHasher (not stable across
/// Rust toolchain versions) to FNV-1a (always stable). This test verifies:
///   1. The same name produces the same 16-byte array across two calls in the same run
///   2. The ID is exactly 16 bytes
///
/// Run twice to confirm cross-run stability (the value must not change between builds).
#[test]
fn test_fnv_class_id_stable() {
    let id1 = plugin_class_id("GainPlugin");
    let id2 = plugin_class_id("GainPlugin");

    // 16-byte length is required by VST3 spec.
    assert_eq!(id1.len(), 16, "class ID must be exactly 16 bytes");

    // Deterministic within a single run.
    assert_eq!(
        id1, id2,
        "plugin_class_id must be deterministic: same call twice must produce the same ID"
    );

    // Snapshot the exact bytes so we catch any change to the FNV implementation.
    // If the hash value ever changes, a test failure here signals a breaking change
    // for any existing deployed plugins (DAW would lose preset associations).
    insta::assert_debug_snapshot!(id1);
}

// ---------------------------------------------------------------------------
// Phase 4 codegen tests
// ---------------------------------------------------------------------------

/// Helper: build a Phase 4 SfgGraph with a `param freq: Hz = 440 [20..20000]` declaration.
///
/// Tests the Hz FloatParam codegen path: Skewed range with skew_factor(-2.0),
/// Logarithmic(5.0) smoother, " Hz" unit string.
///
/// Note: params and process are top-level blocks (siblings of plugin, not nested inside).
fn make_freq_param_graph() -> sequins_ir::SfgGraph {
    let src = r#"plugin FilterPlugin {
    input stereo
    output stereo
}

params {
    param freq: Hz = 440 [20..20000]
}"#;
    let (typed_opt, bag) = sequins_types::check(src, "filter.sqns");
    assert!(
        !bag.has_errors(),
        "test setup failed: freq param source has type errors: {:?}",
        bag.diagnostics()
    );
    let typed = typed_opt.expect("test setup failed: no TypedAst");
    sequins_ir::lower(&typed, "filter.sqns")
}

/// Helper: build a Phase 4 SfgGraph with a `param mix: = 0.5 [0..1]` declaration.
///
/// Tests the Linear FloatParam codegen path: Linear range, Linear(5.0) smoother,
/// no unit string.
fn make_linear_param_graph() -> sequins_ir::SfgGraph {
    let src = r#"plugin MixPlugin {
    input stereo
    output stereo
}

params {
    param mix: = 0.5 [0..1]
}"#;
    let (typed_opt, bag) = sequins_types::check(src, "mix.sqns");
    assert!(
        !bag.has_errors(),
        "test setup failed: linear param source has type errors: {:?}",
        bag.diagnostics()
    );
    let typed = typed_opt.expect("test setup failed: no TypedAst");
    sequins_ir::lower(&typed, "mix.sqns")
}

/// Helper: build a Phase 4 SfgGraph with a gain node in the process block.
///
/// Tests the Gain process body codegen: smoothed param access, signal_l/r multiplication.
fn make_gain_process_graph() -> sequins_ir::SfgGraph {
    let src = r#"plugin GainProcessPlugin {
    input stereo
    output stereo
}

params {
    param gain: = 1.0 [0..2]
}

process {
    input -> gain(1.0) -> output
}"#;
    let (typed_opt, bag) = sequins_types::check(src, "gain_process.sqns");
    assert!(
        !bag.has_errors(),
        "test setup failed: gain process source has type errors: {:?}",
        bag.diagnostics()
    );
    let typed = typed_opt.expect("test setup failed: no TypedAst");
    sequins_ir::lower(&typed, "gain_process.sqns")
}

/// Helper: build a Phase 4 SfgGraph with a filter node in the process block.
///
/// Tests the Filter process body codegen: biquad coefficients + stereo state variables.
fn make_filter_process_graph() -> sequins_ir::SfgGraph {
    let src = r#"plugin FilterProcessPlugin {
    input stereo
    output stereo
}

params {
    param freq: Hz = 1000 [20..20000]
}

process {
    input -> filter lp(freq: freq, q: 0.7) -> output
}"#;
    let (typed_opt, bag) = sequins_types::check(src, "filter_process.sqns");
    assert!(
        !bag.has_errors(),
        "test setup failed: filter process source has type errors: {:?}",
        bag.diagnostics()
    );
    let typed = typed_opt.expect("test setup failed: no TypedAst");
    sequins_ir::lower(&typed, "filter_process.sqns")
}

/// Verify that emit_params_from_decls() produces a FloatParam with Skewed range and " Hz" unit.
///
/// Hz parameters must use FloatRange::Skewed (for perceptual logarithmic spacing)
/// and SmoothingStyle::Logarithmic(5.0) to match human hearing.
#[test]
fn test_emit_params_hz() {
    let graph = make_freq_param_graph();
    assert!(
        !graph.param_decls.is_empty(),
        "freq param graph must have param_decls"
    );

    let output = emit_params_from_decls("FilterPlugin", &graph.param_decls, "filter.sqns");
    insta::assert_snapshot!("emit_params_hz", output);

    // Contract checks
    assert!(
        output.contains("FloatRange::Skewed"),
        "Hz param must use Skewed range, got:\n{output}"
    );
    assert!(
        output.contains("skew_factor"),
        "Hz param must include skew_factor, got:\n{output}"
    );
}

/// Verify that emit_params_from_decls() produces a FloatParam with Linear range and no unit.
///
/// Linear parameters use FloatRange::Linear and SmoothingStyle::Linear(5.0).
/// No unit string is appended.
#[test]
fn test_emit_params_linear() {
    let graph = make_linear_param_graph();
    assert!(
        !graph.param_decls.is_empty(),
        "linear param graph must have param_decls"
    );

    let output = emit_params_from_decls("MixPlugin", &graph.param_decls, "mix.sqns");
    insta::assert_snapshot!("emit_params_linear", output);

    // Contract checks
    assert!(
        output.contains("FloatRange::Linear"),
        "Linear param must use Linear range, got:\n{output}"
    );
    assert!(
        !output.contains("FloatRange::Skewed"),
        "Linear param must NOT use Skewed range, got:\n{output}"
    );
}

/// Verify that emit_process_from_sfg() produces correct per-sample gain code.
///
/// Gain process body must:
/// - Read smoothed param value
/// - Apply to named-bus variables (n{pos}_out_l / n{pos}_out_r)
/// - Use the correct param name
#[test]
fn test_emit_process_gain() {
    let graph = make_gain_process_graph();
    let output = emit_process_from_sfg(&graph);
    insta::assert_snapshot!("emit_process_gain", output);

    // Contract checks
    assert!(
        output.contains("smoothed.next()"),
        "gain process must read smoothed param, got:\n{output}"
    );
    assert!(
        output.contains("_out_l"),
        "gain process must use named-bus _out_l variable, got:\n{output}"
    );
    assert!(
        output.contains("_out_r"),
        "gain process must use named-bus _out_r variable, got:\n{output}"
    );
    assert!(
        !output.contains("Mutex"),
        "generated code must not contain Mutex, got:\n{output}"
    );
}

/// Verify that emit_process_from_sfg() emits biquad coefficients for filter nodes.
///
/// Filter process body must:
/// - Emit RBJ Audio EQ Cookbook biquad coefficient calculation
/// - Apply independently to both L and R channels via named-bus variables
/// - Use smoothed param for cutoff frequency
/// - Use position-indexed state fields (n{pos}_biquad_*) for stereo state
#[test]
fn test_emit_process_filter() {
    let graph = make_filter_process_graph();
    let output = emit_process_from_sfg(&graph);
    insta::assert_snapshot!("emit_process_filter", output);

    // Contract checks
    assert!(
        output.contains("biquad") || output.contains("filter_alpha"),
        "filter process must emit biquad coefficients, got:\n{output}"
    );
    assert!(
        output.contains("_out_l") && output.contains("_out_r"),
        "filter process must use named-bus _out_l/_out_r variables for both channels, got:\n{output}"
    );
    assert!(
        !output.contains("Mutex"),
        "generated code must not contain Mutex, got:\n{output}"
    );
}

/// Verify that emit_plugin() for the gain plugin produces no Mutex anywhere.
///
/// No Mutex is the fundamental correctness constraint for nih-plug's process()
/// which takes &mut self. Mutex would be unnecessary and would cause deadlocks.
#[test]
fn test_no_mutex_in_generated_code() {
    let graph = make_gain_graph();
    let output = emit_plugin(&graph);
    assert!(
        !output.contains("Mutex"),
        "generated gain plugin must not contain Mutex, got:\n{output}"
    );
}

// ---------------------------------------------------------------------------
// QUAL-01 regression guard tests
// ---------------------------------------------------------------------------
//
// These tests lock the byte-identical output of gain.sqns and osc_adsr.sqns
// as ground truth for the v1.1 refactor. Any codegen change that alters output
// for either fixture will fail here and require explicit snapshot review before
// acceptance.
//
// The fixtures are the canonical integration test path:
//   .sqns source → sequins_types::check → sequins_ir::lower → sequins_codegen::emit_plugin

/// Parse, type-check, lower, and emit a fixture .sqns file through the full pipeline.
///
/// Returns the generated Rust plugin source as a String.
/// Panics if the fixture cannot be read, fails type checking, or fails lowering.
fn emit_from_fixture(fixture_name: &str) -> String {
    let path = format!(
        "{}/../../tests/fixtures/{}",
        env!("CARGO_MANIFEST_DIR"),
        fixture_name
    );
    let src = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("Cannot read fixture {fixture_name}: {e}"));
    let (typed_opt, bag) = sequins_types::check(&src, fixture_name);
    assert!(
        !bag.has_errors(),
        "fixture {fixture_name} has type errors: {:?}",
        bag.diagnostics()
    );
    let typed = typed_opt.unwrap();
    let graph = sequins_ir::lower(&typed, fixture_name);
    sequins_codegen::emit_plugin(&graph)
}

/// QUAL-01: Regression guard for gain.sqns codegen output.
///
/// Snapshots the byte-identical output of the full pipeline for gain.sqns.
/// This test MUST remain green through all v1.1 codegen changes. If the
/// snapshot diverges, review the diff carefully — either accept the change
/// (explicit regression review) or revert the codegen change.
#[test]
fn test_qual01_gain_fixture_byte_identical() {
    // QUAL-01: ground truth snapshot — must stay byte-identical through v1.1 changes.
    let output = emit_from_fixture("gain.sqns");
    insta::assert_snapshot!("qual01_gain_fixture", output);
}

/// QUAL-01: Regression guard for osc_adsr.sqns codegen output.
///
/// Snapshots the byte-identical output of the full pipeline for osc_adsr.sqns.
/// This test MUST remain green through all v1.1 codegen changes. If the
/// snapshot diverges, review the diff carefully — either accept the change
/// (explicit regression review) or revert the codegen change.
#[test]
fn test_qual01_osc_adsr_fixture_byte_identical() {
    // QUAL-01: ground truth snapshot — must stay byte-identical through v1.1 changes.
    let output = emit_from_fixture("osc_adsr.sqns");
    insta::assert_snapshot!("qual01_osc_adsr_fixture", output);
}

// ---------------------------------------------------------------------------
// Phase 7 parallel routing fixture test (Plan 07-03)
// ---------------------------------------------------------------------------

/// Compile parallel_filter.sqns through the full pipeline and snapshot the generated Rust.
///
/// This test proves that the split/merge parallel routing pattern (ROUTE-01 through ROUTE-04)
/// works end-to-end: parse → type check → lower → emit_plugin().
///
/// Contract checks:
/// - Generated code contains mix_amount crossfade arithmetic (ROUTE-04)
/// - Generated code contains add arithmetic for the two filter paths (ROUTE-03)
/// - Both filter nodes have distinct position-indexed state fields (LANG-09)
/// - No Mutex in generated code
#[test]
fn test_parallel_filter_fixture_codegen() {
    let output = emit_from_fixture("parallel_filter.sqns");
    insta::assert_snapshot!("parallel_filter_codegen", output);

    // ROUTE-04: mix_amount crossfade must appear in generated code
    assert!(
        output.contains("mix_amount"),
        "parallel filter must contain mix_amount crossfade arithmetic, got:\n{output}"
    );

    // ROUTE-03: add arithmetic for merging the two filter paths
    assert!(
        output.contains("add node"),
        "parallel filter must contain add node comment for path merge, got:\n{output}"
    );

    // LANG-09: two filters produce distinct state field names via position indexing
    // The lp and hp filter nodes must have different n{pos}_biquad_* field names.
    // With input at n0, lp_path filter at n1, hp_path filter at n2 (or different positions),
    // both biquad state variable prefixes must appear.
    let biquad_fields: Vec<_> = (0..10)
        .filter(|i| output.contains(&format!("n{i}_biquad_x1_l")))
        .collect();
    assert!(
        biquad_fields.len() >= 2,
        "parallel filter must have at least 2 distinct filter state field positions (LANG-09), found positions: {:?}",
        biquad_fields
    );

    assert!(
        !output.contains("Mutex"),
        "generated parallel filter code must not contain Mutex, got:\n{output}"
    );
}

/// Verify that emit_plugin() dispatches correctly for Phase 4 graphs with param_decls.
///
/// A Phase 4 plugin (non-empty param_decls) must produce code that:
/// - Contains the user-declared param name as a FloatParam
/// - Uses the correct FloatRange for the param's unit
/// - Does NOT use the Phase 3 hardcoded "gain" param
#[test]
fn test_emit_plugin_phase4_dispatch() {
    let graph = make_freq_param_graph();
    let output = emit_plugin(&graph);
    insta::assert_snapshot!("emit_plugin_phase4_freq", output);

    assert!(
        !output.contains("Mutex"),
        "Phase 4 plugin must not contain Mutex, got:\n{output}"
    );
    assert!(
        output.contains("FloatRange::Skewed"),
        "Phase 4 plugin with Hz param must use Skewed range, got:\n{output}"
    );
    assert!(
        output.contains("pub freq: FloatParam"),
        "Phase 4 plugin must declare 'freq' FloatParam, got:\n{output}"
    );
}

/// Helper: build a Phase 4 SfgGraph with two lowpass filters in the process block.
///
/// Tests that two filters of the same type in one process block produce distinct
/// state field names via position indexing (n{a}_biquad_* and n{b}_biquad_*),
/// preventing Rust compile errors from duplicate field names.
///
/// Process chain: input -> filter lp(freq) -> filter hp(freq2) -> output
fn make_dual_filter_graph() -> sequins_ir::SfgGraph {
    let src = r#"plugin DualFilterPlugin {
    input stereo
    output stereo
}

params {
    param freq: Hz = 1000 [20..20000]
    param freq2: Hz = 2000 [20..20000]
}

process {
    input -> filter lp(freq: freq, q: 0.7) -> filter hp(freq: freq2, q: 0.7) -> output
}"#;
    let (typed_opt, bag) = sequins_types::check(src, "dual_filter.sqns");
    assert!(
        !bag.has_errors(),
        "test setup failed: dual filter source has type errors: {:?}",
        bag.diagnostics()
    );
    let typed = typed_opt.expect("test setup failed: no TypedAst");
    sequins_ir::lower(&typed, "dual_filter.sqns")
}

/// Verify that two filters of the same type in one process block compile without
/// state field name collision.
///
/// Phase 6 Success Criterion #2: Multiple instances of the same DSP node type
/// (e.g., two biquad filters) in one process block must produce distinct struct
/// fields — n{a}_biquad_x1_l and n{b}_biquad_x1_l with different position indices.
///
/// Without position indexing, both filters would emit `biquad_x1_l: f32` causing
/// a Rust compile error in the generated plugin. This test proves the indexing fix works.
#[test]
fn test_two_filters_no_collision() {
    let graph = make_dual_filter_graph();
    let output = emit_plugin(&graph);
    insta::assert_snapshot!("two_filters_no_collision", output);

    // Both position-indexed biquad state fields must be present in the struct definition.
    // Positions may be 1 and 2 (with input at 0 and output at 3).
    assert!(
        output.contains("n1_biquad_x1_l"),
        "dual-filter plugin must have n1_biquad_x1_l state field, got:\n{output}"
    );
    assert!(
        output.contains("n2_biquad_x1_l"),
        "dual-filter plugin must have n2_biquad_x1_l state field, got:\n{output}"
    );

    // Each field must appear exactly once — no duplicate state fields.
    let n1_count = output.matches("n1_biquad_x1_l: f32").count();
    let n2_count = output.matches("n2_biquad_x1_l: f32").count();
    assert_eq!(
        n1_count, 1,
        "n1_biquad_x1_l must appear exactly once in struct definition, found {} times",
        n1_count
    );
    assert_eq!(
        n2_count, 1,
        "n2_biquad_x1_l must appear exactly once in struct definition, found {} times",
        n2_count
    );

    // Named-bus output variables for both filter nodes must appear in the process body.
    assert!(
        output.contains("n1_out_l"),
        "dual-filter plugin must have n1_out_l named bus in process body, got:\n{output}"
    );
    assert!(
        output.contains("n2_out_l"),
        "dual-filter plugin must have n2_out_l named bus in process body, got:\n{output}"
    );

    assert!(
        !output.contains("Mutex"),
        "generated code must not contain Mutex, got:\n{output}"
    );
}

// ---------------------------------------------------------------------------
// Phase 8: Feedback codegen snapshot test (Plan 08-02)
// ---------------------------------------------------------------------------

/// ROUTE-05: Verify that feedback_delay.sqns emits correct feedback codegen.
///
/// Reads feedback_delay.sqns through the full pipeline (parse → lower → emit_plugin)
/// and verifies:
///   1. fb_prev_l/r state fields are present (Feedback prev-cycle state)
///   2. dcblock_coeff state field is present (DC blocker coefficient)
///   3. DC blocker coefficient is computed from sample_rate in initialize() (not hardcoded)
///   4. Feedback write-back is present (n{pos}_fb_prev_l = ... at end of sample loop)
///   5. No Mutex in generated code
///
/// This is the primary codegen artifact check for ROUTE-05 (feedback with 1-sample delay).
#[test]
fn test_feedback_delay_fixture_codegen() {
    let output = emit_from_fixture("feedback_delay.sqns");
    insta::assert_snapshot!("feedback_delay_codegen", output);

    // Feedback state fields (prev-cycle stereo state)
    assert!(
        output.contains("fb_prev_l"),
        "feedback codegen must contain fb_prev_l state field, got:\n{output}"
    );
    assert!(
        output.contains("fb_prev_r"),
        "feedback codegen must contain fb_prev_r state field, got:\n{output}"
    );

    // DC blocker state field and coefficient
    assert!(
        output.contains("dcblock_coeff"),
        "feedback codegen must contain dcblock_coeff state field, got:\n{output}"
    );

    // DC blocker coefficient must be computed from sample_rate in initialize()
    assert!(
        output.contains("dcblock_coeff") && output.contains("buffer_config.sample_rate"),
        "DC blocker coefficient must be computed from sample_rate in initialize() (not hardcoded), \
         got:\n{output}"
    );

    // Feedback write-back must be present (stored at end of sample loop)
    assert!(
        output.contains("fb_prev_l ="),
        "feedback codegen must contain feedback write-back (fb_prev_l = ...), got:\n{output}"
    );

    assert!(
        !output.contains("Mutex"),
        "generated feedback plugin code must not contain Mutex, got:\n{output}"
    );
}

// ---------------------------------------------------------------------------
// Phase 10: Reference plugin codegen snapshot test (Plan 10-01, POC-02)
// ---------------------------------------------------------------------------

/// POC-02: Regression guard for reference_plugin.sqns codegen output.
///
/// Verifies the combined split/feedback/lfo/env_follower plugin compiles
/// to well-formed Rust source through the full pipeline. This is the primary
/// integration test for Phase 10 — all four v1.1 feature types in one fixture.
///
/// Contract checks:
/// - lfo_phase state field present (LFO phase accumulator)
/// - fb_prev_l state field present (feedback prev-cycle state)
/// - ef_level state field present (env_follower level state)
/// - mix parameter present (crossfade between dry and env-shaped wet)
/// - No Mutex in generated code (RT-safety)
#[test]
fn test_reference_plugin_fixture_codegen() {
    let output = emit_from_fixture("reference_plugin.sqns");
    insta::assert_snapshot!("reference_plugin_codegen", output);

    // All four v1.1 feature types must appear in generated code:
    assert!(
        output.contains("lfo_phase"),
        "reference plugin must contain LFO phase state, got:\n{output}"
    );
    assert!(
        output.contains("fb_prev_l"),
        "reference plugin must contain feedback prev-cycle state, got:\n{output}"
    );
    assert!(
        output.contains("ef_level"),
        "reference plugin must contain env_follower level state, got:\n{output}"
    );
    assert!(
        output.contains("mix"),
        "reference plugin must contain mix parameter, got:\n{output}"
    );
    assert!(
        !output.contains("Mutex"),
        "generated reference plugin code must not contain Mutex (RT-safety), got:\n{output}"
    );
}

// ---------------------------------------------------------------------------
// Phase 9: LFO codegen snapshot test (Plan 09-01, DSP-06)
// ---------------------------------------------------------------------------

/// DSP-06: Verify that lfo_tremolo.sqns emits correct LFO codegen.
///
/// Reads lfo_tremolo.sqns through the full pipeline (parse -> lower -> emit_plugin)
/// and verifies:
///   1. LFO phase accumulator state field is present
///   2. LFO rate is clamped to 100 Hz in process body
///   3. LFO depth scaling produces unipolar modulation signal
///   4. No Mutex in generated code
#[test]
fn test_lfo_tremolo_fixture_codegen() {
    let output = emit_from_fixture("lfo_tremolo.sqns");
    insta::assert_snapshot!("lfo_tremolo_codegen", output);

    // LFO state field (phase accumulator)
    assert!(
        output.contains("lfo_phase"),
        "LFO codegen must contain lfo_phase state field, got:\n{output}"
    );

    // LFO rate must be clamped to 100 Hz
    assert!(
        output.contains("min(100.0"),
        "LFO codegen must clamp rate to 100 Hz, got:\n{output}"
    );

    // LFO depth scaling must produce unipolar modulation
    assert!(
        output.contains("lfo_depth"),
        "LFO codegen must reference lfo_depth for modulation scaling, got:\n{output}"
    );

    assert!(
        !output.contains("Mutex"),
        "generated LFO plugin code must not contain Mutex, got:\n{output}"
    );
}
