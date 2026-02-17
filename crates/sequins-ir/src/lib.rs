// sequins-ir: Signal Flow Graph (SFG) intermediate representation.
//
// Phase 3 — replaces the Phase 2 flat stub with a petgraph-backed DAG.
// Adds topological scheduling (schedule()), cycle detection (graph_validate()),
// and the SfgNode enum for representing graph vertices.
//
// The public API surface remains stable for sequins-codegen:
//   lower(typed, source_file) → SfgGraph     — lowers TypedAst to petgraph DAG
//   graph_validate(graph) → DiagnosticBag    — validates DAG structure (cycle detection)
//   SfgGraph                                  — petgraph-backed SFG with stable public API
//   SfgGraph::schedule()                      — topological ordering for codegen + sim
//   GainNode                                  — gain primitive (stable API for codegen)
//   SfgNode                                   — enum of DAG vertex types

pub mod graph;
pub mod lower;
pub mod node;
pub mod validate;

pub use graph::SfgGraph;
pub use lower::lower;
pub use node::{GainNode, SfgNode};
pub use validate::graph_validate;
