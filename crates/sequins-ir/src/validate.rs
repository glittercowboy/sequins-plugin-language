// validate.rs — structural validation of the Signal Flow Graph.
//
// graph_validate() checks the DAG for cycles and emits E0500 diagnostics
// with the full cycle path reconstructed for clear error messages.
//
// Error code range: E0500–E0549 (Graph phase, per diagnostic.rs scheme).
//
// Always call graph_validate() before schedule() — schedule() panics on cycles.
// The separation keeps schedule() simple (just toposort) and validation focused.

use sequins_diagnostics::DiagnosticBag;

use crate::graph::SfgGraph;

/// Validate the signal flow graph for structural correctness.
///
/// Currently checks for:
///   - Cycles (E0500): signal cannot flow in a loop — this would cause
///     infinite feedback and is not valid in the Sequins DSP model.
///
/// Returns an empty DiagnosticBag on a valid graph.
/// Returns a bag with E0500 errors for each cycle detected.
///
/// # Usage
/// ```ignore
/// let bag = graph_validate(&graph);
/// if bag.has_errors() {
///     // report errors and stop — do not call schedule()
/// }
/// let order = graph.schedule();
/// ```
pub fn graph_validate(_graph: &SfgGraph) -> DiagnosticBag {
    todo!("Task 2: implement cycle detection via petgraph::algo::toposort + Dfs")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chumsky::span::SimpleSpan;
    use petgraph::stable_graph::StableDiGraph;

    use crate::graph::SfgGraph;
    use crate::node::{GainNode, SfgNode};

    /// Verify that graph_validate() detects a cycle and emits E0500 with cycle message.
    ///
    /// Constructs a cyclic graph: gain → output → gain (back-edge), then asserts
    /// that graph_validate() catches it with an E0500 diagnostic.
    ///
    /// This test is a unit test (inside sequins-ir crate) so it can access
    /// pub(crate) fields of SfgGraph to manually construct the cyclic graph.
    ///
    /// RED phase: panics at todo!() in graph_validate().
    #[test]
    fn test_cycle_detection() {
        // Build a graph with an explicit cycle: gain → output → gain (back-edge).
        let mut dag: StableDiGraph<SfgNode, ()> = StableDiGraph::new();

        let gain_node = GainNode {
            param_name: "gain".to_string(),
            source_line: 1,
        };
        let gain_idx = dag.add_node(SfgNode::Gain(gain_node.clone()));
        let output_idx = dag.add_node(SfgNode::Output {
            span: SimpleSpan::from(0..6),
        });

        // Forward edge: gain → output (valid signal flow direction).
        dag.add_edge(gain_idx, output_idx, ());
        // Back-edge: output → gain (creates the cycle we want to detect).
        dag.add_edge(output_idx, gain_idx, ());

        let graph = SfgGraph {
            plugin_name: "GainPlugin".to_string(),
            source_file: "gain.sqns".to_string(),
            gain_node,
            dag,
            gain_idx,
            output_idx,
        };

        let bag = graph_validate(&graph);

        assert!(
            bag.has_errors(),
            "graph_validate() must detect the cycle and produce at least one error"
        );

        let diags = bag.diagnostics();
        assert_eq!(
            diags.len(),
            1,
            "graph_validate() must produce exactly one E0500 for a single cycle"
        );

        let diag = &diags[0];
        assert_eq!(
            diag.code, "E0500",
            "cycle detection must emit code E0500, got {}",
            diag.code
        );

        // Cycle message must mention "cycle" so the error is self-explanatory.
        assert!(
            diag.message.contains("cycle"),
            "E0500 message must describe a cycle, got: '{}'",
            diag.message
        );

        // Hint must be non-empty and actionable.
        assert!(
            !diag.hint.is_empty(),
            "E0500 must include a non-empty hint for fixing the cycle"
        );
    }
}
