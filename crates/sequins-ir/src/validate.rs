// validate.rs — structural validation of the Signal Flow Graph.
//
// graph_validate() checks the DAG for cycles and emits E0500 diagnostics
// with the full cycle path reconstructed for clear error messages.
//
// validate_signal_types() enforces TYPE-01 and TYPE-02:
//   TYPE-01: Oscillator and Envelope nodes produce SignalType::Control.
//            All other DSP nodes produce SignalType::Audio.
//   TYPE-02: A control signal cannot be routed directly to audio output.
//            Emits E0420 with a fix hint pointing to multiply().
//
// validate_dc_blocker() implements COMP-01:
//   COMP-01: Auto-insert DcBlocker after Feedback paths that lack one.
//            Emits W0001 warning when auto-insertion occurs.
//            Waveshaper stub: Phase 9 will activate waveshaper check here.
//
// Error code range: E0500–E0549 (Graph phase, per diagnostic.rs scheme).
// Error code E0420: signal type error (TypeChecker phase).
// Warning code W0001: COMP-01 DC blocker auto-inserted (Graph phase).
//
// Always call graph_validate() before schedule() — schedule() panics on cycles.
// The separation keeps schedule() simple (just toposort) and validation focused.

use petgraph::algo;
use petgraph::visit::EdgeRef;
use sequins_diagnostics::{DiagnosticBag, Phase};

use crate::graph::{EdgeKind, SfgGraph};
use crate::node::SfgNode;

/// Signal type classification for SFG nodes.
///
/// Audio signals represent actual audio data flowing through the plugin.
/// Control signals represent modulation data (LFO output, envelope levels)
/// that should NOT be routed directly to audio output.
///
/// TYPE-01: Oscillator and Envelope nodes produce Control signals.
/// All other DSP nodes produce or pass through Audio signals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalType {
    /// Audio signal — valid as input to DSP nodes and audio output
    Audio,
    /// Control signal — valid as modulator but NOT as direct audio output
    Control,
}

/// Returns the signal type produced by a node.
///
/// TYPE-01: Oscillator and Envelope → Control; everything else → Audio.
/// multiply() is special: output is Audio when the primary input is Audio
/// (regardless of modulator type). This is semantically correct: multiplying
/// audio by an envelope produces a shaped audio signal.
fn node_signal_type(node: &SfgNode) -> SignalType {
    match node {
        SfgNode::Oscillator(_) => SignalType::Control,
        SfgNode::Envelope(_) => SignalType::Control,
        SfgNode::Lfo(_) => SignalType::Control,
        SfgNode::EnvFollower(_) => SignalType::Audio, // envelope output is usable as audio (amplitude gain)
        SfgNode::Allpass(_) => SignalType::Audio,
        SfgNode::Waveshaper(_) => SignalType::Audio,
        SfgNode::Noise(_) => SignalType::Audio,
        _ => SignalType::Audio,
    }
}

/// Validate that no control signal flows directly to the audio output.
///
/// Walks the SFG schedule and checks each node feeding into the Output node.
/// If a predecessor of Output produces a Control signal, emits E0420.
///
/// TYPE-02: control signal → output = compile error with fix hint.
///
/// Note: This validation runs AFTER graph_validate() (cycle detection).
/// The graph is guaranteed to be a valid DAG at this point.
pub fn validate_signal_types(graph: &SfgGraph, bag: &mut DiagnosticBag) {
    let schedule = graph.schedule();

    for &idx in &schedule {
        if let Some(SfgNode::Output { .. }) = graph.node_data(idx) {
            // Check all predecessors of the Output node
            for pred_idx in graph.predecessors(idx) {
                if let Some(pred_node) = graph.node_data(pred_idx) {
                    if node_signal_type(pred_node) == SignalType::Control {
                        let span = pred_node.span();
                        bag.error(
                            "E0420",
                            span.start,
                            span.end,
                            "control signal cannot be routed directly to audio output",
                            "Use multiply(input, lfo_signal) to modulate audio with the control signal, \
                             or use gain() to scale the signal to audio range. \
                             Control signals (from osc/envelope) are modulation data, not audio.",
                            Phase::TypeChecker,
                        );
                    }
                }
            }
        }
    }
}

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

    // Phase 8: Run toposort on signal-edge-only view.
    // Feedback edges are excluded — a cycle composed entirely of Feedback edges
    // is a valid feedback path (ROUTE-05). Only Signal-edge cycles are E0500.
    let signal_only = petgraph::visit::EdgeFiltered::from_fn(&graph.dag, |e| {
        *e.weight() == EdgeKind::Signal
    });

    match algo::toposort(&signal_only, None) {
        Ok(_) => {
            // Signal-edge graph is a valid DAG — no signal cycles.
        }
        Err(cycle_err) => {
            // toposort found a signal-edge cycle. The Cycle error contains one node that is
            // part of the cycle. Reconstruct the full cycle path using DFS from
            // that starting node to produce a human-readable error message.
            let cycle_start = cycle_err.node_id();

            // Reconstruct the cycle using signal-edges only.
            // This prevents feedback back-edges from appearing in cycle error messages.
            let cycle_path = reconstruct_cycle_signal_only(&graph.dag, cycle_start);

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

/// Validate that every feedback cycle in the SFG contains at least one Delay node.
///
/// A feedback cycle without a Delay node is an algebraic loop — computing the current
/// output requires knowing the current output, which is undefined (E0321).
///
/// This pass runs AFTER graph_validate() (which checks for signal-edge cycles).
/// Here we find cycles formed by Feedback edges and verify the DSP path within
/// each cycle contains a Delay node.
///
/// ROUTE-06: Feedback path without a delay → E0321.
pub fn validate_feedback_loops(graph: &SfgGraph, bag: &mut DiagnosticBag) {
    for &idx in &graph.schedule() {
        if let Some(SfgNode::Feedback(fb_node)) = graph.node_data(idx) {
            // Find the feedback-edge source: the node connected via EdgeKind::Feedback
            let fb_preds = graph.feedback_predecessors(idx);
            if fb_preds.is_empty() {
                // Feedback node with no back-edge source: compiler/lowering issue, skip.
                continue;
            }
            let source_idx = fb_preds[0];
            if !path_contains_delay(graph, source_idx) {
                bag.error(
                    "E0321",
                    fb_node.span.start,
                    fb_node.span.end,
                    "feedback path contains no delay node — this creates an algebraic loop",
                    "Insert a delay node inside the feedback path to enforce 1-sample delay",
                    Phase::Graph,
                );
            }
        }
    }
}

/// Returns true if any node reachable from `start` via Signal-edge predecessors is a Delay node.
///
/// Used by validate_feedback_loops() to check if the feedback path includes
/// a Delay that enforces the required 1-sample delay.
fn path_contains_delay(graph: &SfgGraph, start: petgraph::graph::NodeIndex) -> bool {
    // BFS/DFS from start via Signal-edge predecessors.
    // The feedback path flows from the Feedback node's source back through DSP nodes.
    // If any visited node is a Delay, the 1-sample delay requirement is satisfied.
    let mut visited = std::collections::HashSet::new();
    let mut stack = vec![start];
    while let Some(idx) = stack.pop() {
        if visited.contains(&idx) {
            continue;
        }
        visited.insert(idx);
        if matches!(graph.node_data(idx), Some(SfgNode::Delay(_))) {
            return true;
        }
        for pred_idx in graph.predecessors(idx) {
            stack.push(pred_idx);
        }
    }
    false
}

// ── COMP-01: DC blocker auto-insertion ──────────────────────────────────────

/// Validate that Feedback paths are followed by a DcBlocker node.
///
/// COMP-01: Feedback loops can accumulate DC offset — a common DSP bug that
/// produces clicks, pops, or speaker damage. The DcBlocker is a first-order
/// high-pass IIR that removes DC offset.
///
/// If no DcBlocker is present after a Feedback node's Signal output:
///   - Auto-insert a DcBlocker node between the Feedback node and its successor.
///   - Emit W0001 warning explaining the auto-insertion and how to suppress it.
///
/// If an explicit DcBlocker already follows the Feedback node (user-supplied):
///   - Do nothing. No warning emitted.
///
/// Phase 9 stub: Waveshaper paths will also be checked here. The stub is a
/// no-op in Phase 8 — add SfgNode::Waveshaper arm when waveshaper lands.
///
/// # Mutability
/// Takes `&mut SfgGraph` because it may add DcBlocker nodes and rewire edges.
pub fn validate_dc_blocker(graph: &mut crate::graph::SfgGraph, bag: &mut DiagnosticBag) {
    // Collect Feedback node indices first (can't mutate graph while iterating schedule).
    // schedule() returns only signal-edge-connected nodes in topological order.
    // Collect Feedback and Waveshaper node indices — both need DC blocker check (COMP-01).
    let feedback_indices: Vec<petgraph::graph::NodeIndex> = graph
        .schedule()
        .into_iter()
        .filter(|&idx| matches!(graph.dag.node_weight(idx), Some(SfgNode::Feedback(_)) | Some(SfgNode::Waveshaper(_))))
        .collect();

    for feedback_idx in feedback_indices {
        // Check if any Signal-edge successor path from this Feedback node contains a DcBlocker.
        // The path starts from the Feedback node's Signal-edge successors (not predecessors).
        if path_has_dc_blocker(&graph.dag, feedback_idx) {
            // Explicit dc_blocker already present — no auto-insertion needed.
            continue;
        }

        // No DcBlocker found on the path from this Feedback node.
        // Auto-insert one between the Feedback node and its first Signal-edge successor.

        // Find all Signal-edge successors of the Feedback node.
        let signal_successors: Vec<(petgraph::graph::EdgeIndex, petgraph::graph::NodeIndex)> =
            graph.dag
                .edges_directed(feedback_idx, petgraph::Direction::Outgoing)
                .filter(|e| *e.weight() == EdgeKind::Signal)
                .map(|e| (e.id(), e.target()))
                .collect();

        if signal_successors.is_empty() {
            // No signal successors — this Feedback node is a DAG sink (unusual).
            // No auto-insertion possible; skip.
            continue;
        }

        // Auto-insert DcBlocker between Feedback node and each Signal-edge successor.
        // In the common case there is exactly one successor, but handle multiple to be safe.
        for (edge_id, successor_idx) in signal_successors {
            // Remove the edge from feedback_idx → successor_idx.
            graph.dag.remove_edge(edge_id);

            // Add the auto-inserted DcBlocker node.
            let dc_span = chumsky::span::SimpleSpan::from(0..0); // synthesized span
            let dc_idx = graph.dag.add_node(SfgNode::DcBlocker {
                span: dc_span,
                auto_inserted: true,
            });

            // Wire: feedback_idx → dcblocker_idx → successor_idx
            graph.dag.add_edge(feedback_idx, dc_idx, EdgeKind::Signal);
            graph.dag.add_edge(dc_idx, successor_idx, EdgeKind::Signal);
        }

        // Emit W0001 warning once per Feedback/Waveshaper node that needed auto-insertion.
        let node_label = graph.dag.node_weight(feedback_idx).map(|n| n.label()).unwrap_or("unknown");
        bag.warn(
            "W0001",
            0,
            0,
            format!("DC blocker auto-inserted after {node_label} path — can accumulate DC offset"),
            "Add `dc_blocker` explicitly in your process chain to suppress this warning. \
             Example: waveshaper(drive: d) -> dc_blocker -> output",
            Phase::Graph,
        );
    }
}

/// Returns true if any node reachable from `start` via Signal-edge successors is a DcBlocker.
///
/// BFS from `start` following outgoing Signal edges. Returns true if any visited
/// node is SfgNode::DcBlocker. Used by validate_dc_blocker() to check whether
/// the user already placed an explicit dc_blocker after a Feedback node.
fn path_has_dc_blocker(
    dag: &petgraph::stable_graph::StableDiGraph<SfgNode, EdgeKind>,
    start: petgraph::graph::NodeIndex,
) -> bool {
    let mut visited = std::collections::HashSet::new();
    let mut stack = vec![start];
    while let Some(idx) = stack.pop() {
        if visited.contains(&idx) {
            continue;
        }
        visited.insert(idx);
        if matches!(dag.node_weight(idx), Some(SfgNode::DcBlocker { .. })) {
            return true;
        }
        // Follow Signal-edge successors (outgoing direction — downstream of this node).
        for edge in dag.edges_directed(idx, petgraph::Direction::Outgoing) {
            if *edge.weight() == EdgeKind::Signal {
                stack.push(edge.target());
            }
        }
    }
    false
}

/// Reconstruct the cycle path starting from a known cycle node, following only Signal edges.
///
/// Phase 8: Uses signal-edge-only traversal so feedback back-edges do not appear
/// in cycle error messages (they are not errors — only Signal-edge cycles are E0500).
///
/// Uses DFS to find the back-edge that closes the cycle, then returns the
/// sequence of node indices that form the cycle (starting and ending with
/// the same node to make it explicit).
///
/// # Algorithm
/// Walk the graph via DFS from `start` using Signal edges only. Track the DFS stack.
/// When we encounter a node already on the current path, we've found the back-edge.
/// Extract that portion of the path as the cycle.
fn reconstruct_cycle_signal_only(
    dag: &petgraph::stable_graph::StableDiGraph<crate::node::SfgNode, EdgeKind>,
    start: petgraph::graph::NodeIndex,
) -> Vec<petgraph::graph::NodeIndex> {
    // Walk DFS from start via Signal edges, keeping track of the current path.
    // When a back-edge is found, extract the cycle.
    let mut path: Vec<petgraph::graph::NodeIndex> = Vec::new();
    let mut visited = std::collections::HashSet::new();

    if dfs_cycle_signal_only(dag, start, &mut path, &mut visited) {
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

/// DFS helper that finds a Signal-edge cycle and records the cycle path.
///
/// Returns true when a cycle is found. The `path` Vec is left containing
/// the cycle sequence (from the cycle start node back to itself).
/// Only follows Signal-weight edges — Feedback edges are ignored.
fn dfs_cycle_signal_only(
    dag: &petgraph::stable_graph::StableDiGraph<crate::node::SfgNode, EdgeKind>,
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

    // Only follow Signal-weighted edges — skip Feedback edges
    let signal_neighbors: Vec<_> = dag
        .edges_directed(node, petgraph::Direction::Outgoing)
        .filter(|e| *e.weight() == EdgeKind::Signal)
        .map(|e| e.target())
        .collect();

    for neighbor in signal_neighbors {
        if dfs_cycle_signal_only(dag, neighbor, path, visited) {
            return true;
        }
    }

    path.pop();
    visited.insert(node);
    false
}

// ── SAFE-01: raw_dsp warning ──────────────────────────────────────────────────

/// Emit W0002 warning for every `raw_dsp` block in the signal flow graph.
///
/// SAFE-01: raw_dsp blocks inject verbatim Rust code — the compiler cannot
/// verify RT-safety. The warning reminds the author that allocation-free,
/// realtime-safe code is their responsibility.
///
/// Called from both `sequins build` and `sequins test` pipelines.
pub fn validate_raw_dsp_warning(graph: &SfgGraph, bag: &mut DiagnosticBag) {
    let schedule = graph.schedule();
    for &idx in &schedule {
        if let Some(SfgNode::RawDsp { span, .. }) = graph.node_data(idx) {
            bag.warn(
                "W0002",
                span.start,
                span.end,
                "raw_dsp block detected — RT-safety is the author's responsibility",
                "Avoid heap allocations (Vec::new, Box::new, String::from) inside raw_dsp. \
                 Pre-allocate state in plugin struct fields. Run `sequins test` to catch \
                 obvious allocation patterns via static analysis.",
                Phase::Graph,
            );
        }
    }
}

// ── SAFE-02: RT-safety static analysis ──────────────────────────────────────

/// Validate that raw_dsp blocks do not contain known RT-unsafe allocation patterns.
///
/// SAFE-02: Scans all `SfgNode::RawDsp` blocks for heap allocation patterns:
/// Vec::new(), Box::new(), String::from(), format!(), vec![], etc.
///
/// On match: emits E0600 error with the matched pattern name and a hint to use
/// stack-allocated alternatives.
///
/// Called from both `sequins build` and `sequins test` pipelines.
pub fn validate_raw_dsp_rt_safety(graph: &SfgGraph, bag: &mut DiagnosticBag) {
    let allocation_patterns = [
        "Vec::new()", "Vec::with_capacity(", "Box::new(", "Box::default(",
        "String::new()", "String::from(", "HashMap::new(", "BTreeMap::new(",
        "vec![", ".to_string()", "format!(",
    ];

    let schedule = graph.schedule();
    for &idx in &schedule {
        if let Some(SfgNode::RawDsp { code, span, .. }) = graph.node_data(idx) {
            for pattern in &allocation_patterns {
                if code.contains(pattern) {
                    bag.error(
                        "E0600",
                        span.start,
                        span.end,
                        format!("raw_dsp block contains RT-unsafe allocation: '{pattern}'"),
                        "Remove heap allocations from raw_dsp blocks. Pre-allocate state in \
                         plugin struct fields or use stack-allocated alternatives.".to_string(),
                        Phase::Graph,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chumsky::span::SimpleSpan;
    use petgraph::stable_graph::StableDiGraph;

    use crate::graph::{EdgeKind, SfgGraph};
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
        // Both edges are Signal edges — this is a true algebraic loop (E0500).
        let mut dag: StableDiGraph<SfgNode, EdgeKind> = StableDiGraph::new();

        let gain_node = GainNode {
            param_name: "gain".to_string(),
            source_line: 1,
        };
        let gain_idx = dag.add_node(SfgNode::Gain(gain_node.clone()));
        let output_idx = dag.add_node(SfgNode::Output {
            span: SimpleSpan::from(0..6),
        });

        // Forward edge: gain → output (valid signal flow direction).
        dag.add_edge(gain_idx, output_idx, EdgeKind::Signal);
        // Back-edge: output → gain (creates the cycle we want to detect — Signal edge = E0500).
        dag.add_edge(output_idx, gain_idx, EdgeKind::Signal);

        let graph = SfgGraph {
            plugin_name: "GainPlugin".to_string(),
            source_file: "gain.sqns".to_string(),
            gain_node,
            param_decls: vec![],
            latency: None,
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

    // ── TDD Tests for validate_signal_types() — TYPE-01 and TYPE-02 ─────────

    /// Helper: build an SfgGraph by hand with the given dag/output_idx.
    ///
    /// Uses a minimal GainNode placeholder for the gain_idx backward-compat field.
    fn make_graph(
        dag: StableDiGraph<SfgNode, EdgeKind>,
        output_idx: petgraph::graph::NodeIndex,
    ) -> SfgGraph {
        let gain_node = GainNode {
            param_name: "gain".to_string(),
            source_line: 1,
        };
        // Find a gain node or use output_idx as placeholder
        let gain_idx = dag.node_indices()
            .find(|&idx| matches!(dag.node_weight(idx), Some(SfgNode::Gain(_))))
            .unwrap_or(output_idx);
        SfgGraph {
            plugin_name: "TestPlugin".to_string(),
            source_file: "test.sqns".to_string(),
            gain_node,
            param_decls: vec![],
            latency: None,
            dag,
            gain_idx,
            output_idx,
        }
    }

    /// TYPE-02: Oscillator → Output triggers E0420 with "control signal" message
    /// and a hint mentioning "multiply".
    ///
    /// RED phase: fails because validate_signal_types() does not exist.
    #[test]
    fn test_oscillator_to_output_triggers_e0420() {
        use crate::node::OscillatorNode;
        use crate::node::Waveform;

        let mut dag: StableDiGraph<SfgNode, EdgeKind> = StableDiGraph::new();

        let osc_idx = dag.add_node(SfgNode::Oscillator(OscillatorNode {
            waveform: Waveform::Sine,
            freq_param: "rate".to_string(),
            span: SimpleSpan::from(8..20),
        }));
        let output_idx = dag.add_node(SfgNode::Output {
            span: SimpleSpan::from(24..30),
        });
        dag.add_edge(osc_idx, output_idx, EdgeKind::Signal);

        let graph = make_graph(dag, output_idx);

        let mut bag = graph_validate(&graph);
        // graph_validate produces no errors for a valid DAG — then we add signal type check
        assert!(!bag.has_errors(), "graph_validate should not fire on acyclic graph");

        validate_signal_types(&graph, &mut bag);

        assert!(
            bag.has_errors(),
            "Oscillator → Output must trigger E0420 (control signal to audio output)"
        );

        let diags = bag.diagnostics();
        assert_eq!(diags.len(), 1, "Must produce exactly one E0420 diagnostic");

        let diag = &diags[0];
        assert_eq!(diag.code, "E0420", "Error code must be E0420, got {}", diag.code);
        assert!(
            diag.message.contains("control signal"),
            "E0420 message must mention 'control signal', got: '{}'",
            diag.message
        );
        assert!(
            diag.hint.contains("multiply"),
            "E0420 hint must mention 'multiply' as the fix, got: '{}'",
            diag.hint
        );
    }

    /// TYPE-02: Envelope → Output triggers E0420.
    ///
    /// RED phase: fails because validate_signal_types() does not exist.
    #[test]
    fn test_envelope_to_output_triggers_e0420() {
        use crate::node::EnvelopeNode;

        let mut dag: StableDiGraph<SfgNode, EdgeKind> = StableDiGraph::new();

        let env_idx = dag.add_node(SfgNode::Envelope(EnvelopeNode {
            attack_param: "attack".to_string(),
            decay_param: "decay".to_string(),
            sustain_param: "sustain".to_string(),
            release_param: "release".to_string(),
            span: SimpleSpan::from(8..40),
        }));
        let output_idx = dag.add_node(SfgNode::Output {
            span: SimpleSpan::from(44..50),
        });
        dag.add_edge(env_idx, output_idx, EdgeKind::Signal);

        let graph = make_graph(dag, output_idx);

        let mut bag = graph_validate(&graph);
        validate_signal_types(&graph, &mut bag);

        assert!(
            bag.has_errors(),
            "Envelope → Output must trigger E0420"
        );

        let diag = &bag.diagnostics()[0];
        assert_eq!(diag.code, "E0420");
        assert!(
            diag.message.contains("control signal"),
            "E0420 message must mention 'control signal', got: '{}'",
            diag.message
        );
    }

    /// TYPE-01 + TYPE-02 happy path: Multiply → Output does NOT trigger E0420.
    ///
    /// multiply(input, lfo) → output: Multiply node output is Audio (primary signal
    /// path is Audio). This pattern is the correct way to use a control signal.
    ///
    /// RED phase: fails because validate_signal_types() does not exist.
    #[test]
    fn test_multiply_to_output_no_e0420() {
        let mut dag: StableDiGraph<SfgNode, EdgeKind> = StableDiGraph::new();

        // Input → Multiply → Output (lfo is a second predecessor of Multiply)
        let input_idx = dag.add_node(SfgNode::Input {
            span: SimpleSpan::from(0..5),
        });
        let mul_idx = dag.add_node(SfgNode::Multiply {
            modulator_param: None,
            span: SimpleSpan::from(6..20),
        });
        let output_idx = dag.add_node(SfgNode::Output {
            span: SimpleSpan::from(24..30),
        });

        dag.add_edge(input_idx, mul_idx, EdgeKind::Signal);
        dag.add_edge(mul_idx, output_idx, EdgeKind::Signal);

        let graph = make_graph(dag, output_idx);

        let mut bag = graph_validate(&graph);
        validate_signal_types(&graph, &mut bag);

        assert!(
            !bag.has_errors(),
            "Multiply → Output must NOT trigger E0420 (Multiply output is Audio), \
             got errors: {:?}",
            bag.diagnostics()
        );
    }

    /// Audio chain: Input → Filter → Output produces no signal type errors.
    ///
    /// Standard audio processing chain — no control signals involved.
    ///
    /// RED phase: fails because validate_signal_types() does not exist.
    #[test]
    fn test_audio_chain_no_e0420() {
        use crate::node::{FilterNode, FilterMode};

        let mut dag: StableDiGraph<SfgNode, EdgeKind> = StableDiGraph::new();

        let input_idx = dag.add_node(SfgNode::Input {
            span: SimpleSpan::from(0..5),
        });
        let filter_idx = dag.add_node(SfgNode::Filter(FilterNode {
            mode: FilterMode::Lp,
            freq_param: "cutoff".to_string(),
            q_param: None,
            q_literal: Some(0.7),
            span: SimpleSpan::from(9..35),
        }));
        let output_idx = dag.add_node(SfgNode::Output {
            span: SimpleSpan::from(39..45),
        });

        dag.add_edge(input_idx, filter_idx, EdgeKind::Signal);
        dag.add_edge(filter_idx, output_idx, EdgeKind::Signal);

        let graph = make_graph(dag, output_idx);

        let mut bag = graph_validate(&graph);
        validate_signal_types(&graph, &mut bag);

        assert!(
            !bag.has_errors(),
            "Standard audio chain (Input → Filter → Output) must produce no E0420, \
             got errors: {:?}",
            bag.diagnostics()
        );
    }

    // ── TDD Tests for validate_feedback_loops() — ROUTE-06 (E0321) ──────────
    //
    // These tests verify that:
    //   1. A feedback cycle WITH a Delay node passes validation (no E0321)
    //   2. A feedback cycle WITHOUT a Delay node produces E0321
    //   3. graph_validate() does NOT emit E0500 for feedback-edge-only cycles
    //
    // Test graphs are constructed by hand (pub(crate) dag access) to create
    // feedback back-edges using EdgeKind::Feedback.

    /// Build an SfgGraph representing a feedback loop with a Delay in the cycle:
    ///
    ///   Input → Delay → Feedback (back-edge from Delay)
    ///
    /// DAG structure:
    ///   input_idx --(Signal)--> delay_idx --(Signal)--> output_idx
    ///                                    \--(Feedback)--> fb_idx --(Signal)--> delay_idx
    ///
    /// The feedback cycle is: fb_idx → delay_idx → (Feedback back) → fb_idx
    /// Since the cycle path goes through Delay, this should pass validate_feedback_loops().
    fn make_feedback_with_delay_graph() -> SfgGraph {
        use crate::node::{DelayNode, FeedbackNode};

        let mut dag: StableDiGraph<SfgNode, EdgeKind> = StableDiGraph::new();

        let input_idx = dag.add_node(SfgNode::Input {
            span: SimpleSpan::from(0..5),
        });
        let delay_idx = dag.add_node(SfgNode::Delay(DelayNode {
            time_param: "delay_time".to_string(),
            feedback_param: "feedback_amount".to_string(),
            span: SimpleSpan::from(9..30),
        }));
        let fb_idx = dag.add_node(SfgNode::Feedback(FeedbackNode {
            source_binding: "delayed".to_string(),
            span: SimpleSpan::from(35..55),
        }));
        let output_idx = dag.add_node(SfgNode::Output {
            span: SimpleSpan::from(59..65),
        });

        // Signal flow: Input → Delay → Output
        dag.add_edge(input_idx, delay_idx, EdgeKind::Signal);
        dag.add_edge(delay_idx, output_idx, EdgeKind::Signal);
        // Feedback signal: Feedback → Delay (signal edge, fb_idx is a DAG source for signal)
        dag.add_edge(fb_idx, delay_idx, EdgeKind::Signal);
        // Feedback back-edge: Delay → Feedback (excluded from toposort)
        dag.add_edge(delay_idx, fb_idx, EdgeKind::Feedback);

        let gain_node = GainNode {
            param_name: "gain".to_string(),
            source_line: 1,
        };
        SfgGraph {
            plugin_name: "TestFeedbackDelay".to_string(),
            source_file: "test.sqns".to_string(),
            gain_node,
            param_decls: vec![],
            latency: None,
            dag,
            gain_idx: input_idx,
            output_idx,
        }
    }

    /// Build an SfgGraph representing a feedback loop WITHOUT a Delay:
    ///
    ///   Input → Gain → Feedback (back-edge from Gain)
    ///
    /// The feedback cycle has no Delay node — this is an algebraic loop (E0321).
    fn make_feedback_without_delay_graph() -> SfgGraph {
        use crate::node::FeedbackNode;

        let mut dag: StableDiGraph<SfgNode, EdgeKind> = StableDiGraph::new();

        let input_idx = dag.add_node(SfgNode::Input {
            span: SimpleSpan::from(0..5),
        });
        let gain_idx = dag.add_node(SfgNode::Gain(GainNode {
            param_name: "gain".to_string(),
            source_line: 1,
        }));
        let fb_idx = dag.add_node(SfgNode::Feedback(FeedbackNode {
            source_binding: "gain_out".to_string(),
            span: SimpleSpan::from(10..30),
        }));
        let output_idx = dag.add_node(SfgNode::Output {
            span: SimpleSpan::from(35..41),
        });

        // Signal flow: Input → Gain → Output
        dag.add_edge(input_idx, gain_idx, EdgeKind::Signal);
        dag.add_edge(gain_idx, output_idx, EdgeKind::Signal);
        // Feedback signal: Feedback → Gain (fb_idx is a DAG source for signal)
        dag.add_edge(fb_idx, gain_idx, EdgeKind::Signal);
        // Feedback back-edge: Gain → Feedback (excluded from toposort)
        dag.add_edge(gain_idx, fb_idx, EdgeKind::Feedback);

        let gain_node = GainNode {
            param_name: "gain".to_string(),
            source_line: 1,
        };
        SfgGraph {
            plugin_name: "TestFeedbackNoDelay".to_string(),
            source_file: "test.sqns".to_string(),
            gain_node,
            param_decls: vec![],
            latency: None,
            dag,
            gain_idx,
            output_idx,
        }
    }

    /// ROUTE-06 happy path: feedback cycle with Delay passes validate_feedback_loops().
    ///
    /// A feedback cycle that includes a Delay node has the required 1-sample delay
    /// enforced by the Delay DSP primitive. No E0321 should be emitted.
    ///
    /// RED phase: fails because validate_feedback_loops() doesn't exist yet.
    #[test]
    fn test_feedback_with_delay_passes_validation() {
        let graph = make_feedback_with_delay_graph();
        let mut bag = DiagnosticBag::new();
        validate_feedback_loops(&graph, &mut bag);
        assert!(
            !bag.has_errors(),
            "Feedback cycle with Delay must pass validation (no E0321), \
             got errors: {:?}",
            bag.diagnostics()
        );
    }

    /// ROUTE-06: feedback cycle without Delay produces E0321 (algebraic loop).
    ///
    /// A feedback cycle with no Delay node is an algebraic loop — the current
    /// sample's output depends on the current sample's input, creating an
    /// undefined computation.
    ///
    /// RED phase: fails because validate_feedback_loops() doesn't exist yet.
    #[test]
    fn test_feedback_without_delay_emits_e0321() {
        let graph = make_feedback_without_delay_graph();
        let mut bag = DiagnosticBag::new();
        validate_feedback_loops(&graph, &mut bag);
        assert!(
            bag.has_errors(),
            "Feedback cycle without Delay must emit E0321 (algebraic loop), got no errors"
        );
        let diags = bag.diagnostics();
        let e0321_diags: Vec<_> = diags.iter().filter(|d| d.code == "E0321").collect();
        assert!(
            !e0321_diags.is_empty(),
            "Expected E0321 in bag, got codes: {:?}",
            diags.iter().map(|d| &d.code).collect::<Vec<_>>()
        );
        let diag = e0321_diags[0];
        assert!(
            diag.message.contains("algebraic loop"),
            "E0321 message must mention 'algebraic loop', got: '{}'",
            diag.message
        );
        assert!(
            diag.hint.contains("delay"),
            "E0321 hint must mention 'delay', got: '{}'",
            diag.hint
        );
    }

    /// ROUTE-05: graph_validate() does NOT emit E0500 for a feedback-edge-only cycle.
    ///
    /// A cycle composed entirely of Feedback edges is a valid feedback path.
    /// graph_validate() must accept it without producing E0500.
    ///
    /// RED phase: should already pass after Task 1 (EdgeFiltered in graph_validate),
    /// but we add this test as an explicit contract assertion.
    #[test]
    fn test_graph_validate_allows_feedback_cycle() {
        let graph = make_feedback_with_delay_graph();
        let bag = graph_validate(&graph);
        assert!(
            !bag.has_errors(),
            "graph_validate() must NOT emit E0500 for feedback-edge-only cycles \
             (ROUTE-05 valid feedback path). Got errors: {:?}",
            bag.diagnostics()
        );
    }
}
