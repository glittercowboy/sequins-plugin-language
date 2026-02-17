// GainNode — represents the gain primitive in the SFG stub.
//
// Carries the information codegen needs:
//   - param_name: the Sequins parameter name ("gain") for identifier generation
//   - source_line: the line number in the .sqns source for GENERATED: comments
//
// Phase 3 replaces the SFG stub internals with a petgraph DAG. This struct's
// public fields are the stable API surface that sequins-codegen depends on.

use serde::Serialize;

/// Captures the gain primitive in the Phase 2 SFG stub.
///
/// In Phase 2, every plugin has an implicit gain parameter (the .sqns language
/// does not yet have `param` syntax — that is Phase 4). The GainNode is
/// synthesized by the lowering step from the plugin declaration itself.
#[derive(Debug, Clone, Serialize)]
pub struct GainNode {
    /// Name of the gain parameter for codegen identifier generation.
    /// Always "gain" in Phase 2 — will be driven by .sqns `param` syntax in Phase 4.
    pub param_name: String,

    /// Source line in the .sqns file where the plugin is declared.
    /// Used by codegen to emit `// GENERATED: from {file} line {N}` comments.
    pub source_line: u32,
}
