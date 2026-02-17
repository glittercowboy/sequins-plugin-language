---
phase: 04-dsp-stdlib-reference-plugin
plan: 03
subsystem: codegen, simulation
tags: [nih-plug, fundsp, FloatParam, FloatRange, biquad, delay, oscillator, adsr, dsp]

# Dependency graph
requires:
  - phase: 04-02
    provides: SfgNode::Filter/Delay/Oscillator/Envelope, IrParamDecl, lower_with_process()
  - phase: 03-02
    provides: SfgInterpreter base, schedule_nodes(), fundsp prelude32 integration

provides:
  - emit_params_from_decls(): generates #[derive(Params)] struct + Default impl with correct FloatRange per unit
  - emit_process_from_sfg(): per-node process body from SFG schedule (filter, delay, osc, env, gain)
  - emit_plugin() Phase 4 dispatch: routes to Phase 3 compat or Phase 4 codegen based on param_decls
  - SfgInterpreter multi-node signal routing via HashMap<NodeIndex, Vec<f32>>
  - All 5 DSP primitives implemented in simulation: Filter/Delay/Oscillator/Envelope/Input
  - 6 DSP reference tests: LP filter, HP filter, delay+feedback, sine osc, ADSR envelope, gain regression
  - schedule_connected_nodes(), predecessors(), node_data() added to SfgGraph public API
  - NodeIndex re-exported from sequins-ir for external crate access

affects: [04-04, codegen-backend, sim-backend]

# Tech tracking
tech-stack:
  added: [sequins-parser dep added to sequins-codegen for ParamUnit access]
  patterns:
    - "FloatRange::Skewed for Hz and Ms params (perceptual spacing); FloatRange::Linear for Db and Linear"
    - "SmoothingStyle::Logarithmic(5.0) for Hz/Ms; SmoothingStyle::Linear(5.0) for Db/Linear"
    - "RBJ Audio EQ Cookbook biquad coefficients in generated process body"
    - "schedule_connected_nodes() filters synthetic placeholder nodes (no edges) from graph traversal"
    - "adsr_live gate protocol: send gate=0 first sample to init release_start, then gate=1 to attack"
    - "Multi-node signal routing: HashMap<NodeIndex, Vec<f32>> accumulated in topological order"
    - "DelayBuffer ring buffer: Vec<f32> + write_pos usize, feedback capped at 0.99"

key-files:
  created:
    - crates/sequins-sim/tests/dsp_reference.rs
    - crates/sequins-codegen/tests/snapshots/snapshots__emit_params_hz.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__emit_params_linear.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__emit_plugin_phase4_freq.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__emit_process_filter.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__emit_process_gain.snap
  modified:
    - crates/sequins-codegen/src/emit.rs
    - crates/sequins-codegen/src/lib.rs
    - crates/sequins-codegen/Cargo.toml
    - crates/sequins-codegen/tests/snapshots.rs
    - crates/sequins-ir/src/graph.rs
    - crates/sequins-ir/src/lib.rs
    - crates/sequins-sim/src/interpreter.rs

key-decisions:
  - "schedule_connected_nodes() added to SfgGraph to filter synthetic placeholder gain nodes (no edges) — these are added by lower_with_process() for backward-compat but must not appear in Phase 4 process body codegen"
  - "emit_params_from_decls() generates BOTH the #[derive(Params)] struct AND Default impl — plan spec requires a single function for both, not separate structs"
  - "adsr_live requires gate=0 first to initialize release_start to time=0, then gate=1 to trigger attack — documented in interpreter.rs comments"
  - "NodeIndex re-exported from sequins-ir so sequins-sim can use schedule() + predecessors() without a direct petgraph dependency"
  - "Multi-node signal routing: predecessors summed (zero-input nodes use input buffer, source nodes like osc/adsr ignore it)"

patterns-established:
  - "FloatRange per ParamUnit: Hz/Ms → Skewed{skew_factor(-2.0)}, Db/Linear → Linear"
  - "Phase 3 backward compat: emit_plugin() checks param_decls.is_empty() and dispatches to old or new codegen path"
  - "Simulation multi-node routing: walk schedule(), gather predecessor signals, process node, store in HashMap"

requirements-completed: [DSP-02, DSP-03, DSP-04, DSP-05]

# Metrics
duration: 16min
completed: 2026-02-17
---

# Phase 4 Plan 03: Codegen + Simulation DSP Extension Summary

**FloatParam codegen with correct FloatRange per unit type, biquad filter process body, and multi-node fundsp simulation for all 5 DSP primitives with 6 reference tests**

## Performance

- **Duration:** 16 min
- **Started:** 2026-02-17T20:35:50Z
- **Completed:** 2026-02-17T20:51:30Z
- **Tasks:** 2
- **Files modified:** 12

## Accomplishments

- Extended `emit_plugin()` to dispatch between Phase 3 (gain-only) and Phase 4 (param_decls) codegen paths — backward compat preserved
- `emit_params_from_decls()` generates `#[derive(Params)]` struct with correctly-typed `FloatParam` per `IrParamDecl` (Hz→Skewed, Ms→Skewed, Db→Linear, Linear→Linear)
- `emit_process_from_sfg()` walks the SFG schedule and emits per-node process code: RBJ biquad filter, ring-buffer delay (feedback capped 0.99), phase-accumulator oscillator, ADSR state machine
- Refactored `SfgInterpreter::simulate()` to proper multi-node routing with `HashMap<NodeIndex, Vec<f32>>`, enabling arbitrary DSP graphs (not just linear gain chains)
- All 5 DSP primitives implemented in simulation via fundsp: LP/HP/BP/Notch filters, delay, sine/saw/square/triangle oscillators, ADSR envelope
- 6 DSP reference tests verify numerical correctness against fundsp reference outputs; all 21 sequins-sim tests pass

## Task Commits

1. **Task 1: Codegen FloatParam and DSP process body** - `5ac5381` (feat)
2. **Task 2: Simulation interpreter DSP primitives + reference tests** - `b8ed4ad` (feat)

## Files Created/Modified

- `crates/sequins-codegen/src/emit.rs` — Phase 4 emit functions: emit_params_from_decls, emit_process_from_sfg, emit_plugin_phase4, biquad codegen
- `crates/sequins-codegen/src/lib.rs` — Exported emit_params_from_decls and emit_process_from_sfg
- `crates/sequins-codegen/Cargo.toml` — Added sequins-parser dep for ParamUnit access
- `crates/sequins-codegen/tests/snapshots.rs` — 7 new Phase 4 snapshot tests
- `crates/sequins-codegen/tests/snapshots/` — 5 new snapshot files for Phase 4 codegen
- `crates/sequins-ir/src/graph.rs` — Added schedule_connected_nodes(), predecessors(), node_data() + EdgeRef import
- `crates/sequins-ir/src/lib.rs` — Re-exported NodeIndex from petgraph
- `crates/sequins-sim/src/interpreter.rs` — Full rewrite: multi-node routing, all 5 DSP variants, DelayBuffer struct, with_param() builder
- `crates/sequins-sim/tests/dsp_reference.rs` — 6 DSP reference integration tests

## Decisions Made

- `schedule_connected_nodes()` added to SfgGraph: `lower_with_process()` adds a synthetic placeholder Gain node (no edges) for backward-compat `gain_idx` field. This node must be skipped in Phase 4 codegen/sim to avoid emitting spurious gain code. Connected-nodes filter handles this cleanly.
- `emit_params_from_decls()` generates both struct + Default impl: the plan spec says the function should generate both parts. Internally, `emit_plugin_phase4()` uses separate helper functions (`emit_params_struct_from_decls`, `emit_params_default`) to build the plugin template, while the public `emit_params_from_decls` produces the combined output for external use.
- `adsr_live` gate protocol: the fundsp ADSR envelope requires gate=0 for the first sample to initialize `release_start` to `time=0`, enabling the attack trigger condition. Without this, the envelope stays silent indefinitely. This behavior is documented in interpreter.rs.
- `NodeIndex` re-exported from `sequins-ir::lib` so `sequins-sim` can use the `schedule()` + `predecessors()` API without taking a direct `petgraph` dependency.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Added schedule_connected_nodes() to SfgGraph**
- **Found during:** Task 1 (emit_process_from_sfg implementation)
- **Issue:** Phase 4 codegen walking `schedule_nodes()` encountered the synthetic placeholder Gain node added by `lower_with_process()` (no edges, not part of user's process block). This produced spurious gain code in the filter process body.
- **Fix:** Added `schedule_connected_nodes()` to SfgGraph that filters nodes with at least one edge. Used by `emit_process_from_sfg()` and updated `process_node()` in interpreter.
- **Files modified:** crates/sequins-ir/src/graph.rs
- **Committed in:** 5ac5381 (Task 1)

**2. [Rule 2 - Missing Critical] Added predecessors()/node_data()/NodeIndex re-export to SfgGraph API**
- **Found during:** Task 2 (multi-node signal routing)
- **Issue:** The plan specified multi-node routing requiring edge queries, but `dag` and `NodeIndex` were `pub(crate)`. External crates (sequins-sim) had no way to query predecessors.
- **Fix:** Added `predecessors(NodeIndex)`, `node_data(NodeIndex)` public methods to SfgGraph. Re-exported `petgraph::graph::NodeIndex` from sequins-ir::lib.
- **Files modified:** crates/sequins-ir/src/graph.rs, crates/sequins-ir/src/lib.rs
- **Committed in:** b8ed4ad (Task 2)

**3. [Rule 1 - Bug] Fixed adsr_live gate trigger protocol**
- **Found during:** Task 2 (ADSR reference test)
- **Issue:** `adsr_live` requires gate=0 for the first sample to initialize `release_start` to `time=0`. Without it, the attack condition `release_start >= 0 && gate > 0` is never true, and the envelope stays silent.
- **Fix:** Added initial gate=0 sample in the Envelope branch of `process_node()`. Gate sequence: `[0, 1, 1, ..., 0, 0]`.
- **Files modified:** crates/sequins-sim/src/interpreter.rs
- **Committed in:** b8ed4ad (Task 2)

---

**Total deviations:** 3 auto-fixed (2 missing critical API, 1 bug)
**Impact on plan:** All auto-fixes required for correctness. No scope creep.

## Issues Encountered

- `.sqns` syntax for ADSR in process block: `env adsr(...)` is invalid — `env` is a reserved keyword token. Correct syntax is `adsr(...)` directly. Fixed in test helpers.
- `adsr_live` tick API: must be boxed as `Box<dyn AudioUnit>` to use the slice-based `tick(&[f32], &mut [f32])` API from `AudioUnit` trait. The concrete `An<EnvelopeIn<...>>` type uses a typed `tick()` with `Frame<>` parameters that conflict.

## Next Phase Readiness

- Codegen emits complete nih-plug plugins with FloatParam declarations and DSP process bodies from Phase 4 SFG graphs
- Simulation interpreter validates all 5 DSP primitives numerically against fundsp reference
- Ready for Phase 04-04: reference plugin end-to-end (full .sqns → VST3 build with filter/delay)

---
*Phase: 04-dsp-stdlib-reference-plugin*
*Completed: 2026-02-17*

## Self-Check: PASSED

All key files exist and both task commits verified:
- `5ac5381` — feat(04-03): codegen FloatParam decls and DSP process bodies
- `b8ed4ad` — feat(04-03): sim interpreter DSP primitives + reference tests
- `04-03-SUMMARY.md` — created at expected path
