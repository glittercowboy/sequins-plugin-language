---
phase: 03-signal-flow-graph-dsp-simulation
verified: 2026-02-17T00:00:00Z
status: passed
score: 14/14 must-haves verified
gaps: []
human_verification:
  - test: "Run `sequins build tests/fixtures/gain.sqns` and verify the produced .vst3 still loads in Logic Pro"
    expected: "GainPlugin.vst3 loads without crash, processes audio, test blocks are silently ignored by codegen"
    why_human: "Logic Pro plugin loading requires a DAW session and audio processing — cannot verify programmatically"
---

# Phase 3: Signal Flow Graph + DSP Simulation Verification Report

**Phase Goal:** The SFG IR is complete and `sequins test` lets AI validate DSP math in milliseconds without a DAW or cargo build
**Verified:** 2026-02-17
**Status:** passed
**Re-verification:** No — initial verification

---

## Goal Achievement

### Observable Truths

| #  | Truth | Status | Evidence |
|----|-------|--------|----------|
| 1  | `sequins test gain.sqns` runs DSP simulation and reports pass/fail in under 2 seconds | VERIFIED | Binary output: `3/3 tests passed (0ms)` — exit 0; elapsed_ms=0 in JSON confirms sub-millisecond |
| 2  | SFG correctly schedules nodes via topological sort — cycles detected as compiler errors | VERIFIED | `graph.schedule()` calls `petgraph::algo::toposort`; `test_schedule_topological_order` passes; `test_cycle_detection` unit test confirms E0500 emitted with cycle path |
| 3  | Simulation backend (fundsp) validates gain primitive against known-correct reference output | VERIFIED | `gain_reference` test in gain.sqns asserts `output_matches_reference [1.0, 0.0, 0.0, 0.0] tolerance 1e-6` — passes in live run |
| 4  | SFG usable by both codegen backend and simulation backend — no duplication of graph traversal | VERIFIED | `schedule()` is single source for both; codegen uses it via `sequins-ir::lower`; sim uses `schedule_nodes()` — both call same petgraph toposort |
| 5  | SfgGraph uses StableDiGraph internally while keeping public API backward-compatible | VERIFIED | `pub(crate) dag: StableDiGraph<SfgNode, ()>` in graph.rs; public `plugin_name`, `crate_name()`, `source_file`, `gain_node` unchanged; `cargo test -p sequins-codegen` passes |
| 6  | Cycle detection produces E0500 diagnostics with full cycle path | VERIFIED | `graph_validate()` in validate.rs uses DFS path reconstruction; E0500 message format: "cycle detected in signal flow: gain -> output -> gain"; unit test confirms |
| 7  | VST3 class ID uses FNV-1a (stable across Rust toolchain versions) | VERIFIED | `class_id.rs` imports `fnv::FnvHasher`; replaces `DefaultHasher` with same two-pass algorithm |
| 8  | sequins-sim crate: SfgInterpreter maps SfgNode::Gain to fundsp mul() AudioUnit | VERIFIED | `interpreter.rs` uses `fundsp::prelude32::mul(gain_value)` in `Box<dyn AudioUnit>`; drives `tick()` at 44100 Hz |
| 9  | impulse() and silence() generators produce correct signals | VERIFIED | `impulse(n)` = `[1.0, 0.0, ...]`; `silence(n)` = all zeros; 15 integration tests in `sequins-sim/tests/snapshots.rs` all pass |
| 10 | All three assertion types work correctly | VERIFIED | `check_signal_nonzero`, `check_no_denormals`, `check_output_matches_reference` implemented in assertions.rs; live gain fixture tests pass for all three |
| 11 | test blocks parse into TestDecl AST nodes alongside PluginDecl | VERIFIED | `TestDecl`, `TestSignal`, `TestAssertion`, `TopLevelItem`, `Ast { items: Vec<TopLevelItem> }` all defined in ast.rs; 16 parser snapshot tests pass |
| 12 | `test_decl` combinator parses `test Name { signal X; assert Y }` | VERIFIED | `test_decl` parser combinator in parser.rs at line 514; uses `choice((plugin_decl, test_decl))` for top-level grammar |
| 13 | `--json` flag produces structured JSON output | VERIFIED | `render_json()` serializes `TestSuiteResult` via serde_json; JSON run confirmed: `{"total":3,"passed":3,"failed":0,...}` |
| 14 | Existing `sequins build` behavior unchanged — test blocks ignored by codegen | VERIFIED | `TypedAst.tests` field passes test blocks through; codegen reads only the plugin from `SfgGraph`; `cargo test -p sequins-codegen` passes; build command unchanged in main.rs |

**Score:** 14/14 truths verified

---

## Required Artifacts

### Plan 03-01 Artifacts

| Artifact | Provides | Status | Evidence |
|----------|----------|--------|----------|
| `crates/sequins-ir/src/graph.rs` | SfgGraph with StableDiGraph<SfgNode, ()> DAG + schedule() | VERIFIED | Contains `StableDiGraph`, `schedule()` via toposort, `schedule_nodes()` for external crates |
| `crates/sequins-ir/src/node.rs` | SfgNode enum (Gain, Output) with span data | VERIFIED | `enum SfgNode { Gain(GainNode), Output { span: SimpleSpan } }` with `label()` and `span()` |
| `crates/sequins-ir/src/lower.rs` | lower() builds petgraph DAG from TypedAst | VERIFIED | `pub fn lower(typed: &TypedAst, source_file: &str) -> SfgGraph` builds StableDiGraph with gain→output edge |
| `crates/sequins-ir/src/validate.rs` | graph_validate() cycle detection with path reconstruction | VERIFIED | `pub fn graph_validate(graph: &SfgGraph) -> DiagnosticBag` with DFS cycle path; E0500 emitted |
| `crates/sequins-diagnostics/src/diagnostic.rs` | Phase::Graph variant for E0500-E0549 | VERIFIED | `Graph` variant present in `Phase` enum with documentation of E0500-E0549 range |

### Plan 03-02 Artifacts

| Artifact | Provides | Status | Evidence |
|----------|----------|--------|----------|
| `crates/sequins-sim/src/interpreter.rs` | SfgInterpreter mapping SfgNode to Box<dyn AudioUnit> | VERIFIED | `SfgInterpreter::simulate()` uses `fundsp::prelude32::mul()` via `AudioUnit` trait; `with_gain()` builder |
| `crates/sequins-sim/src/signals.rs` | impulse() and silence() signal generators | VERIFIED | `pub fn impulse(n_samples: usize) -> Vec<f32>` and `pub fn silence(n_samples: usize) -> Vec<f32>` |
| `crates/sequins-sim/src/assertions.rs` | Assertion check functions | VERIFIED | `pub fn check_signal_nonzero`, `pub fn check_no_denormals`, `pub fn check_output_matches_reference` |
| `crates/sequins-sim/src/runner.rs` | TestRunner executing test suite against SFG | VERIFIED | `pub fn run_tests(graph: &SfgGraph, tests: &[TestCase]) -> TestSuiteResult` with timing |
| `crates/sequins-sim/src/output.rs` | Text and JSON rendering of test results | VERIFIED | `pub fn render_text(result: &TestSuiteResult) -> String` and `pub fn render_json(...)` |

### Plan 03-03 Artifacts

| Artifact | Provides | Status | Evidence |
|----------|----------|--------|----------|
| `crates/sequins-parser/src/ast.rs` | TestDecl, TestSignal, TestAssertion AST nodes | VERIFIED | All three types defined; `TopLevelItem` enum; `Ast { items: Vec<TopLevelItem> }` |
| `crates/sequins-parser/src/parser.rs` | test_decl parser combinator | VERIFIED | `test_decl` at line 514; integrated into `choice((plugin_decl, test_decl))` top-level grammar |
| `crates/sequins-cli/src/test_cmd.rs` | sequins test subcommand implementation | VERIFIED | `pub fn run_test(sqns_path: &Path, json: bool) -> Result<(), Box<dyn std::error::Error>>` — full 10-step pipeline |
| `tests/fixtures/gain.sqns` | Gain plugin with inline test blocks | VERIFIED | 3 test blocks: gain_impulse, gain_silence, gain_reference; all with valid syntax |

---

## Key Link Verification

| From | To | Via | Status | Evidence |
|------|----|-----|--------|----------|
| `sequins-ir/src/lower.rs` | `sequins-ir/src/graph.rs` | `lower()` constructs `SfgGraph` with `dag` field | WIRED | `SfgGraph { plugin_name, source_file, gain_node, dag, gain_idx, output_idx }` returned |
| `sequins-ir/src/validate.rs` | `sequins-diagnostics` | `graph_validate` emits `DiagnosticBag` errors for cycles | WIRED | `use sequins_diagnostics::{DiagnosticBag, Phase}`; E0500 emitted via `bag.error(...)` |
| `sequins-codegen` | `sequins-ir` | codegen uses SfgGraph public API unchanged | WIRED | `cargo test -p sequins-codegen` passes; `sfg.plugin_name`, `sfg.gain_node` still accessible |
| `sequins-sim/src/interpreter.rs` | `sequins-ir` | interpreter reads SfgNode variants and schedule_nodes() | WIRED | `use sequins_ir::node::SfgNode`; `graph.schedule_nodes()` called in `simulate()` |
| `sequins-sim/src/interpreter.rs` | `fundsp` | maps SfgNode::Gain to fundsp mul() via AudioUnit trait | WIRED | `use fundsp::prelude32::*`; `Box::new(mul(gain_value))` stored as `Box<dyn AudioUnit>`; `unit.tick()` called |
| `sequins-sim/src/runner.rs` | `sequins-sim/src/assertions.rs` | runner calls assertion check functions on simulation output | WIRED | `check_signal_nonzero`, `check_no_denormals`, `check_output_matches_reference` called in `run_tests()` match block |
| `crates/sequins-cli/src/test_cmd.rs` | `crates/sequins-sim` | test command builds TestCases from AST, passes to run_tests() | WIRED | `run_tests(&graph, &test_cases)` at step 8; `convert_test_decl()` bridges AST→TestCase |
| `crates/sequins-parser/src/parser.rs` | `crates/sequins-parser/src/ast.rs` | test_decl combinator produces TestDecl AST nodes | WIRED | `test_decl` combinator maps to `RawItem::Test`; `parse()` converts to `TestDecl` |
| `crates/sequins-cli/src/test_cmd.rs` | `crates/sequins-sim/src/output.rs` | test command renders results as text or JSON | WIRED | `render_text()` and `render_json()` imported; called conditionally on `json` flag |

---

## Requirements Coverage

| Requirement | Source Plans | Description | Status | Evidence |
|-------------|-------------|-------------|--------|----------|
| TOOL-05 | 03-01, 03-02, 03-03 | `sequins test` runs DSP simulation without a DAW — validates signal math | SATISFIED | `sequins test gain.sqns` produces `3/3 tests passed (0ms)`; full pipeline from parse→type-check→lower→validate→simulate→render wired in test_cmd.rs |

No orphaned requirements — REQUIREMENTS.md maps only TOOL-05 to Phase 3, and all three plans claim it. The traceability table shows TOOL-05 as "In Progress" but the code proves it is implemented.

Note: ROADMAP.md progress table shows `1/3` plans complete for Phase 3 and checkboxes show 03-02 and 03-03 as `[ ]`. This is stale documentation — git log confirms commits `1b7c44f` (03-02 GREEN), `14a2b70` (03-03 task 1), and `006b3a8` (03-03 task 2) all exist and the implementation is live and passing. The planning docs were not updated to reflect actual completion.

---

## Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `crates/sequins-ir/src/graph.rs` | 155, 195 | Comment text mentions `todo!()` in test doc strings (historical RED-phase documentation) | Info | None — these are test comments describing the pre-implementation state, not actual `todo!()` calls in production code |

No blockers. No stubs. No placeholder implementations found.

---

## Human Verification Required

### 1. Build pipeline backward compatibility with test blocks

**Test:** Run `cargo run -p sequins-cli -- build tests/fixtures/gain.sqns` and load the produced `GainPlugin.vst3` in Logic Pro
**Expected:** Plugin loads without crash, processes audio with the gain knob, test blocks in gain.sqns are silently ignored (not compiled into the plugin bundle)
**Why human:** Logic Pro plugin loading requires a DAW session and a physical audio interface to verify audio processing. Cannot be verified programmatically from the terminal.

---

## Summary

Phase 3 goal is fully achieved. All 14 observable truths are verified against the actual codebase:

- **Plan 03-01** (petgraph SFG): `StableDiGraph<SfgNode, ()>` backs the IR; `schedule()` returns topological order via petgraph toposort; `graph_validate()` detects cycles and emits E0500 with DFS-reconstructed cycle path; FNV-1a replaces DefaultHasher in class_id.rs; backward API compatibility confirmed by passing sequins-codegen tests.

- **Plan 03-02** (sequins-sim): `SfgInterpreter::simulate()` maps `SfgNode::Gain` to `fundsp::prelude32::mul()` AudioUnit and drives `tick()` at 44100 Hz; `impulse()` and `silence()` generators work correctly; all three assertion types (`signal_nonzero`, `no_denormals`, `output_matches_reference`) are substantively implemented with proper failure diagnostics; `run_tests()` orchestrates signal → simulation → assertions with wall-clock timing; text and JSON renderers match the planned format.

- **Plan 03-03** (test block grammar + CLI): `test Name { signal X; assert Y }` blocks parse correctly via a real `test_decl` chumsky combinator; `Ast` changed from enum to struct with `Vec<TopLevelItem>`; type checker passes test blocks through to `TypedAst.tests`; `test_cmd::run_test()` implements the full 10-step pipeline from file read to exit code; `sequins test gain.sqns` produces `3/3 tests passed (0ms)` with exit 0; `--json` produces valid structured output.

The one item needing human eyes is verifying that `sequins build` still produces a working VST3 with test blocks present in the source — the automated build test passes but DAW loading requires human validation.

---

_Verified: 2026-02-17_
_Verifier: Claude (gsd-verifier)_
