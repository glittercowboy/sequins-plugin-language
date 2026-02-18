// sequins-ir: Signal Flow Graph (SFG) intermediate representation.
//
// Phase 3 — replaces the Phase 2 flat stub with a petgraph-backed DAG.
// Adds topological scheduling (schedule()), cycle detection (graph_validate()),
// and the SfgNode enum for representing graph vertices.
//
// Phase 4 — adds DSP primitive node types (Filter, Delay, Oscillator, Envelope, Input)
// and extends lower() to build DAGs from process blocks and param declarations.
//
// The public API surface remains stable for sequins-codegen:
//   lower(typed, source_file) → SfgGraph     — lowers TypedAst to petgraph DAG
//   graph_validate(graph) → DiagnosticBag    — validates DAG structure (cycle detection)
//   SfgGraph                                  — petgraph-backed SFG with stable public API
//   SfgGraph::schedule()                      — topological ordering for codegen + sim
//   GainNode                                  — gain primitive (stable API for codegen)
//   SfgNode                                   — enum of DAG vertex types
//   IrParamDecl                               — parameter metadata for codegen (Phase 4)

pub mod graph;
pub mod lower;
pub mod node;
pub mod validate;

// Re-export petgraph NodeIndex so external crates (sequins-sim) can use
// schedule() and predecessors() without a direct petgraph dependency.
pub use petgraph::graph::NodeIndex;

pub use graph::{EdgeKind, SfgGraph};
pub use lower::{derive_display_name, lower};
pub use node::{
    DelayNode, EnvelopeNode, FeedbackNode, FilterMode, FilterNode, GainNode, IrParamDecl,
    NoiseNode, NoiseType, OscillatorNode, SfgNode, Waveform,
};
pub use validate::{
    graph_validate, validate_dc_blocker, validate_feedback_loops, validate_raw_dsp_rt_safety,
    validate_raw_dsp_warning, validate_signal_types, SignalType,
};
