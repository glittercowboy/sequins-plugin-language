// node.rs — SFG node types for the petgraph DAG.
//
// GainNode is the stable public API surface that sequins-codegen depends on
// (param_name, source_line). SfgNode wraps node variants for the petgraph
// DAG — each vertex in the StableDiGraph is an SfgNode.
//
// Phase 3 adds SfgNode enum while keeping GainNode fields unchanged so
// that sequins-codegen can still access graph.gain_node.param_name and
// graph.gain_node.source_line without modification.

use serde::Serialize;
use chumsky::span::SimpleSpan;

/// Captures the gain primitive in the SFG.
///
/// In Phase 2, every plugin has an implicit gain parameter (the .sqns language
/// does not yet have `param` syntax — that is Phase 4). The GainNode is
/// synthesized by the lowering step from the plugin declaration itself.
///
/// Public fields are stable API — sequins-codegen accesses param_name and
/// source_line directly via graph.gain_node.
#[derive(Debug, Clone, Serialize)]
pub struct GainNode {
    /// Name of the gain parameter for codegen identifier generation.
    /// Always "gain" in Phase 2/3 — will be driven by .sqns `param` syntax in Phase 4.
    pub param_name: String,

    /// Source line in the .sqns file where the plugin is declared.
    /// Used by codegen to emit `// GENERATED: from {file} line {N}` comments.
    pub source_line: u32,
}

/// A node in the Signal Flow Graph DAG.
///
/// Each vertex in the StableDiGraph<SfgNode, ()> is one of these variants.
/// The label() method provides a display name for cycle error messages.
///
/// Span data is carried for source-mapping when emitting graph diagnostics.
#[derive(Debug, Clone)]
pub enum SfgNode {
    /// A gain processing node. Wraps the gain-specific metadata for codegen.
    Gain(GainNode),
    /// The audio output sink. All signal paths must terminate here.
    Output {
        /// Source span of the `output` declaration in the .sqns source.
        span: SimpleSpan,
    },
}

impl SfgNode {
    /// Display name for this node, used in cycle error messages.
    ///
    /// Example: "cycle detected in signal flow: gain -> output -> gain"
    pub fn label(&self) -> &str {
        match self {
            SfgNode::Gain(_) => "gain",
            SfgNode::Output { .. } => "output",
        }
    }

    /// The byte span of this node's declaration in the .sqns source.
    ///
    /// Used by graph_validate() to point the diagnostic at the right source location.
    pub fn span(&self) -> SimpleSpan {
        match self {
            // GainNode does not carry a SimpleSpan yet (Phase 2 used source_line u32).
            // Use a zero-length span at position 0 as a placeholder until Phase 4
            // threads the raw source byte offsets through lower().
            SfgNode::Gain(_) => SimpleSpan::from(0..0),
            SfgNode::Output { span } => *span,
        }
    }
}
