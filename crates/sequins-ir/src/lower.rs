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
// Phase 4 extensions:
//   - If process block present: walks ProcessBlock statements to build DSP DAG
//     (Input, Filter, Delay, Oscillator, Envelope nodes + directed edges)
//   - If no process block: synthesizes the existing gain→output path (backward compat)
//   - Lowers ParamDecl to IrParamDecl with derived display names
//   - param_decls stored in SfgGraph for codegen access
//
// The lower() signature is unchanged from Phase 2:
//   pub fn lower(&TypedAst, &str) -> SfgGraph
//
// sequins-codegen continues to call lower() via sequins-ir::lower without
// modification — the public API contract is stable.

use std::collections::HashMap;

use chumsky::span::SimpleSpan;
use petgraph::graph::NodeIndex;
use petgraph::stable_graph::StableDiGraph;
use sequins_parser::{
    ChainExpr, DspNode, FilterMode as AstFilterMode, ParamDecl, ProcessStatement,
    Waveform as AstWaveform,
};
use sequins_types::TypedAst;

use crate::graph::{EdgeKind, SfgGraph};
use crate::node::{
    AllpassNode, DelayNode, EnvFollowerNode, EnvelopeNode, FeedbackNode, FilterMode, FilterNode,
    GainNode, IrParamDecl, LfoNode, NoiseNode, NoiseType, OscillatorNode, SfgNode, Waveform,
    WaveshaperNode,
};

/// Lower a type-checked AST into a petgraph-backed SFG.
///
/// Handles two cases:
///
/// 1. **No process block** (backward compat): Produces the same gain→output SfgGraph
///    as Phase 3. The `param_decls` will be empty (the implicit gain param is
///    hardcoded in codegen).
///
/// 2. **With process block**: Walks the ProcessBlock's statements to build the DAG.
///    For each ChainExpr, creates nodes and directed edges between them.
///    ParamDecl items are lowered to IrParamDecl and stored in param_decls.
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

    // Lower parameter declarations to IR form.
    // Empty for plugins without a params block (backward compat).
    let param_decls: Vec<IrParamDecl> = typed
        .params
        .iter()
        .map(lower_param_decl)
        .collect();

    // Extract static latency declaration from plugin body (TOOL-07).
    // First PluginBody::Latency(n) wins — multiple declarations are unusual but harmless.
    let latency: Option<u32> = typed.plugin.body.iter().find_map(|b| {
        if let sequins_parser::PluginBody::Latency(n) = b {
            Some(*n)
        } else {
            None
        }
    });

    if let Some(process_block) = &typed.process {
        // Phase 4 path: build DAG from process block statements
        lower_with_process(plugin_name, source_file, param_decls, process_block, latency)
    } else {
        // Backward compat: synthesize the implicit gain→output path
        lower_gain_only(plugin_name, source_file, param_decls, latency)
    }
}

/// Backward-compat lowering: synthesize the gain→output path.
///
/// Produces the same SfgGraph as Phase 3 for plugins without a process block.
/// This preserves existing .sqns files (no params/process blocks) working exactly
/// as before Phase 4.
fn lower_gain_only(
    plugin_name: String,
    source_file: &str,
    param_decls: Vec<IrParamDecl>,
    latency: Option<u32>,
) -> SfgGraph {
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
    let mut dag: StableDiGraph<SfgNode, EdgeKind> = StableDiGraph::new();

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
    dag.add_edge(gain_idx, output_idx, EdgeKind::Signal);

    SfgGraph {
        plugin_name,
        source_file: source_file.to_string(),
        gain_node,
        param_decls,
        latency,
        dag,
        gain_idx,
        output_idx,
    }
}

/// Phase 4 lowering: build DAG from a process block.
///
/// Walks the process block's statements:
///   - ChainExpr: creates nodes for each DspNode, adds directed edges for `->` connections
///   - LetBinding: stores name → NodeIndex in a binding map for reuse
///
/// Returns an SfgGraph with all nodes and edges from the process block.
/// The gain_node and gain_idx fields are synthesized placeholders (GainPlugin compat).
fn lower_with_process(
    plugin_name: String,
    source_file: &str,
    param_decls: Vec<IrParamDecl>,
    process_block: &sequins_parser::ProcessBlock,
    latency: Option<u32>,
) -> SfgGraph {
    let mut dag: StableDiGraph<SfgNode, EdgeKind> = StableDiGraph::new();

    // let binding map: signal bus name → NodeIndex in DAG
    let mut bindings: HashMap<String, NodeIndex> = HashMap::new();

    // Track the last output_idx for backward compat fields
    let mut output_idx_opt: Option<NodeIndex> = None;
    let mut gain_idx_opt: Option<NodeIndex> = None;

    for stmt in &process_block.statements {
        match stmt {
            ProcessStatement::Chain(chain) => {
                let indices = lower_chain_expr(chain, &mut dag, &bindings);
                if let Some(&last_idx) = indices.last() {
                    // Track the output node for SfgGraph.output_idx
                    if let Some(SfgNode::Output { .. }) = dag.node_weight(last_idx) {
                        output_idx_opt = Some(last_idx);
                    }
                }
                // Track gain node for backward compat
                for &idx in &indices {
                    if let Some(SfgNode::Gain(_)) = dag.node_weight(idx) {
                        gain_idx_opt = Some(idx);
                    }
                }
            }
            ProcessStatement::Let(binding) => {
                // Evaluate the chain expression to get node indices
                let indices = lower_chain_expr(&binding.expr, &mut dag, &bindings);
                // Store the last node as the binding target
                // The let binding points to the output end of the chain
                if let Some(&last_idx) = indices.last() {
                    bindings.insert(binding.name.clone(), last_idx);
                }
            }
        }
    }

    // Synthesize placeholder gain node for backward-compat fields
    let gain_node = GainNode {
        param_name: "gain".to_string(),
        source_line: 1,
    };

    // If no gain node was found in the process block, add a placeholder
    // (needed for SfgGraph.gain_idx field — codegen uses it)
    let gain_idx = match gain_idx_opt {
        Some(idx) => idx,
        None => {
            // Add a synthetic placeholder gain node if process block has no gain
            // This satisfies the gain_idx field requirement for the existing codegen
            // (which accesses graph.gain_node for the implicit gain path)
            dag.add_node(SfgNode::Gain(gain_node.clone()))
        }
    };

    // If no output node was created, add one (should always be present in valid process blocks)
    let output_idx = match output_idx_opt {
        Some(idx) => idx,
        None => {
            dag.add_node(SfgNode::Output {
                span: SimpleSpan::from(0..0),
            })
        }
    };

    SfgGraph {
        plugin_name,
        source_file: source_file.to_string(),
        gain_node,
        param_decls,
        latency,
        dag,
        gain_idx,
        output_idx,
    }
}

/// Lower a chain expression into DAG nodes and edges.
///
/// For each DspNode in the chain:
///   - Creates the corresponding SfgNode in the DAG
///   - Adds a directed edge from the previous node to this node
///
/// Returns the Vec of NodeIndex values in chain order (first to last).
/// This allows callers to connect the chain to upstream/downstream nodes.
fn lower_chain_expr(
    chain: &ChainExpr,
    dag: &mut StableDiGraph<SfgNode, EdgeKind>,
    bindings: &HashMap<String, NodeIndex>,
) -> Vec<NodeIndex> {
    let mut indices: Vec<NodeIndex> = Vec::new();

    for dsp_node in &chain.nodes {
        let sfg_node = match dsp_node {
            DspNode::InputRef { span, .. } => SfgNode::Input { span: *span },
            DspNode::OutputRef { span } => SfgNode::Output { span: *span },
            DspNode::Gain { value, span: _span } => SfgNode::Gain(GainNode {
                param_name: format!("{}", value), // literal gain value as "param name"
                source_line: 1,
                // Note: GainNode does not carry a span (Phase 2 API). Phase 4 TODO.
            }),
            DspNode::GainParam { name, .. } => SfgNode::Gain(GainNode {
                param_name: name.clone(), // parameter-driven gain: uses declared param
                source_line: 1,
            }),
            DspNode::FilterCall { mode, args, span } => {
                let ir_mode = match mode {
                    AstFilterMode::Lp => FilterMode::Lp,
                    AstFilterMode::Hp => FilterMode::Hp,
                    AstFilterMode::Bp => FilterMode::Bp,
                    AstFilterMode::Notch => FilterMode::Notch,
                };

                // Extract freq and q arguments
                let freq_param = extract_param_name(args, "freq")
                    .unwrap_or_else(|| "freq".to_string());
                let (q_param, q_literal) = extract_q_arg(args);

                SfgNode::Filter(FilterNode {
                    mode: ir_mode,
                    freq_param,
                    q_param,
                    q_literal,
                    span: *span,
                })
            }
            DspNode::DelayCall { args, span } => {
                let time_param = extract_param_name(args, "time")
                    .unwrap_or_else(|| "time".to_string());
                let feedback_param = extract_param_name(args, "feedback")
                    .unwrap_or_else(|| "feedback".to_string());

                SfgNode::Delay(DelayNode {
                    time_param,
                    feedback_param,
                    span: *span,
                })
            }
            DspNode::OscCall { waveform, args, span } => {
                let ir_waveform = match waveform {
                    AstWaveform::Sine => Waveform::Sine,
                    AstWaveform::Saw => Waveform::Saw,
                    AstWaveform::Square => Waveform::Square,
                    AstWaveform::Triangle => Waveform::Triangle,
                };

                let freq_param = extract_param_name(args, "freq")
                    .unwrap_or_else(|| "freq".to_string());

                SfgNode::Oscillator(OscillatorNode {
                    waveform: ir_waveform,
                    freq_param,
                    span: *span,
                })
            }
            DspNode::AdsrCall { args, span } => {
                let attack_param = extract_param_name(args, "attack")
                    .unwrap_or_else(|| "attack".to_string());
                let decay_param = extract_param_name(args, "decay")
                    .unwrap_or_else(|| "decay".to_string());
                let sustain_param = extract_param_name(args, "sustain")
                    .unwrap_or_else(|| "sustain".to_string());
                let release_param = extract_param_name(args, "release")
                    .unwrap_or_else(|| "release".to_string());

                SfgNode::Envelope(EnvelopeNode {
                    attack_param,
                    decay_param,
                    sustain_param,
                    release_param,
                    span: *span,
                })
            }
            // ── Phase 9: LFO lowering ─────────────────────────────────────────
            DspNode::LfoCall { waveform, args, span } => {
                let ir_waveform = match waveform {
                    AstWaveform::Sine => Waveform::Sine,
                    AstWaveform::Saw => Waveform::Saw,
                    AstWaveform::Square => Waveform::Square,
                    AstWaveform::Triangle => Waveform::Triangle,
                };

                let rate_param = extract_param_name(args, "rate")
                    .unwrap_or_else(|| "rate".to_string());
                let depth_param = extract_param_name(args, "depth")
                    .unwrap_or_else(|| "depth".to_string());

                SfgNode::Lfo(LfoNode {
                    waveform: ir_waveform,
                    rate_param,
                    depth_param,
                    span: *span,
                })
            }
            // ── Phase 9: Envelope follower, Allpass, Waveshaper ────────────
            DspNode::EnvFollowerCall { args, span } => {
                let attack_param = extract_param_name(args, "attack")
                    .unwrap_or_else(|| "attack".to_string());
                let release_param = extract_param_name(args, "release")
                    .unwrap_or_else(|| "release".to_string());
                SfgNode::EnvFollower(EnvFollowerNode {
                    attack_param,
                    release_param,
                    span: *span,
                })
            }
            DspNode::AllpassCall { args, span } => {
                let coeff_param = extract_param_name(args, "coeff")
                    .unwrap_or_else(|| "coeff".to_string());
                SfgNode::Allpass(AllpassNode {
                    coeff_param,
                    span: *span,
                })
            }
            DspNode::WaveshaperCall { args, span } => {
                let drive_param = extract_param_name(args, "drive")
                    .unwrap_or_else(|| "drive".to_string());
                SfgNode::Waveshaper(WaveshaperNode {
                    drive_param,
                    span: *span,
                })
            }
            // ── Phase 9: raw_dsp escape hatch ─────────────────────────────────
            DspNode::RawDspBlock { code, span } => {
                SfgNode::RawDsp {
                    code: code.clone(),
                    span: *span,
                }
            }
            // ── Phase 9: Noise generator ─────────────────────────────────────
            DspNode::NoiseCall { noise_type, span } => {
                let ir_noise_type = match noise_type {
                    sequins_parser::NoiseType::White => NoiseType::White,
                    sequins_parser::NoiseType::Pink => NoiseType::Pink,
                };
                SfgNode::Noise(NoiseNode {
                    noise_type: ir_noise_type,
                    span: *span,
                })
            }
            DspNode::ParamRef { name, .. } => {
                // ParamRef in chain position: look up binding or skip
                // (param refs connect to the node that produces this signal)
                if let Some(&bound_idx) = bindings.get(name.as_str()) {
                    // This is a reference to a named binding — use its index
                    // Skip adding a new node; just include the bound index
                    indices.push(bound_idx);
                    // Connect previous node to the bound node
                    if indices.len() >= 2 {
                        let prev_idx = indices[indices.len() - 2];
                        dag.add_edge(prev_idx, bound_idx, EdgeKind::Signal);
                    }
                    continue;
                }
                // Bare param reference as a chain start — treat as a source node
                // This is unusual but valid syntax (e.g., chain starting with a param name)
                // For now, skip it in the chain (it's resolved during sim/codegen)
                continue;
            }
            DspNode::LiteralFloat { .. } => {
                // Literal float in chain position — not a graph node, skip
                continue;
            }
            // ── Phase 7: Signal math nodes — multi-predecessor DAG edges ────

            DspNode::MixCall { a, b, amount, span } => {
                // Create a Mix node. Connect both a and b as predecessors from named bindings.
                // The Mix node does NOT inherit a chain predecessor edge — it reads from
                // named bindings directly (use `continue` to skip automatic prev→this edge).
                let mix_idx = dag.add_node(SfgNode::Mix {
                    amount_param: amount.clone(),
                    span: *span,
                });

                if let Some(&a_idx) = bindings.get(a.as_str()) {
                    dag.add_edge(a_idx, mix_idx, EdgeKind::Signal);
                }
                if let Some(&b_idx) = bindings.get(b.as_str()) {
                    dag.add_edge(b_idx, mix_idx, EdgeKind::Signal);
                }

                indices.push(mix_idx);
                continue;
            }

            DspNode::AddCall { a, b, span } => {
                // Create an Add node. Connect both a and b as predecessors.
                let add_idx = dag.add_node(SfgNode::Add { span: *span });

                if let Some(&a_idx) = bindings.get(a.as_str()) {
                    dag.add_edge(a_idx, add_idx, EdgeKind::Signal);
                }
                if let Some(&b_idx) = bindings.get(b.as_str()) {
                    dag.add_edge(b_idx, add_idx, EdgeKind::Signal);
                }

                indices.push(add_idx);
                continue;
            }

            DspNode::MultiplyCall { signal, modulator, span } => {
                // Determine if modulator is a signal bus (binding) or a parameter name.
                // Check BEFORE creating the node to avoid borrow-after-move on `modulator`.
                let modulator_is_binding = bindings.contains_key(modulator.as_str());
                let modulator_param = if modulator_is_binding {
                    None // modulator is a signal bus — two predecessor edges
                } else {
                    Some(modulator.clone()) // modulator is a declared param name
                };

                let mul_idx = dag.add_node(SfgNode::Multiply {
                    modulator_param,
                    span: *span,
                });

                // Always connect signal source
                if let Some(&sig_idx) = bindings.get(signal.as_str()) {
                    dag.add_edge(sig_idx, mul_idx, EdgeKind::Signal);
                }

                // If modulator is a signal bus, connect it too
                if modulator_is_binding {
                    if let Some(&mod_idx) = bindings.get(modulator.as_str()) {
                        dag.add_edge(mod_idx, mul_idx, EdgeKind::Signal);
                    }
                }

                indices.push(mul_idx);
                continue;
            }

            DspNode::SplitBlock { .. } => {
                // SplitBlock is desugared at the parser/AST level — it should never
                // reach the IR lowering step. The parser's convert_raw_process_block()
                // hoists split block bindings into the enclosing process block.
                continue;
            }

            // ── Phase 8: Feedback and DcBlocker ─────────────────────────────

            DspNode::FeedbackRef { source, span } => {
                // Create a Feedback node — a DAG source with zero Signal-edge predecessors
                // from the chain's perspective (it reads prev-cycle state, not upstream signal).
                // The back-edge from the feedback source uses EdgeKind::Feedback (excluded
                // from toposort), allowing the graph to remain acyclic for scheduling.
                let feedback_idx = dag.add_node(SfgNode::Feedback(FeedbackNode {
                    source_binding: source.clone(),
                    span: *span,
                }));

                // Connect previous chain node (if any) to Feedback via Signal edge.
                // This is needed for signal flow scheduling — the Feedback node appears
                // in the chain after some preceding node.
                if let Some(&prev_idx) = indices.last() {
                    dag.add_edge(prev_idx, feedback_idx, EdgeKind::Signal);
                }

                // Look up the source binding in the let_bindings map.
                // If found, add a Feedback back-edge: source_node → feedback_node.
                // If not found, lowering still succeeds (validate_feedback_loops()
                // emits E0322 for missing bindings via a separate validation pass).
                if let Some(&source_node_idx) = bindings.get(source.as_str()) {
                    dag.add_edge(source_node_idx, feedback_idx, EdgeKind::Feedback);
                }

                indices.push(feedback_idx);
                continue;
            }

            DspNode::DcBlockerCall { span } => {
                // Create a DcBlocker node. Signal edge from previous chain node is
                // added by the standard logic below (fall through to idx/indices.push).
                SfgNode::DcBlocker { span: *span, auto_inserted: false }
            }
        };

        let idx = dag.add_node(sfg_node);

        // Connect previous node to this one (directed signal flow edge)
        if let Some(&prev_idx) = indices.last() {
            dag.add_edge(prev_idx, idx, EdgeKind::Signal);
        }

        indices.push(idx);
    }

    indices
}

/// Extract a param name from named args list.
///
/// Named args are `(key, ChainExpr)` pairs. For a ChainExpr with a single
/// ParamRef node, the param name is the identifier. Returns None if not found
/// or if the arg value isn't a simple ParamRef.
fn extract_param_name(
    args: &[(String, ChainExpr)],
    key: &str,
) -> Option<String> {
    args.iter()
        .find(|(k, _)| k == key)
        .and_then(|(_, expr)| {
            if expr.nodes.len() == 1 {
                if let DspNode::ParamRef { name, .. } = &expr.nodes[0] {
                    return Some(name.clone());
                }
            }
            None
        })
}

/// Extract Q argument: returns (q_param, q_literal).
///
/// Q can be either a param reference (`q: some_param`) or a literal float (`q: 0.7`).
/// Returns (Some(name), None) for param ref or (None, Some(value)) for literal.
fn extract_q_arg(args: &[(String, ChainExpr)]) -> (Option<String>, Option<f32>) {
    args.iter()
        .find(|(k, _)| k == "q")
        .map(|(_, expr)| {
            if expr.nodes.len() == 1 {
                match &expr.nodes[0] {
                    DspNode::ParamRef { name, .. } => (Some(name.clone()), None),
                    DspNode::LiteralFloat { value, .. } => (None, Some(*value)),
                    _ => (None, None),
                }
            } else {
                (None, None)
            }
        })
        .unwrap_or((None, Some(0.7))) // default Q = 0.7 if not specified
}

/// Lower a parser ParamDecl to an IR IrParamDecl.
///
/// Derives the display name from the snake_case identifier unless a display_override
/// is provided in the .sqns source.
fn lower_param_decl(param: &ParamDecl) -> IrParamDecl {
    let display_name: String = match &param.display_override {
        Some(override_name) => override_name.clone(),
        None => derive_display_name(&param.name),
    };

    IrParamDecl {
        name: param.name.clone(),
        display_name,
        unit: param.unit.clone(),
        default: param.default,
        range_min: param.range_min,
        range_max: param.range_max,
    }
}

/// Derive a DAW display name from a snake_case identifier.
///
/// Splits on '_', capitalizes each word, joins with space.
/// Examples:
///   "freq"       → "Freq"
///   "cutoff_freq" → "Cutoff Freq"
///   "attack"     → "Attack"
pub fn derive_display_name(ident: &str) -> String {
    ident
        .split('_')
        .filter(|s| !s.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

// ParamUnit must implement Clone for lower_param_decl to work
// It is already Clone in sequins-parser/src/ast.rs

#[cfg(test)]
mod tests {
    use super::*;
    use sequins_parser::ParamUnit;

    /// Helper: lower source with no process block (backward compat path)
    fn lower_source(src: &str) -> SfgGraph {
        let (typed_opt, bag) = sequins_types::check(src, "test.sqns");
        assert!(!bag.has_errors(), "test setup errors: {:?}", bag.diagnostics());
        let typed = typed_opt.expect("test setup: no TypedAst");
        lower(&typed, "test.sqns")
    }

    // ── TDD Test 1: Existing gain plugin (no process) → same 2-node DAG ─────

    /// Backward compat: a plugin with no process block produces the same
    /// gain→output SfgGraph as Phase 3.
    ///
    /// Asserts:
    ///   - 2 nodes (Gain, Output)
    ///   - 1 edge (gain → output)
    ///   - param_decls is empty
    #[test]
    fn test_no_process_block_gain_compat() {
        let graph = lower_source(r#"plugin GainPlugin {
    input stereo
    output stereo
}"#);

        assert_eq!(graph.dag.node_count(), 2, "no-process: must have exactly 2 nodes");
        assert_eq!(graph.dag.edge_count(), 1, "no-process: must have exactly 1 edge");
        assert_eq!(graph.param_decls.len(), 0, "no-process: param_decls must be empty");

        assert!(
            matches!(graph.dag.node_weight(graph.gain_idx), Some(SfgNode::Gain(_))),
            "gain_idx must point to SfgNode::Gain"
        );
        assert!(
            matches!(graph.dag.node_weight(graph.output_idx), Some(SfgNode::Output { .. })),
            "output_idx must point to SfgNode::Output"
        );
    }

    // ── TDD Test 2: process { input -> gain(0.5) -> output } → 3 nodes + 2 edges ──

    /// A process block with `input -> gain(0.5) -> output` produces:
    ///   - 3 nodes: Input, Gain, Output
    ///   - 2 edges: Input→Gain, Gain→Output
    #[test]
    fn test_process_input_gain_output() {
        let graph = lower_source(r#"plugin GainPlugin {
    input stereo
    output stereo
}

process {
    input -> gain(0.5) -> output
}"#);

        // Count the real chain nodes (not the synthetic placeholder)
        let schedule = graph.schedule();
        // schedule includes all nodes in DAG; filter to chain-only nodes
        let chain_nodes: Vec<_> = schedule.iter()
            .filter_map(|&idx| graph.dag.node_weight(idx))
            .filter(|n| matches!(n, SfgNode::Input { .. } | SfgNode::Gain(_) | SfgNode::Output { .. }))
            .collect();

        assert_eq!(
            chain_nodes.len(),
            3,
            "process block must produce 3 chain nodes (Input, Gain, Output), got: {:?}",
            chain_nodes.iter().map(|n| n.label()).collect::<Vec<_>>()
        );

        // Check edge count between chain nodes (Input, Gain, Output in order)
        // The process block chain: input → gain → output = 2 edges
        let chain_indices: Vec<_> = schedule.iter()
            .copied()
            .filter(|&idx| matches!(graph.dag.node_weight(idx),
                Some(SfgNode::Input { .. }) | Some(SfgNode::Gain(_)) | Some(SfgNode::Output { .. })))
            .collect();

        // Count edges between chain nodes by checking each pair
        let mut edge_count = 0;
        for &a in &chain_indices {
            for &b in &chain_indices {
                if graph.dag.contains_edge(a, b) {
                    edge_count += 1;
                }
            }
        }

        assert_eq!(edge_count, 2, "input→gain→output chain must have 2 edges");
    }

    // ── TDD Test 3: process { input -> filter lp(...) -> output } ───────────

    /// A process block with `input -> filter lp(freq: cutoff, q: 0.7) -> output` produces:
    ///   - 3 nodes: Input, Filter(Lp), Output
    ///   - 2 edges: Input→Filter, Filter→Output
    ///   - FilterNode has mode=Lp and q_literal=Some(0.7)
    #[test]
    fn test_process_filter_lp() {
        let graph = lower_source(r#"plugin Filter {
    input stereo
    output stereo
}

params {
    param cutoff: Hz = 1000 [20..20000]
}

process {
    input -> filter lp(freq: cutoff, q: 0.7) -> output
}"#);

        // Find the Filter node in the DAG
        let filter_node = graph.dag.node_weights()
            .find_map(|n| if let SfgNode::Filter(f) = n { Some(f) } else { None });

        assert!(filter_node.is_some(), "process block must contain a Filter node");

        let filter = filter_node.unwrap();
        assert_eq!(filter.mode, FilterMode::Lp, "filter mode must be Lp");
        assert_eq!(filter.freq_param, "cutoff", "freq_param must be 'cutoff'");
        assert_eq!(filter.q_param, None, "q must be a literal, not a param ref");
        assert!(
            filter.q_literal.is_some(),
            "q_literal must be Some(0.7) for literal q"
        );
        assert!(
            (filter.q_literal.unwrap() - 0.7).abs() < 1e-6,
            "q_literal must be 0.7, got {:?}",
            filter.q_literal
        );
    }

    // ── TDD Test 4: params block → correct IrParamDecl ───────────────────────

    /// Params block with two params lowers to correct IrParamDecl entries.
    ///
    /// Asserts:
    ///   - param_decls has 2 entries
    ///   - display names correctly derived
    ///   - unit, default, range preserved
    #[test]
    fn test_params_lowered_to_ir_param_decls() {
        let graph = lower_source(r#"plugin Filter {
    input stereo
    output stereo
}

params {
    param cutoff_freq: Hz = 1000 [20..20000]
    param q_factor: Linear = 0.7 [0.1..10.0]
}"#);

        assert_eq!(graph.param_decls.len(), 2, "must have 2 param_decls");

        let cutoff = &graph.param_decls[0];
        assert_eq!(cutoff.name, "cutoff_freq");
        assert_eq!(cutoff.display_name, "Cutoff Freq");
        assert_eq!(cutoff.unit, ParamUnit::Hz);
        assert!((cutoff.default - 1000.0).abs() < 1e-6);
        assert!((cutoff.range_min - 20.0).abs() < 1e-6);
        assert!((cutoff.range_max - 20000.0).abs() < 1e-6);

        let q = &graph.param_decls[1];
        assert_eq!(q.name, "q_factor");
        assert_eq!(q.display_name, "Q Factor");
        assert_eq!(q.unit, ParamUnit::Linear);
    }

    // ── TDD Test 5: derive_display_name ──────────────────────────────────────

    /// derive_display_name correctly converts snake_case to Title Case words.
    #[test]
    fn test_derive_display_name() {
        assert_eq!(derive_display_name("cutoff_freq"), "Cutoff Freq");
        assert_eq!(derive_display_name("attack"), "Attack");
        assert_eq!(derive_display_name("decay_time"), "Decay Time");
        assert_eq!(derive_display_name("freq"), "Freq");
        assert_eq!(derive_display_name("q"), "Q");
        assert_eq!(derive_display_name("feedback"), "Feedback");
    }

    // ── Phase 7 TDD Tests ─────────────────────────────────────────────────────

    /// Helper: lower source with process block
    fn lower_process_source(src: &str) -> SfgGraph {
        let (typed_opt, bag) = sequins_types::check(src, "test.sqns");
        assert!(!bag.has_errors(), "test setup errors: {:?}", bag.diagnostics());
        let typed = typed_opt.expect("test setup: no TypedAst");
        lower(&typed, "test.sqns")
    }

    // ── TDD Test 6: mix(dry, wet, mix_amount) lowers to SfgNode::Mix with 2 predecessors ──

    /// A process block with let bindings + mix() lowers to a DAG with:
    ///   - Input, Filter, Mix, Output nodes
    ///   - Input→Mix edge, Filter→Mix edge (both dry and wet are predecessors)
    ///   - Mix node has amount_param = "mix_amount"
    #[test]
    fn test_mix_call_lowers_to_mix_node_with_predecessors() {
        let graph = lower_process_source(r#"plugin DryWet {
    input stereo
    output stereo
}

params {
    param mix_amount: = 0.5 [0..1]
}

process {
    let dry = input
    let wet = input -> filter lp(freq: mix_amount, q: 0.7)
    mix(dry, wet, mix_amount) -> output
}"#);

        // Find the Mix node
        let mix_node = graph.dag.node_weights()
            .find_map(|n| if let SfgNode::Mix { .. } = n { Some(n) } else { None });

        assert!(mix_node.is_some(), "DAG must contain an SfgNode::Mix node");

        if let Some(SfgNode::Mix { amount_param, .. }) = mix_node {
            assert_eq!(amount_param, "mix_amount", "Mix node must have amount_param = 'mix_amount'");
        }

        // Find the Mix node index and check it has 2 incoming edges
        let mix_idx = graph.dag.node_indices()
            .find(|&idx| matches!(graph.dag.node_weight(idx), Some(SfgNode::Mix { .. })));
        assert!(mix_idx.is_some(), "Must find Mix node index");
        let mix_idx = mix_idx.unwrap();

        let predecessors = graph.predecessors(mix_idx);
        assert_eq!(
            predecessors.len(),
            2,
            "Mix node must have exactly 2 predecessor edges (dry and wet), got {}",
            predecessors.len()
        );

        // Mix should have an outgoing edge to Output
        let has_output_successor = graph.dag.neighbors(mix_idx)
            .any(|succ| matches!(graph.dag.node_weight(succ), Some(SfgNode::Output { .. })));
        assert!(has_output_successor, "Mix node must connect to Output node");
    }

    // ── TDD Test 7: add(a, b) lowers to SfgNode::Add with 2 predecessors ────

    /// A process block with parallel filter paths + add() lowers to:
    ///   - Input, Filter(Lp), Filter(Hp), Add, Output nodes
    ///   - Filter(Lp) and Filter(Hp) both as predecessors of Add
    #[test]
    fn test_add_call_lowers_to_add_node_with_predecessors() {
        let graph = lower_process_source(r#"plugin Parallel {
    input stereo
    output stereo
}

params {
    param cutoff: Hz = 1000 [20..20000]
}

process {
    let lp_path = input -> filter lp(freq: cutoff, q: 0.7)
    let hp_path = input -> filter hp(freq: cutoff, q: 0.7)
    add(lp_path, hp_path) -> output
}"#);

        // Find the Add node
        let add_idx = graph.dag.node_indices()
            .find(|&idx| matches!(graph.dag.node_weight(idx), Some(SfgNode::Add { .. })));
        assert!(add_idx.is_some(), "DAG must contain an SfgNode::Add node");
        let add_idx = add_idx.unwrap();

        let predecessors = graph.predecessors(add_idx);
        assert_eq!(
            predecessors.len(),
            2,
            "Add node must have exactly 2 predecessor edges (lp_path and hp_path), got {}",
            predecessors.len()
        );

        // Add should have an outgoing edge to Output
        let has_output_successor = graph.dag.neighbors(add_idx)
            .any(|succ| matches!(graph.dag.node_weight(succ), Some(SfgNode::Output { .. })));
        assert!(has_output_successor, "Add node must connect to Output node");
    }

    // ── TDD Test 8: node_to_position() returns correct schedule positions ────

    /// node_to_position() maps NodeIndex to 0-based schedule position.
    /// For a filter chain (Input→Filter→Output), positions must be 0, 1, 2.
    #[test]
    fn test_node_to_position_returns_correct_positions() {
        let graph = lower_process_source(r#"plugin FilterPlugin {
    input stereo
    output stereo
}

params {
    param freq: Hz = 1000 [20..20000]
}

process {
    input -> filter lp(freq: freq, q: 0.7) -> output
}"#);

        let pos_map = graph.node_to_position();

        // Connected nodes must have sequential positions
        let connected = graph.schedule_connected_nodes();
        assert_eq!(pos_map.len(), connected.len(), "node_to_position must cover all connected nodes");

        // All positions must be in 0..connected.len()
        for &pos in pos_map.values() {
            assert!(
                pos < connected.len(),
                "position {} must be in 0..{}", pos, connected.len()
            );
        }

        // Positions must be unique
        let mut positions: Vec<usize> = pos_map.values().copied().collect();
        positions.sort();
        let unique_check: Vec<_> = positions.windows(2).filter(|w| w[0] == w[1]).collect();
        assert!(unique_check.is_empty(), "node_to_position must return unique positions, duplicates: {:?}", unique_check);
    }

    // ── TDD Test 9: schedule_connected_with_idx() returns indexed schedule ───

    /// schedule_connected_with_idx() returns (pos, NodeIndex, &SfgNode) triples.
    /// For input → filter → output, positions must be 0, 1, 2 in order.
    #[test]
    fn test_schedule_connected_with_idx_returns_indexed_schedule() {
        let graph = lower_process_source(r#"plugin FilterPlugin {
    input stereo
    output stereo
}

params {
    param freq: Hz = 1000 [20..20000]
}

process {
    input -> filter lp(freq: freq, q: 0.7) -> output
}"#);

        let indexed = graph.schedule_connected_with_idx();

        assert!(indexed.len() >= 3, "Must have at least 3 connected nodes (Input, Filter, Output)");

        // Positions must be sequential 0, 1, 2, ...
        for (i, (pos, _idx, _node)) in indexed.iter().enumerate() {
            assert_eq!(*pos, i, "Position at slot {} must be {}, got {}", i, i, pos);
        }

        // First node must be Input, last must be Output
        assert!(
            matches!(indexed[0].2, SfgNode::Input { .. }),
            "First indexed node must be Input, got {:?}", indexed[0].2
        );
        assert!(
            matches!(indexed[indexed.len() - 1].2, SfgNode::Output { .. }),
            "Last indexed node must be Output, got {:?}", indexed[indexed.len() - 1].2
        );
    }
}
