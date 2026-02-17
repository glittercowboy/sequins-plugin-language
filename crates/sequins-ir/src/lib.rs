// sequins-ir: Signal Flow Graph (SFG) intermediate representation.
//
// Phase 2 stub — bridges the type-checked AST (sequins-types) and code generation
// (sequins-codegen). The stub is intentionally minimal: a flat struct representing
// the gain→output signal path. Phase 3 replaces the internals with a petgraph DAG
// while keeping this public API stable.
//
// Public API:
//   lower(typed, source_file) → SfgGraph  — lowers TypedAst to SFG stub
//   SfgGraph                             — flat representation of gain→output path
//   GainNode                             — gain primitive with param_name and source_line

pub mod graph;
pub mod node;

pub use graph::SfgGraph;
pub use node::GainNode;

use sequins_types::TypedAst;

/// Lower a type-checked AST into a Phase 2 SFG stub.
///
/// Extracts plugin name and constructs a `SfgGraph` with an implicit `GainNode`.
/// In Phase 2, every plugin produces exactly one gain node — the .sqns language
/// does not have `param` syntax yet (that is Phase 4). The gain node is synthesized
/// from the plugin declaration.
///
/// The `source_file` argument is stored in the graph for origin-mapping comments
/// emitted by sequins-codegen (`// GENERATED: from {source_file} line {N}`).
///
/// # Source line heuristic
/// In Phase 2, the plugin declaration is always the first construct in a .sqns file
/// (line 1). The `lower()` API does not receive the raw source string, so we use
/// line 1 as a stable, correct value for Phase 2. Phase 3 will thread the raw source
/// through the IR pipeline to compute exact line numbers from byte offsets.
pub fn lower(typed: &TypedAst, source_file: &str) -> SfgGraph {
    let plugin_name = typed.plugin.name.clone();

    // In Phase 2, gain is implicit — every plugin has a gain parameter at the
    // point where the plugin is declared. The .sqns `param` syntax (Phase 4)
    // will drive this from the AST instead.
    //
    // source_line: Phase 2 uses line 1 (plugin is always the first construct).
    // Phase 3 will compute the real line number from span.start + raw source.
    let gain_node = GainNode {
        param_name: "gain".to_string(),
        source_line: 1,
    };

    SfgGraph {
        plugin_name,
        source_file: source_file.to_string(),
        gain_node,
    }
}
