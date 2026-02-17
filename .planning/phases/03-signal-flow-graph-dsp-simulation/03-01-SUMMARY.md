---
phase: 03-signal-flow-graph-dsp-simulation
plan: "01"
subsystem: ir
tags: [petgraph, StableDiGraph, toposort, fnv, FNV-1a, signal-flow-graph, cycle-detection, DAG]

# Dependency graph
requires:
  - phase: 02-codegen-shippable-slice
    provides: "SfgGraph flat stub with plugin_name/crate_name/gain_node public API that codegen depends on"
provides:
  - "StableDiGraph<SfgNode, ()> replaces flat Phase 2 SfgGraph stub — same public API"
  - "schedule() — topological ordering for codegen and simulation backend evaluation order"
  - "graph_validate() — cycle detection with E0500 diagnostic and full cycle path message"
  - "SfgNode enum (Gain, Output) with label() and span() methods for error reporting"
  - "Phase::Graph variant for E0500-E0549 graph validation errors in sequins-diagnostics"
  - "FNV-1a replaces DefaultHasher for stable VST3 class IDs across Rust toolchain versions"
affects:
  - 03-02-sequins-sim
  - 03-03-sequins-test-cli
  - 04-dsp-stdlib-reference-plugin

# Tech tracking
tech-stack:
  added:
    - "petgraph = 0.8 (StableDiGraph, toposort, Cycle detection)"
    - "fnv = 1.0 (FnvHasher for stable VST3 class IDs)"
    - "chumsky as sequins-ir dep (SimpleSpan for span data on SfgNode::Output)"
  patterns:
    - "schedule() is the single source of topological ordering — both codegen and sim use it"
    - "graph_validate() separates cycle detection from schedule() — schedule() panics on cycles"
    - "pub(crate) DAG fields — sequins-ir internals only; public API unchanged for codegen"
    - "Unit tests (inside crate) for pub(crate) field access; integration tests for public API only"

key-files:
  created:
    - "crates/sequins-ir/src/lower.rs — builds StableDiGraph from TypedAst"
    - "crates/sequins-ir/src/validate.rs — graph_validate() with DFS cycle path reconstruction"
  modified:
    - "crates/sequins-ir/src/graph.rs — SfgGraph with DAG fields + schedule()"
    - "crates/sequins-ir/src/node.rs — SfgNode enum (Gain/Output) with label()/span()"
    - "crates/sequins-ir/src/lib.rs — exports lower, graph_validate, SfgNode"
    - "crates/sequins-ir/Cargo.toml — added petgraph, sequins-diagnostics, chumsky deps"
    - "crates/sequins-diagnostics/src/diagnostic.rs — Phase::Graph variant"
    - "crates/sequins-codegen/src/class_id.rs — DefaultHasher → FnvHasher"
    - "crates/sequins-codegen/Cargo.toml — added fnv dep"
    - "Cargo.toml — added petgraph, fnv workspace deps"

key-decisions:
  - "SfgGraph keeps pub(crate) dag/gain_idx/output_idx — encapsulated from external crates, sequins-codegen public API unchanged"
  - "Cycle detection uses petgraph::algo::toposort + custom DFS path reconstruction for full cycle path in error message"
  - "SfgNode::Gain span is SimpleSpan(0..0) placeholder — Phase 4 will thread byte offsets through TypedAst"
  - "DefaultHasher→FnvHasher changes class ID values — one-time breaking change for any pre-Phase-3 built plugins (intentional, now permanently stable)"
  - "test_cycle_detection moved inside validate.rs #[cfg(test)] module — integration tests cannot access pub(crate) fields"
  - "SfgGraph no longer derives Serialize (StableDiGraph is not Serialize) — snapshot tests assert individual fields instead"

patterns-established:
  - "schedule() before rendering: both codegen and sim must call graph.schedule() for evaluation order"
  - "validate before schedule: call graph_validate() first, check has_errors(), then schedule() — schedule() panics on cycles"
  - "E0500-E0549 range: graph validation errors use Phase::Graph and E05xx codes"

requirements-completed: [TOOL-05]

# Metrics
duration: 10min
completed: 2026-02-17
---

# Phase 3 Plan 01: Petgraph SFG with Scheduling, Cycle Detection, and FNV Class IDs Summary

**petgraph StableDiGraph<SfgNode, ()> replaces Phase 2 flat stub with topological schedule(), DFS-based cycle detection (E0500), and FNV-1a VST3 class IDs — sequins-codegen API unchanged**

## Performance

- **Duration:** 10 min
- **Started:** 2026-02-17T18:49:07Z
- **Completed:** 2026-02-17T18:59:30Z
- **Tasks:** 2
- **Files modified:** 11

## Accomplishments

- StableDiGraph<SfgNode, ()> replaces the Phase 2 flat SfgGraph stub; public API (plugin_name, crate_name, gain_node) is unchanged so sequins-codegen compiles without modification
- schedule() calls petgraph::algo::toposort and returns NodeIndex order (sources first) — the single source of evaluation ordering for both codegen and future simulation backend
- graph_validate() detects cycles with petgraph toposort + custom DFS path reconstruction, emitting E0500 with human-readable "gain -> output -> gain" path and an actionable hint
- FNV-1a (FnvHasher) replaces DefaultHasher for VST3 class ID generation — stable across all Rust toolchain versions

## Task Commits

Each task was committed atomically:

1. **Task 1: Write failing tests (RED)** — `1f23d5f` (test)
2. **Task 2: Implement petgraph DAG, scheduling, cycle detection, fnv class ID (GREEN)** — `293d885` (feat)

## Files Created/Modified

- `crates/sequins-ir/src/lower.rs` — lower() builds StableDiGraph: adds Gain node, Output node, gain→output edge
- `crates/sequins-ir/src/validate.rs` — graph_validate() with toposort + DFS cycle path; unit tests including test_cycle_detection and test_valid_graph_no_errors
- `crates/sequins-ir/src/graph.rs` — SfgGraph with pub(crate) dag/gain_idx/output_idx; schedule() implementation; unit tests for dag nodes and topological order
- `crates/sequins-ir/src/node.rs` — SfgNode enum (Gain wrapping GainNode, Output with SimpleSpan); label() and span() methods
- `crates/sequins-ir/src/lib.rs` — module declarations and re-exports for lower, validate, SfgNode
- `crates/sequins-ir/Cargo.toml` — petgraph, sequins-diagnostics, chumsky dependencies added
- `crates/sequins-diagnostics/src/diagnostic.rs` — Phase::Graph variant; E0500–E0549 range documented
- `crates/sequins-codegen/src/class_id.rs` — FnvHasher replaces DefaultHasher; same two-pass algorithm
- `crates/sequins-codegen/Cargo.toml` — fnv dependency added
- `Cargo.toml` — petgraph = "0.8", fnv = "1.0" workspace dependencies
- `Cargo.lock` — locked petgraph 0.8.3, fixedbitset 0.5.7, fnv 1.0.7

## Decisions Made

- `pub(crate)` for DAG fields — keeps encapsulation tight; sequins-codegen uses only public API
- Cycle DFS path reconstruction is a custom algorithm (not petgraph built-in) — petgraph's `toposort` gives only the offending node, not the full cycle path; DFS from that node reconstructs the human-readable path
- `SimpleSpan(0..0)` placeholder on `SfgNode::Gain` — GainNode uses `source_line: u32` from Phase 2; converting to byte offset requires raw source string (Phase 4 threading)
- class_id hash values changed from Phase 2 (DefaultHasher) to Phase 3 (FnvHasher) — this is a one-time intentional breaking change for stability
- Snapshot tests for class_id updated via `INSTA_UPDATE=always` — new FNV values accepted and locked

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Moved cycle detection test to unit test inside validate.rs**
- **Found during:** Task 1 (RED phase test writing)
- **Issue:** Plan specified writing `test_cycle_detection` in `tests/snapshots.rs` (integration test), but integration tests cannot access `pub(crate)` fields (`dag`, `gain_idx`, `output_idx`) needed to manually construct a cyclic SfgGraph
- **Fix:** Moved `test_cycle_detection` to `#[cfg(test)]` module inside `crates/sequins-ir/src/validate.rs` where crate-private access is available. Added a note in `tests/snapshots.rs` explaining why.
- **Files modified:** `crates/sequins-ir/src/validate.rs`, `crates/sequins-ir/tests/snapshots.rs`
- **Verification:** `cargo test -p sequins-ir` passes; cycle detection test runs and passes in GREEN
- **Committed in:** `1f23d5f` (Task 1 RED), `293d885` (Task 2 GREEN)

**2. [Rule 1 - Bug] Removed Serialize derive from SfgGraph**
- **Found during:** Task 1 (struct definition)
- **Issue:** Phase 2 `SfgGraph` derived `Serialize`, but `StableDiGraph` does not implement `Serialize`, so adding the DAG field would fail compilation
- **Fix:** Removed `#[derive(Serialize)]` from `SfgGraph`. Updated `test_lower_gain_plugin` to assert individual fields instead of using `insta::assert_yaml_snapshot!`. Deleted the obsolete `snapshots__lower_gain_plugin.snap`.
- **Files modified:** `crates/sequins-ir/src/graph.rs`, `crates/sequins-ir/tests/snapshots.rs`
- **Verification:** `cargo build -p sequins-ir` succeeds; all tests pass
- **Committed in:** `1f23d5f` (Task 1)

**3. [Rule 3 - Blocking] Added chumsky as sequins-ir dependency**
- **Found during:** Task 1 (SfgNode::Output definition uses SimpleSpan)
- **Issue:** Plan says `Output { span: SimpleSpan }` but `chumsky` was not in `sequins-ir` dependencies, causing compile error
- **Fix:** Added `chumsky = { workspace = true }` to `crates/sequins-ir/Cargo.toml`
- **Files modified:** `crates/sequins-ir/Cargo.toml`
- **Verification:** `cargo build -p sequins-ir` succeeds
- **Committed in:** `1f23d5f` (Task 1)

---

**Total deviations:** 3 auto-fixed (1 Rule 1 bug, 1 Rule 2 missing critical, 1 Rule 3 blocking)
**Impact on plan:** All fixes necessary for correctness. The cycle test location change is a structural improvement (correct access control). No scope creep.

## Issues Encountered

- `SimpleSpan::new(start, end)` does not exist — `SimpleSpan` is constructed via `SimpleSpan::from(start..end)` or the `Span` trait method. Fixed by using `SimpleSpan::from(range)`.
- clippy `-D warnings` with stub todo!() stubs triggers `dead_code` on `pub(crate)` fields and `unused_variables` on stub args — fixed with `#[allow(dead_code)]` on fields and `_` prefixes on stub params.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- petgraph SFG IR is ready for Phase 3 Plan 02 (sequins-sim simulation backend) — `graph.schedule()` provides evaluation order, `SfgNode` variants define processable node types
- graph_validate() is ready to be called by the simulation engine and CLI before any graph evaluation
- sequins-codegen unchanged — Phase 2's shippable plugin still builds correctly

---
*Phase: 03-signal-flow-graph-dsp-simulation*
*Completed: 2026-02-17*
