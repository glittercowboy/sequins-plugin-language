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

use chumsky::span::SimpleSpan;
use petgraph::stable_graph::StableDiGraph;
use sequins_types::TypedAst;

use crate::graph::SfgGraph;
use crate::node::{GainNode, SfgNode};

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
pub fn lower(typed: &TypedAst, source_file: &str) -> SfgGraph {
    let plugin_name = typed.plugin.name.clone();

    // In Phase 3, gain is still implicit — every plugin has a gain parameter.
    // The .sqns `param` syntax (Phase 4) will drive this from the AST instead.
    //
    // source_line: Phase 2/3 uses line 1 (plugin is always the first construct).
    // Phase 4 will compute the real line number from span.start + raw source.
    let gain_node = GainNode {
        param_name: "gain".to_string(),
        source_line: 1,
    };

    // Build the petgraph DAG.
    // Nodes are added first, then the directed edge gain→output is added.
    let mut dag: StableDiGraph<SfgNode, ()> = StableDiGraph::new();

    // Add the Gain node. The SfgNode::Gain variant wraps a clone of GainNode
    // so the DAG owns its copy while the public field gain_node is accessible.
    let gain_idx = dag.add_node(SfgNode::Gain(gain_node.clone()));

    // Add the Output sink node. The span is a placeholder (0..0) in Phase 3 —
    // lower() does not receive the raw source bytes yet. Phase 4 will thread
    // byte offsets through the TypedAst for exact source mapping.
    let output_idx = dag.add_node(SfgNode::Output {
        span: SimpleSpan::from(0..0),
    });

    // Add the directed edge: signal flows from gain → output.
    // This represents the gain→output path that codegen emits for the plugin.
    dag.add_edge(gain_idx, output_idx, ());

    SfgGraph {
        plugin_name,
        source_file: source_file.to_string(),
        gain_node,
        dag,
        gain_idx,
        output_idx,
    }
}
