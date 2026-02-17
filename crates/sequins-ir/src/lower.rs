// lower.rs — lowers a TypedAst into a petgraph-backed SfgGraph.
//
// lower() is the bridge between the type-checked AST (sequins-types) and the
// Signal Flow Graph IR (sequins-ir). It constructs the petgraph DAG with all
// SfgNode variants and edges representing signal flow.
//
// Phase 3 implementation:
//   - Adds Gain node and Output node to StableDiGraph
//   - Adds directed edge gain→output (signal flows from gain to output sink)
//   - Preserves Phase 2 public API: same signature, same public fields
//
// The lower() signature is unchanged from Phase 2:
//   pub fn lower(&TypedAst, &str) -> SfgGraph
//
// sequins-codegen continues to call lower() via sequins-ir::lower without
// modification — the public API contract is stable.

use sequins_types::TypedAst;

use crate::graph::SfgGraph;

/// Lower a type-checked AST into a petgraph-backed SFG.
///
/// Builds a StableDiGraph<SfgNode, ()> with:
///   - A Gain node (SfgNode::Gain) carrying GainNode metadata
///   - An Output sink node (SfgNode::Output)
///   - A directed edge from gain → output
///
/// The `source_file` argument is stored in the graph for origin-mapping comments
/// emitted by sequins-codegen (`// GENERATED: from {source_file} line {N}`).
///
/// # Public API stability
/// The signature and public fields of the returned SfgGraph are identical to
/// Phase 2: plugin_name, source_file, gain_node. sequins-codegen compiles
/// unchanged against this function.
pub fn lower(_typed: &TypedAst, _source_file: &str) -> SfgGraph {
    todo!("Task 2: implement lower() building StableDiGraph with Gain + Output nodes")
}
