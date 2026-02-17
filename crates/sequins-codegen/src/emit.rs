// emit.rs — code emission from SfgGraph to nih-plug Rust source.
//
// The primary output of sequins-codegen. Takes the Phase 2 SFG IR and produces
// a single .rs file containing the complete nih-plug plugin implementation.
//
// Generated structure (top to bottom — locked decision from CONTEXT.md):
//   1. File header comment (GENERATED: origin-mapping)
//   2. Imports (nih_plug::prelude::*, std::sync::Arc)
//   3. Plugin struct
//   4. Params struct with #[derive(Params)] + #[id] attributes
//   5. Default impl for plugin struct
//   6. Default impl for params struct (with gain + bypass construction)
//   7. Plugin trait impl (stereo I/O, process fn)
//   8. Vst3Plugin trait impl (deterministic class ID)
//   9. nih_export_vst3! macro

use sequins_ir::SfgGraph;

/// Emit a complete nih-plug plugin .rs file from an SFG graph.
///
/// Returns a String containing valid Rust source. The caller is responsible
/// for running rustfmt on the output before writing to disk.
///
/// # Generated guarantees
/// - Contains `// GENERATED:` origin-mapping comments
/// - Includes auto-bypass via `BoolParam::new("Bypass", false).make_bypass()`
/// - Includes `#[derive(Params)]` with stable `#[id]` attributes
/// - Gain uses `FloatRange::Skewed` with dB scale and `Logarithmic(5.0)` smoothing
/// - VST3 class ID derived deterministically from plugin name
pub fn emit_plugin(_graph: &SfgGraph) -> String {
    todo!()
}
