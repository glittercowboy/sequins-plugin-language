// validate.rs — structural validation of the Signal Flow Graph.
//
// graph_validate() checks the DAG for cycles and emits E0500 diagnostics
// with the full cycle path reconstructed for clear error messages.
//
// Error code range: E0500–E0549 (Graph phase, per diagnostic.rs scheme).
//
// Always call graph_validate() before schedule() — schedule() panics on cycles.
// The separation keeps schedule() simple (just toposort) and validation focused.

use petgraph::algo;
use sequins_diagnostics::{DiagnosticBag, Phase};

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
pub fn graph_validate(graph: &SfgGraph) -> DiagnosticBag {
    let mut bag = DiagnosticBag::new();

    match algo::toposort(&graph.dag, None) {
        Ok(_) => {
            // Graph is a valid DAG — no cycles.
        }
        Err(cycle_err) => {
            // toposort found a cycle. The Cycle error contains one node that is
            // part of the cycle. Reconstruct the full cycle path using DFS from
            // that starting node to produce a human-readable error message.
            let cycle_start = cycle_err.node_id();

            // Use DfsPostOrder to walk the graph from the cycle start node.
            // We collect all nodes reachable from cycle_start to build the path.
            // Then find the subsequence that forms the cycle.
            let cycle_path = reconstruct_cycle(&graph.dag, cycle_start);

            // Build the cycle message: "cycle detected in signal flow: gain -> output -> gain"
            let labels: Vec<&str> = cycle_path
                .iter()
                .map(|&idx| {
                    graph
                        .dag
                        .node_weight(idx)
                        .map(|n| n.label())
                        .unwrap_or("<unknown>")
                })
                .collect();
            let path_str = labels.join(" -> ");
            let message = format!("cycle detected in signal flow: {}", path_str);

            // Use the span of the first cycle node for source location.
            let span = graph
                .dag
                .node_weight(cycle_start)
                .map(|n| n.span())
                .unwrap_or_else(|| chumsky::span::SimpleSpan::from(0..0));

            bag.error(
                "E0500",
                span.start,
                span.end,
                message,
                "remove the feedback connection to break the cycle",
                Phase::Graph,
            );
        }
    }

    bag
}

/// Reconstruct the cycle path starting from a known cycle node.
///
/// Uses DFS to find the back-edge that closes the cycle, then returns the
/// sequence of node indices that form the cycle (starting and ending with
/// the same node to make it explicit).
///
/// # Algorithm
/// Walk the graph via DFS from `start`. Track the DFS stack (current path).
/// When we encounter a node already on the current path, we've found the
/// back-edge. Extract that portion of the path as the cycle.
///
/// This gives us the full cycle path for the error message, not just the
/// node that toposort happened to detect first.
fn reconstruct_cycle(
    dag: &petgraph::stable_graph::StableDiGraph<crate::node::SfgNode, ()>,
    start: petgraph::graph::NodeIndex,
) -> Vec<petgraph::graph::NodeIndex> {
    // Walk DFS from start, keeping track of the current path.
    // When a back-edge is found, extract the cycle.
    let mut path: Vec<petgraph::graph::NodeIndex> = Vec::new();
    let mut visited = std::collections::HashSet::new();

    if dfs_cycle(dag, start, &mut path, &mut visited) {
        // path now contains the cycle. Find where the cycle starts (the node
        // that appears twice — once in the middle, once at the end).
        path
    } else {
        // toposort said there's a cycle but DFS from start didn't find it
        // (the cycle might not be reachable from start in the forward direction).
        // Fall back to just the start node — still produces a valid E0500.
        vec![start]
    }
}

/// DFS helper that finds a cycle and records the cycle path.
///
/// Returns true when a cycle is found. The `path` Vec is left containing
/// the cycle sequence (from the cycle start node back to itself).
fn dfs_cycle(
    dag: &petgraph::stable_graph::StableDiGraph<crate::node::SfgNode, ()>,
    node: petgraph::graph::NodeIndex,
    path: &mut Vec<petgraph::graph::NodeIndex>,
    visited: &mut std::collections::HashSet<petgraph::graph::NodeIndex>,
) -> bool {
    // If this node is already on the current DFS path, we've found a cycle.
    if let Some(cycle_start_pos) = path.iter().position(|&n| n == node) {
        // Extract just the cycle portion of the path.
        let cycle: Vec<_> = path[cycle_start_pos..].to_vec();
        // Close the cycle by appending the start node again.
        let mut full_cycle = cycle;
        full_cycle.push(node);
        *path = full_cycle;
        return true;
    }

    // Skip already fully-visited nodes (they don't lead to new cycles from here).
    if visited.contains(&node) {
        return false;
    }

    path.push(node);

    for neighbor in dag.neighbors(node) {
        if dfs_cycle(dag, neighbor, path, visited) {
            return true;
        }
    }

    path.pop();
    visited.insert(node);
    false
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
            param_decls: vec![],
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

    /// Verify that a valid DAG (no cycle) produces an empty diagnostic bag.
    #[test]
    fn test_valid_graph_no_errors() {
        use crate::lower::lower;
        let src = r#"plugin GainPlugin {
    input stereo
    output stereo
}"#;
        let (typed_opt, bag) = sequins_types::check(src, "gain.sqns");
        assert!(!bag.has_errors());
        let typed = typed_opt.unwrap();
        let graph = lower(&typed, "gain.sqns");

        let result = graph_validate(&graph);
        assert!(
            !result.has_errors(),
            "valid gain→output graph must produce no errors, got: {:?}",
            result.diagnostics()
        );
    }
}
