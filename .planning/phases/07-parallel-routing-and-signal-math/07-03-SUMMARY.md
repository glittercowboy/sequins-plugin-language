---
phase: 07-parallel-routing-and-signal-math
plan: 03
subsystem: codegen
tags: [rust, petgraph, codegen, signal-math, parallel-routing, simulation, biquad, dsp]

# Dependency graph
requires:
  - phase: 07-02
    provides: SfgNode::Mix/Add/Multiply IR variants with multi-predecessor DAG edges; node_to_position() and schedule_connected_with_idx() graph methods
  - phase: 06-ir-foundation-codegen-refactor
    provides: named-bus codegen model (n{pos}_out_l/r) and position-indexed state fields

provides:
  - "emit_process_from_sfg() handles Mix/Add/Multiply with predecessor position map (no pos-1 assumption)"
  - "Output node uses idx_to_pos[predecessor] instead of pos-1 — fully multi-path-aware"
  - "predecessors() returns insertion-order FIFO — preds[0]=a, preds[1]=b for mix(a, b, amount)"
  - "SfgInterpreter handles Mix/Add/Multiply nodes with individual predecessor signals"
  - "tests/fixtures/parallel_filter.sqns: split{}/add()/mix() parallel routing fixture"
  - "parallel_filter_codegen snapshot locked — codegen output for parallel routing"
  - "ROUTE-04 simulation tests: mix at 0.0=dry, mix at 1.0=wet verified"

affects:
  - 07-04 (type checker validates mix/add/multiply arg references against declared bindings)

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Predecessor position map: idx_to_pos from node_to_position() used for all multi-fan-in codegen"
    - "schedule_connected_with_idx() provides (pos, NodeIndex, &SfgNode) triples for codegen loop"
    - "predecessors() FIFO ordering: preds.reverse() after petgraph LIFO edges_directed(Incoming)"
    - "Mix/Add/Multiply in simulate(): handled before process_node() to access individual signals"

key-files:
  created:
    - tests/fixtures/parallel_filter.sqns
    - crates/sequins-codegen/tests/snapshots/snapshots__parallel_filter_codegen.snap
  modified:
    - crates/sequins-codegen/src/emit.rs
    - crates/sequins-ir/src/graph.rs
    - crates/sequins-sim/src/interpreter.rs
    - crates/sequins-codegen/tests/snapshots.rs
    - crates/sequins-sim/tests/snapshots.rs
    - crates/sequins-codegen/tests/snapshots/snapshots__emit_process_filter.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__emit_process_gain.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__emit_plugin_phase4_freq.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__qual01_osc_adsr_fixture.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__two_filters_no_collision.snap

key-decisions:
  - "predecessors() reversed to FIFO order — petgraph StableDiGraph edges_directed(Incoming) is LIFO; reversal ensures preds[0]=a for mix(a,b,amount) semantics"
  - "Mix/Add/Multiply handled in simulate() before process_node() — need individual predecessor signals (not summed) from signals map; process_node() API unchanged"
  - "emit_process_from_sfg() loops over schedule_connected_with_idx() — provides NodeIndex for graph.predecessors() calls without changing existing state-field loop"
  - "Output node uses idx_to_pos[preds[0]] — eliminates pos-1 assumption; correct for linear and parallel topologies"
  - "Degenerate fallback: pos.saturating_sub(1) used when predecessors is empty — handles edge cases safely without panicking"

patterns-established:
  - "Multi-predecessor codegen: always use idx_to_pos map, never assume pos-1 for predecessor position"
  - "Signal math formula: mix(a,b,amount) = a*(1-amount) + b*amount — amount=0 → a (dry), amount=1 → b (wet)"
  - "Parallel routing fixture pattern: split{} + named bindings + add/mix merge nodes + output"

requirements-completed:
  - ROUTE-01
  - ROUTE-02
  - ROUTE-03
  - ROUTE-04
  - LANG-09

# Metrics
duration: 10min
completed: 2026-02-18
---

# Phase 07 Plan 03: Signal Math Codegen and Parallel Routing Fixture Summary

**Mix/Add/Multiply codegen with predecessor position map + parallel_filter.sqns fixture proving split/merge end-to-end; ROUTE-04 dry/wet simulation verified**

## Performance

- **Duration:** 10 min
- **Started:** 2026-02-18T00:59:10Z
- **Completed:** 2026-02-18T01:09:11Z
- **Tasks:** 2
- **Files modified:** 11 (emit.rs, graph.rs, interpreter.rs, 2 test files, 6 snapshots, 1 fixture)

## Accomplishments
- emit_process_from_sfg() now generates correct code for SfgNode::Mix (crossfade), Add (sum), and Multiply (param or signal-bus modulation) using predecessor position map instead of pos-1 assumption
- Output node codegen uses actual predecessor lookup via idx_to_pos — eliminates the "single signal path assumed" placeholder from Phase 6
- SfgInterpreter::simulate() handles Mix/Add/Multiply nodes with individual predecessor signals for correct ROUTE-04 dry/wet behavior
- parallel_filter.sqns fixture compiles through full pipeline to valid Rust with distinct filter state fields (n1_biquad_* and n3_biquad_*) proving LANG-09
- ROUTE-04 verified: simulation tests confirm mix at 0.0 = dry, mix at 1.0 = wet

## Task Commits

Each task was committed atomically:

1. **Task 1: Add Mix/Add/Multiply codegen with predecessor position map** - `774f668` (feat)
2. **Task 2: Simulation support + parallel routing fixture** - `185d884` (feat)

## Files Created/Modified
- `crates/sequins-codegen/src/emit.rs` — emit_process_from_sfg() uses schedule_connected_with_idx(); Mix/Add/Multiply codegen arms; Output node predecessor lookup; all other nodes use idx_to_pos too
- `crates/sequins-ir/src/graph.rs` — predecessors() now returns FIFO order (preds.reverse()); documented petgraph LIFO behavior
- `crates/sequins-sim/src/interpreter.rs` — Mix/Add/Multiply handled directly in simulate() with individual predecessor signals from the signals map
- `tests/fixtures/parallel_filter.sqns` — Parallel routing fixture: split{} block, lp+hp filters, add() merge, mix() dry/wet with test block
- `crates/sequins-codegen/tests/snapshots.rs` — Added test_parallel_filter_fixture_codegen() with LANG-09 and ROUTE-04 contract checks
- `crates/sequins-sim/tests/snapshots.rs` — Added ROUTE-04 simulation tests (mix at 0.0=dry, mix at 1.0=wet, add output nonzero)
- `crates/sequins-codegen/tests/snapshots/snapshots__parallel_filter_codegen.snap` — Locked parallel routing codegen output
- 5 existing snapshots updated — removed "NOTE: single signal path assumed" comment, predecessor lookup now active for Output node

## Decisions Made

- `predecessors()` reversed to FIFO order: petgraph's `StableDiGraph.edges_directed(Incoming)` returns edges in LIFO order (last-added first). This means if lower.rs adds edge(dry→mix) before edge(wet→mix), `preds[0]` would be wet without the reverse. Reversal restores insertion-order semantics so `mix(a, b, amount)` maps to `preds[0]=a` and `preds[1]=b` correctly.

- Mix/Add/Multiply in `simulate()` before `process_node()`: The existing `process_node()` API takes a single `input_signal: &[f32]` (the summed predecessor signals). Mix/Add/Multiply need individual predecessor signals (not summed) to implement correct crossfade/addition/multiplication semantics. Adding a match arm directly in `simulate()` avoids changing `process_node()`'s API while keeping the logic clean.

- `emit_process_from_sfg()` loops over `schedule_connected_with_idx()`: This provides `(pos, NodeIndex, &SfgNode)` triples. The NodeIndex access enables `graph.predecessors(*node_idx)` calls for all node types, not just Mix/Add/Multiply. This makes the codegen uniformly multi-predecessor-aware (future-proof for any topology).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed predecessors() returning LIFO order causing inverted mix(a,b) semantics**
- **Found during:** Task 2 (parallel_filter_codegen snapshot review)
- **Issue:** petgraph's `edges_directed(Incoming)` returns edges in LIFO order. `mix(dry, wet, amount)` was generating `n_wet*(1-amount) + n_dry*amount` — the opposite of the intended `dry*(1-amount) + wet*amount`. At amount=0 this produced wet signal instead of dry.
- **Fix:** Added `preds.reverse()` in `graph.rs predecessors()` to restore insertion-order semantics. Documented the LIFO behavior in the function comment.
- **Files modified:** `crates/sequins-ir/src/graph.rs`
- **Verification:** `test_mix_at_zero_equals_dry` passes (output[0] ≈ 1.0); `cargo test --workspace` all pass
- **Committed in:** `185d884` (Task 2 commit)

---

**Total deviations:** 1 auto-fixed (Rule 1 — semantic bug in predecessor ordering)
**Impact on plan:** The fix is fundamental for correct ROUTE-04 behavior. Without it, mix(dry, wet, 0.0) would produce wet signal. The fix is minimal (1 line + comment) and doesn't affect any other callers.

## Issues Encountered
None — plan executed cleanly once the predecessor ordering bug was discovered and fixed during snapshot review.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Phase 7 Plan 04 (type checker for signal math) can now validate that mix/add/multiply reference declared let bindings
- ROUTE-01 through ROUTE-04 and LANG-09 requirements are all satisfied
- parallel_filter.sqns snapshot is locked as regression guard for parallel routing codegen
- All 5 requirements from this plan's frontmatter are completed

## Self-Check: PASSED

- emit.rs: FOUND (schedule_connected_with_idx, Mix/Add/Multiply arms, Output predecessor lookup)
- graph.rs: FOUND (predecessors() with preds.reverse())
- interpreter.rs: FOUND (Mix/Add/Multiply handled in simulate())
- parallel_filter.sqns: FOUND
- snapshots__parallel_filter_codegen.snap: FOUND
- Commit 774f668 (Task 1): FOUND
- Commit 185d884 (Task 2): FOUND
- mix_amount in codegen snapshot: FOUND
- add node in codegen snapshot: FOUND
- n1_biquad and n3_biquad distinct positions in snapshot: FOUND (LANG-09)

---
*Phase: 07-parallel-routing-and-signal-math*
*Completed: 2026-02-18*
