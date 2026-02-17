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
/// from the plugin declaration span for origin-mapping comments in generated code.
///
/// # Panics
/// Panics with `todo!()` until Task 2 (GREEN) implements this function.
pub fn lower(typed: &TypedAst, _source_file: &str) -> SfgGraph {
    todo!(
        "lower() not yet implemented — implement in Task 2 (GREEN phase). \
         TypedAst plugin: {:?}",
        typed.plugin.name
    )
}
