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

use sequins_codegen::{emit_plugin};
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
    let output = cargo_toml("gainplugin");
    insta::assert_snapshot!(output);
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
