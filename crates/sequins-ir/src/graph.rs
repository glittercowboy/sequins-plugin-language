// graph.rs — SfgGraph backed by a petgraph StableDiGraph.
//
// Phase 3 replaces the Phase 2 flat struct internals with a real petgraph DAG
// while keeping the public API surface stable for sequins-codegen:
//   - plugin_name()  → the original PascalCase plugin name (e.g., "GainPlugin")
//   - crate_name()   → the Cargo package name (e.g., "gainplugin")
//   - source_file    → path to the .sqns source
//   - gain_node      → the implicit gain parameter (Phase 2/3 compat)
//
// Phase 4 additions:
//   - param_decls: Vec<IrParamDecl> — declared parameters for codegen/sim
//
// Phase 8 additions:
//   - EdgeKind enum (Signal | Feedback) — edge type on StableDiGraph
//   - dag: StableDiGraph<SfgNode, EdgeKind> — feedback edges excluded from toposort
//   - schedule() runs toposort on signal-edge-only filtered view (EdgeFiltered)
//   - predecessors() filters to Signal edges only (FIFO order preserved)
//   - feedback_predecessors() returns Feedback-edge predecessors
//
// Internals (pub(crate) — visible within sequins-ir only):
//   - dag: StableDiGraph<SfgNode, EdgeKind> — the actual signal flow graph
//   - gain_idx: NodeIndex — petgraph index of the gain node (Phase 2/3 compat)
//   - output_idx: NodeIndex — petgraph index of the output sink node
//
// schedule() is the single source of topological ordering for both codegen and sim.

use petgraph::graph::NodeIndex;
use petgraph::stable_graph::StableDiGraph;
use petgraph::visit::EdgeRef;

use crate::node::{GainNode, IrParamDecl, SfgNode};

/// Edge kind for the SFG directed graph.
///
/// Signal edges represent zero-delay signal flow — used in topological scheduling.
/// Feedback edges represent 1-sample-delayed feedback paths — excluded from toposort.
///
/// A cycle through only Feedback edges is a valid feedback path (ROUTE-05).
/// A cycle through any Signal edge is an algebraic loop (E0500).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    /// Zero-delay signal flow — used in topological scheduling.
    Signal,
    /// 1-sample-delayed feedback edge — excluded from toposort.
    Feedback,
}

/// Signal Flow Graph backed by a petgraph StableDiGraph<SfgNode, ()>.
///
/// Created by `lower(TypedAst, source_file)`. Consumed by `sequins-codegen`
/// to emit nih-plug Rust source, and by the simulation backend (Phase 3+) to
/// evaluate the DSP graph.
///
/// The public API (plugin_name, crate_name, source_file, gain_node) is
/// unchanged from Phase 2 — sequins-codegen compiles against this without
/// modification. Phase 4 adds `param_decls` for parameter metadata.
#[derive(Debug, Clone)]
pub struct SfgGraph {
    /// PascalCase plugin name as declared in the .sqns source (e.g., "GainPlugin").
    /// Used directly as the Rust struct name in generated code.
    pub plugin_name: String,

    /// Path to the .sqns source file that produced this graph.
    /// Used in `// GENERATED: from {source_file}` comments.
    pub source_file: String,

    /// The implicit gain node for the gain→output signal path.
    /// Stable public API — codegen accesses param_name and source_line here.
    /// For Phase 4 plugins with a process block, this is a synthesized placeholder.
    pub gain_node: GainNode,

    /// Parameter declarations lowered from the params block.
    /// Empty vec for plugins without a params block (backward compat: gain plugin).
    /// For Phase 4 plugins, each entry maps to a FloatParam in codegen.
    pub param_decls: Vec<IrParamDecl>,

    /// Static latency declaration in samples (TOOL-07).
    /// When Some(n), codegen emits `context.set_latency_samples(n)` in initialize().
    /// None when no `latency: N` is declared in the plugin block.
    pub latency: Option<u32>,

    /// The petgraph DAG representing the signal flow graph.
    /// Edges are directed: source → sink (signal flows along edge direction).
    /// Edge weight is EdgeKind: Signal edges used for toposort, Feedback edges excluded.
    /// pub(crate) — only sequins-ir internals use this directly.
    // Allow dead_code: used in #[cfg(test)] and will be used by simulation backend (Phase 3+).
    #[allow(dead_code)]
    pub(crate) dag: StableDiGraph<SfgNode, EdgeKind>,

    /// Petgraph index of the Gain node in the DAG.
    #[allow(dead_code)]
    pub(crate) gain_idx: NodeIndex,

    /// Petgraph index of the Output sink node in the DAG.
    #[allow(dead_code)]
    pub(crate) output_idx: NodeIndex,
}

impl SfgGraph {
    /// Returns the Cargo package name for the generated crate.
    ///
    /// Converts the PascalCase plugin name to all-lowercase (no separators).
    /// Example: "GainPlugin" → "gainplugin"
    ///
    /// This matches the Cargo.toml package name convention used by sequins-codegen
    /// when generating the intermediate Rust project.
    pub fn crate_name(&self) -> String {
        self.plugin_name.to_lowercase()
    }

    /// Returns the PascalCase plugin name for use in generated Rust identifiers.
    ///
    /// This is the same as `self.plugin_name` but accessed via a method to
    /// keep the codegen side's dependency on the field transparent.
    pub fn plugin_name(&self) -> &str {
        &self.plugin_name
    }

    /// Returns the nodes in topological order (sources first, sinks last).
    ///
    /// This is the single source of ordering for both codegen (parameter declaration
    /// order) and the simulation backend (evaluation order). Both must use schedule()
    /// to guarantee consistent ordering.
    ///
    /// Phase 8: Runs toposort on a signal-edge-only view of the graph (EdgeFiltered).
    /// Feedback edges are excluded from toposort — they represent 1-sample-delayed
    /// paths that do not create true topological constraints. The DAG remains acyclic
    /// for scheduling purposes because only Signal edges are considered.
    ///
    /// # Panics
    /// Panics if the signal-edge graph contains a cycle. Always call graph_validate()
    /// before schedule(). A signal-edge cycle is a bug in the lowering step.
    pub fn schedule(&self) -> Vec<NodeIndex> {
        // Build a view containing only Signal edges for toposort.
        // Feedback edges are excluded — they close the loop via plugin struct state,
        // not through DAG edges, so they do not affect topological ordering.
        let signal_only = petgraph::visit::EdgeFiltered::from_fn(&self.dag, |e| {
            *e.weight() == EdgeKind::Signal
        });
        match petgraph::algo::toposort(&signal_only, None) {
            Ok(order) => order,
            Err(cycle) => panic!(
                "schedule() called on a graph with a signal-edge cycle at node {:?}. \
                 Call graph_validate() before schedule() to detect and report cycles. \
                 Feedback cycles (all-Feedback edges) are valid and excluded from toposort.",
                cycle.node_id()
            ),
        }
    }

    /// Returns the SfgNode data for each node in topological order.
    ///
    /// This is the external-crate-accessible counterpart to schedule(): it exposes
    /// the node data (SfgNode variants) in topological order without leaking the
    /// petgraph NodeIndex internals.
    ///
    /// Used by the simulation backend (sequins-sim) to map SfgNode variants to
    /// fundsp AudioUnit instances in the correct evaluation order.
    ///
    /// # Panics
    /// Panics if the graph contains a cycle (see schedule()).
    pub fn schedule_nodes(&self) -> Vec<&SfgNode> {
        self.schedule()
            .into_iter()
            .map(|idx| {
                self.dag
                    .node_weight(idx)
                    .expect("schedule() returned an invalid NodeIndex — this is a bug in sequins-ir")
            })
            .collect()
    }

    /// Returns only the nodes that are connected (have at least one edge) in topological order.
    ///
    /// This filters out synthetic placeholder nodes (like the implicit gain node added by
    /// `lower_with_process` for backward-compat) that have no edges in the DAG.
    ///
    /// Used by Phase 4 codegen and simulation backends to skip placeholder nodes.
    ///
    /// # Panics
    /// Panics if the graph contains a cycle (see schedule()).
    pub fn schedule_connected_nodes(&self) -> Vec<&SfgNode> {
        self.schedule()
            .into_iter()
            .filter(|&idx| {
                // Include nodes with at least one incoming or outgoing edge
                self.dag.edges(idx).next().is_some()
                    || self.dag
                        .edges_directed(idx, petgraph::Direction::Incoming)
                        .next()
                        .is_some()
            })
            .map(|idx| {
                self.dag
                    .node_weight(idx)
                    .expect("schedule() returned an invalid NodeIndex — this is a bug in sequins-ir")
            })
            .collect()
    }

    /// Returns (schedule_position, &SfgNode) pairs for connected nodes in topological order.
    ///
    /// Position is the 0-based index within the connected schedule. Synthetic placeholder
    /// nodes (unconnected gain nodes from lower_with_process) are excluded.
    ///
    /// Used by codegen to derive indexed state field names (n{pos}_biquad_x1_l) and
    /// named bus variables (n{pos}_out_l) for collision-free multi-instance support.
    ///
    /// # Panics
    /// Panics if the graph contains a cycle (see schedule()).
    pub fn schedule_connected_nodes_indexed(&self) -> Vec<(usize, &SfgNode)> {
        self.schedule()
            .into_iter()
            .filter(|&idx| {
                self.dag.edges(idx).next().is_some()
                    || self.dag.edges_directed(idx, petgraph::Direction::Incoming).next().is_some()
            })
            .map(|idx| {
                self.dag.node_weight(idx)
                    .expect("schedule() returned invalid NodeIndex")
            })
            .enumerate()
            .collect()
    }

    /// Returns the Signal-edge predecessor NodeIndex values for the given node index.
    ///
    /// In the SFG DAG, edges are directed source → sink (signal flows along edges).
    /// Predecessors of a node are those nodes that produce signal feeding into it.
    ///
    /// **Phase 8:** Only Signal-edge predecessors are returned. Feedback edges are
    /// excluded here — use feedback_predecessors() to get Feedback-edge predecessors.
    ///
    /// **Ordering guarantee:** Predecessors are returned in the order the edges were added
    /// to the graph (insertion order, FIFO). This is important for multi-predecessor nodes
    /// like Mix and Add, where argument order (`a` before `b`) determines signal semantics.
    ///
    /// petgraph's StableDiGraph `edges_directed(Incoming)` returns edges in reverse insertion
    /// order (LIFO — last added is first iterated). We reverse the result here to restore
    /// insertion order so that callers can rely on `preds[0] = first-connected = a`.
    ///
    /// This is used by codegen and simulation to gather input signals from predecessor
    /// nodes when evaluating a node in topological order.
    pub fn predecessors(&self, idx: NodeIndex) -> Vec<NodeIndex> {
        let mut preds: Vec<NodeIndex> = self.dag
            .edges_directed(idx, petgraph::Direction::Incoming)
            .filter(|e| *e.weight() == EdgeKind::Signal)
            .map(|edge| edge.source())
            .collect();
        // Reverse to get insertion order (petgraph iterates incoming edges in LIFO order)
        preds.reverse();
        preds
    }

    /// Returns the Feedback-edge predecessor NodeIndex values for the given node index.
    ///
    /// Used by validate_feedback_loops() and codegen to find what signal feeds back
    /// into a Feedback node via EdgeKind::Feedback edges.
    ///
    /// Returns predecessors in insertion order (FIFO) — reversed from petgraph's LIFO.
    pub fn feedback_predecessors(&self, idx: NodeIndex) -> Vec<NodeIndex> {
        let mut preds: Vec<NodeIndex> = self.dag
            .edges_directed(idx, petgraph::Direction::Incoming)
            .filter(|e| *e.weight() == EdgeKind::Feedback)
            .map(|edge| edge.source())
            .collect();
        // Reverse to get insertion order (petgraph iterates incoming edges in LIFO order)
        preds.reverse();
        preds
    }

    /// Returns the SfgNode for the given NodeIndex, if it exists.
    ///
    /// Used by the simulation backend together with `schedule()` and `predecessors()` to
    /// implement multi-node signal routing without leaking petgraph internals.
    pub fn node_data(&self, idx: NodeIndex) -> Option<&SfgNode> {
        self.dag.node_weight(idx)
    }

    /// Returns a map from NodeIndex to schedule position for connected nodes.
    ///
    /// Used by codegen to resolve predecessor positions when emitting code for
    /// multi-predecessor nodes (Mix, Add, Multiply). The schedule position maps
    /// directly to the `n{pos}_out_l/r` named bus variable in generated code.
    ///
    /// Unconnected nodes (synthetic placeholder gain nodes) are excluded.
    ///
    /// # Panics
    /// Panics if the graph contains a cycle (see schedule()).
    pub fn node_to_position(&self) -> std::collections::HashMap<NodeIndex, usize> {
        self.schedule()
            .into_iter()
            .filter(|&idx| {
                self.dag.edges(idx).next().is_some()
                    || self.dag.edges_directed(idx, petgraph::Direction::Incoming).next().is_some()
            })
            .enumerate()
            .map(|(pos, idx)| (idx, pos))
            .collect()
    }

    /// Returns the connected schedule with (position, NodeIndex, &SfgNode) triples.
    ///
    /// Used by codegen to iterate the schedule while also having access to NodeIndex
    /// for predecessor lookups on multi-fan-in nodes (Mix, Add, Multiply).
    ///
    /// Unconnected nodes (synthetic placeholder gain nodes) are excluded.
    ///
    /// # Panics
    /// Panics if the graph contains a cycle (see schedule()).
    pub fn schedule_connected_with_idx(&self) -> Vec<(usize, NodeIndex, &SfgNode)> {
        self.schedule()
            .into_iter()
            .filter(|&idx| {
                self.dag.edges(idx).next().is_some()
                    || self.dag.edges_directed(idx, petgraph::Direction::Incoming).next().is_some()
            })
            .map(|idx| (idx, self.dag.node_weight(idx).expect("schedule() returned invalid NodeIndex")))
            .enumerate()
            .map(|(pos, (idx, node))| (pos, idx, node))
            .collect()
    }
}

// NOTE: SfgGraph no longer derives Serialize because StableDiGraph does not
// implement Serialize. The snapshot tests in Phase 3 assert on individual
// fields (plugin_name, gain_node) rather than the whole struct. If full
// serialization is needed in future, implement a custom Serialize that
// serializes only the public API fields.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::SfgNode;

    /// Helper: get a SfgGraph via lower() from a valid gain plugin source.
    fn make_gain_graph() -> SfgGraph {
        use crate::lower::lower;
        let src = r#"plugin GainPlugin {
    input stereo
    output stereo
}"#;
        let (typed_opt, bag) = sequins_types::check(src, "gain.sqns");
        assert!(!bag.has_errors(), "test setup: {:?}", bag.diagnostics());
        let typed = typed_opt.expect("test setup: no TypedAst");
        lower(&typed, "gain.sqns")
    }

    /// Verify that lower() produces a DAG with exactly gain + output nodes.
    ///
    /// After Phase 3 implementation, the StableDiGraph must have:
    ///   - Node count of 2 (one Gain node, one Output node)
    ///   - Edge count of 1 (gain → output)
    ///
    /// RED phase: panics at todo!() in lower().
    #[test]
    fn test_sfg_has_dag_nodes() {
        let graph = make_gain_graph();

        assert_eq!(
            graph.dag.node_count(),
            2,
            "DAG must have exactly 2 nodes: Gain and Output"
        );
        assert_eq!(
            graph.dag.edge_count(),
            1,
            "DAG must have exactly 1 edge: gain → output"
        );

        let gain_data = graph
            .dag
            .node_weight(graph.gain_idx)
            .expect("gain_idx must be valid");
        assert!(
            matches!(gain_data, SfgNode::Gain(_)),
            "gain_idx must point to SfgNode::Gain"
        );

        let output_data = graph
            .dag
            .node_weight(graph.output_idx)
            .expect("output_idx must be valid");
        assert!(
            matches!(output_data, SfgNode::Output { .. }),
            "output_idx must point to SfgNode::Output"
        );
    }

    /// Verify that schedule() returns nodes in topological order (gain before output).
    ///
    /// Topological order guarantees inputs are evaluated before the node itself —
    /// a fundamental DSP invariant.
    ///
    /// RED phase: panics at todo!() in lower() or schedule().
    #[test]
    fn test_schedule_topological_order() {
        let graph = make_gain_graph();
        let order = graph.schedule();

        assert_eq!(order.len(), 2, "schedule() must return all 2 nodes");

        let gain_pos = order
            .iter()
            .position(|&idx| idx == graph.gain_idx)
            .expect("gain_idx must be in schedule");
        let output_pos = order
            .iter()
            .position(|&idx| idx == graph.output_idx)
            .expect("output_idx must be in schedule");

        assert!(
            gain_pos < output_pos,
            "gain (pos {}) must appear before output (pos {}) in topological order",
            gain_pos,
            output_pos
        );
    }

    /// Verify schedule_connected_nodes_indexed() on a multi-node process graph.
    ///
    /// Uses a filter plugin source with input → filter lp → output.
    /// Asserts:
    ///   1. Positions are sequential 0, 1, 2, ...
    ///   2. Indexed node count equals schedule_connected_nodes().len()
    ///   3. Node types at each position match expected order (Input, Filter, Output)
    ///
    /// Synthetic placeholder gain nodes added by lower_with_process are excluded.
    #[test]
    fn test_schedule_connected_nodes_indexed() {
        use crate::lower::lower;
        let src = r#"plugin FilterPlugin {
    input stereo
    output stereo
}

params {
    param freq: Hz = 1000 [20..20000]
}

process {
    input -> filter lp(freq: freq, q: 0.7) -> output
}"#;
        let (typed_opt, bag) = sequins_types::check(src, "filter.sqns");
        assert!(!bag.has_errors(), "test setup: {:?}", bag.diagnostics());
        let typed = typed_opt.expect("test setup: no TypedAst");
        let graph = lower(&typed, "filter.sqns");

        let indexed = graph.schedule_connected_nodes_indexed();
        let connected = graph.schedule_connected_nodes();

        // Positions must be sequential 0, 1, 2, ...
        for (expected_pos, (actual_pos, _node)) in indexed.iter().enumerate() {
            assert_eq!(
                *actual_pos, expected_pos,
                "position at slot {} must be {}, got {}",
                expected_pos, expected_pos, actual_pos
            );
        }

        // Indexed count must equal connected count.
        assert_eq!(
            indexed.len(),
            connected.len(),
            "schedule_connected_nodes_indexed() must return the same count as schedule_connected_nodes()"
        );

        // Node types must match at each position.
        for (pos, ((_idx_pos, indexed_node), connected_node)) in
            indexed.iter().zip(connected.iter()).enumerate()
        {
            assert_eq!(
                std::mem::discriminant(*indexed_node),
                std::mem::discriminant(*connected_node),
                "node type mismatch at position {}: indexed={:?}, connected={:?}",
                pos,
                indexed_node,
                connected_node
            );
        }

        // Must have at least Input, Filter, Output (3 connected nodes).
        assert!(
            indexed.len() >= 3,
            "filter process graph must have at least 3 connected nodes, got {}",
            indexed.len()
        );

        // First node must be Input, last must be Output.
        assert!(
            matches!(indexed[0].1, SfgNode::Input { .. }),
            "first connected node must be Input, got {:?}",
            indexed[0].1
        );
        assert!(
            matches!(indexed[indexed.len() - 1].1, SfgNode::Output { .. }),
            "last connected node must be Output, got {:?}",
            indexed[indexed.len() - 1].1
        );
    }
}
