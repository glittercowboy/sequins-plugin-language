---
phase: 06-ir-foundation-codegen-refactor
plan: 02
subsystem: codegen
tags: [codegen, biquad, named-bus, position-indexed, state-fields, phase4, nih-plug]

# Dependency graph
requires:
  - phase: 06-01
    provides: "schedule_connected_nodes_indexed() API + QUAL-01 regression snapshots as ground truth"
provides:
  - "Position-indexed state fields (n{pos}_biquad_x1_l, n{pos}_osc_phase, etc.) in Phase 4 codegen"
  - "Per-node named-bus signal variables (n{pos}_out_l / n{pos}_out_r) replacing signal_l/r"
  - "Collision-free multi-instance DSP node support (two filters in one process block)"
  - "test_two_filters_no_collision proving Phase 6 Success Criterion #2"
affects:
  - "Phase 7 (parallel routing): named-bus foundation is now in place"
  - "Any future plan that adds stateful DSP nodes to a process block"

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "n{pos}_ prefix on all state struct fields for position-indexed, collision-free DSP state"
    - "Per-node named-bus variables n{pos}_out_l/r (immutable let bindings) replacing mutable signal_l/r"
    - "Static run_adsr helper fn taking &mut state refs — avoids borrow checker conflict with indexed fields"
    - "Output node reads n{pred}_out_l where pred = pos - 1 (single linear path assumption, Phase 7 generalizes)"
    - "Gain at pos=0 reads *out_l directly (no predecessor) — handles lower_gain_only() graph structure"

key-files:
  created:
    - crates/sequins-codegen/tests/snapshots/snapshots__two_filters_no_collision.snap
  modified:
    - crates/sequins-codegen/src/emit.rs
    - crates/sequins-codegen/tests/snapshots.rs
    - crates/sequins-codegen/tests/snapshots/snapshots__emit_process_gain.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__emit_process_filter.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__emit_plugin_phase4_freq.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__qual01_osc_adsr_fixture.snap

key-decisions:
  - "run_adsr() changed to static fn taking &mut u8, &mut f32, &mut f32 — avoids borrow checker conflict between &self and &mut self.n{pos}_env_state; callers use Self::run_adsr()"
  - "Gain at pos=0 reads from *out_l directly (not a predecessor named bus) — required for lower_gain_only() graphs where Gain is the first connected node with no Input predecessor"
  - "Tasks 1 and 2 implemented together in a single refactor — named-bus and state-field indexing are inseparable concerns in emit_process_from_sfg()"
  - "Output at pos=0 degenerate guard added (writes *out_l = *out_l) — defensive, never triggered in practice"

requirements-completed: [QUAL-01]

# Metrics
duration: 18min
completed: 2026-02-17
---

# Phase 06 Plan 02: Named-Bus Codegen Refactor Summary

**Position-indexed state fields (n{pos}_biquad_x1_l) and per-node named buses (n{pos}_out_l) replace flat signal_l/r in Phase 4 codegen, enabling two biquad filters in one process block without Rust compile errors**

## Performance

- **Duration:** 18 min
- **Started:** 2026-02-17T00:00:00Z
- **Completed:** 2026-02-17T00:18:00Z
- **Tasks:** 3 (Tasks 1 and 2 implemented together as one logical refactor)
- **Files modified:** 7

## Accomplishments
- All Phase 4 DSP node state fields prefixed with n{pos}_ (n1_biquad_x1_l, n0_osc_phase, n1_env_gate, etc.), enabling multiple instances of the same node type
- signal_l/signal_r replaced with per-node immutable named buses (n0_out_l, n1_out_l, ...) — zero Phase 4 snapshots contain signal_l
- Two-filter collision test (DualFilterPlugin: input -> lp-filter -> hp-filter -> output) passes with distinct n1_biquad_* and n2_biquad_* fields
- QUAL-01 gain.sqns snapshot byte-identical — Phase 3 gain plugin path completely untouched
- osc_adsr.sqns snapshot re-baselined with reviewed indexed-name diffs (n0_osc_phase, n1_env_gate, Self::run_adsr(...) pattern)

## Task Commits

Each task was committed atomically:

1. **Tasks 1+2: Indexed state fields + named-bus signal variables** - `c8ea94c` (feat)
2. **Task 3: Two-filter collision test** - `7e36c84` (feat)

## Files Created/Modified
- `crates/sequins-codegen/src/emit.rs` - emit_plugin_phase4() uses schedule_connected_nodes_indexed(), state fields are n{pos}_*, process body uses named buses
- `crates/sequins-codegen/tests/snapshots.rs` - Updated test assertions from signal_l/r to _out_l/_out_r, added make_dual_filter_graph() + test_two_filters_no_collision
- `crates/sequins-codegen/tests/snapshots/snapshots__emit_process_gain.snap` - Re-baselined with n0_out_l/n1_out_l named buses
- `crates/sequins-codegen/tests/snapshots/snapshots__emit_process_filter.snap` - Re-baselined with n1_biquad_* indexed fields + named buses
- `crates/sequins-codegen/tests/snapshots/snapshots__emit_plugin_phase4_freq.snap` - Re-baselined (Gain at pos=0 reads *out_l directly)
- `crates/sequins-codegen/tests/snapshots/snapshots__qual01_osc_adsr_fixture.snap` - Re-baselined with n0_osc_phase, n1_env_*, Self::run_adsr() signature
- `crates/sequins-codegen/tests/snapshots/snapshots__two_filters_no_collision.snap` - New: proves dual-filter collision-free codegen

## Decisions Made
- `run_adsr()` changed from `&mut self` method to static `fn run_adsr(...)` taking mutable references to the 3 state fields — necessary because Rust cannot have `&self` and `&mut self.field` simultaneously; callers use `Self::run_adsr(gate, ..., &mut self.n1_env_state, &mut self.n1_env_level, &mut self.n1_env_release_level)`
- Gain node at pos=0 reads `*out_l` directly instead of a predecessor named bus — the lower_gain_only() path produces Gain→Output without an Input node, so the Gain is the first connected node (pos=0) with no predecessor
- Tasks 1 and 2 were naturally inseparable and implemented together: state field indexing and named-bus generation are both in emit_process_from_sfg(), touching the same loop

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed subtraction overflow in emit_process_from_sfg() for pos=0 nodes**
- **Found during:** Task 1 (state field and named-bus refactor)
- **Issue:** `let pred = pos - 1` panicked with overflow for Gain at pos=0 in lower_gain_only() graphs — this graph has no Input node so Gain is first
- **Fix:** Added `if pos == 0` guard for Gain node that reads from `*out_l` directly; same guard for Output node defensively
- **Files modified:** crates/sequins-codegen/src/emit.rs
- **Verification:** test_emit_plugin_phase4_dispatch passes; no more subtraction panic
- **Committed in:** c8ea94c (Task 1+2 commit)

**2. [Rule 1 - Bug] Fixed run_adsr borrow checker conflict with indexed state fields**
- **Found during:** Task 1 (designing indexed ADSR state emission)
- **Issue:** `&mut self` method + `&mut self.n1_env_state` in the call site would violate Rust borrow rules
- **Fix:** Changed run_adsr to static `fn` taking the 3 state fields as `&mut` parameters; no `self` receiver needed
- **Files modified:** crates/sequins-codegen/src/emit.rs
- **Verification:** qual01_osc_adsr snapshot shows Self::run_adsr(...) pattern; full workspace tests pass
- **Committed in:** c8ea94c (Task 1+2 commit)

---

**Total deviations:** 2 auto-fixed (both Rule 1 bugs discovered during implementation)
**Impact on plan:** Both fixes necessary for correctness. No scope creep.

## Issues Encountered
None beyond the two auto-fixed bugs above.

## Next Phase Readiness
- Named-bus codegen foundation complete — Phase 7 parallel routing can use the existing n{pos}_out_l pattern and extend the Output node to merge multiple predecessor buses
- Phase 6 Success Criteria 1, 2, 3 all satisfied
- All 15 codegen tests pass, full workspace green

---
*Phase: 06-ir-foundation-codegen-refactor*
*Completed: 2026-02-17*
