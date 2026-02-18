---
phase: 06-ir-foundation-codegen-refactor
plan: 01
subsystem: testing
tags: [insta, snapshots, regression, sfg, petgraph, codegen]

# Dependency graph
requires:
  - phase: 05-verification-documentation-cleanup
    provides: gain.sqns and osc_adsr.sqns fixture files as verified codegen outputs
  - phase: 04-dsp-stdlib-reference-plugin
    provides: schedule_connected_nodes() on SfgGraph, emit_plugin(), full codegen pipeline
provides:
  - QUAL-01 regression guard — byte-identical fixture snapshots for gain.sqns and osc_adsr.sqns
  - schedule_connected_nodes_indexed() method on SfgGraph returning Vec<(usize, &SfgNode)>
affects:
  - 06-02 (plan depends on QUAL-01 guard being live before any codegen changes)
  - all future codegen changes (QUAL-01 snapshots will catch regressions)

# Tech tracking
tech-stack:
  added: []
  patterns:
    - QUAL-01 regression pattern: fixture-level snapshot tests lock full pipeline output as ground truth before refactor
    - Indexed schedule pattern: enumerate() after filter() gives position-aware node iteration

key-files:
  created:
    - crates/sequins-codegen/tests/snapshots/snapshots__qual01_gain_fixture.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__qual01_osc_adsr_fixture.snap
  modified:
    - crates/sequins-codegen/tests/snapshots.rs
    - crates/sequins-ir/src/graph.rs

key-decisions:
  - "QUAL-01 snapshots accepted at plan start — ground truth before any v1.1 codegen changes touch emit.rs"
  - "schedule_connected_nodes_indexed() reuses schedule_connected_nodes() filter logic, adds .enumerate() — no new filtering logic introduced"

patterns-established:
  - "QUAL-01 regression guard: emit_from_fixture() helper drives full .sqns → check → lower → emit_plugin() pipeline; insta snapshot locks output"
  - "Indexed schedule: .filter().map().enumerate().collect() pattern for position-aware connected-node iteration"

requirements-completed: [QUAL-01]

# Metrics
duration: 6min
completed: 2026-02-17
---

# Phase 06 Plan 01: QUAL-01 Regression Guard and Indexed Schedule Summary

**QUAL-01 byte-identical snapshots for gain.sqns and osc_adsr.sqns locked, plus schedule_connected_nodes_indexed() API for position-aware state field codegen**

## Performance

- **Duration:** 6 min
- **Started:** 2026-02-17T23:50:27Z
- **Completed:** 2026-02-17T23:56:00Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- QUAL-01 regression guard live: any future codegen change that alters gain.sqns or osc_adsr.sqns output will fail immediately
- `emit_from_fixture()` helper drives the full `.sqns → sequins_types::check → sequins_ir::lower → sequins_codegen::emit_plugin` pipeline in two lines
- `schedule_connected_nodes_indexed()` available on SfgGraph returning `Vec<(usize, &SfgNode)>` with correct position sequencing and synthetic node exclusion
- 14 codegen tests + 10 sequins-ir tests all green; full workspace clean

## Task Commits

Each task was committed atomically:

1. **Task 1: Add QUAL-01 fixture-level regression snapshot tests** - `8d968c0` (feat)
2. **Task 2: Add schedule_connected_nodes_indexed() to SfgGraph** - `76ab948` (feat)

## Files Created/Modified
- `crates/sequins-codegen/tests/snapshots.rs` - Added emit_from_fixture() helper, test_qual01_gain_fixture_byte_identical, test_qual01_osc_adsr_fixture_byte_identical (2 new tests)
- `crates/sequins-codegen/tests/snapshots/snapshots__qual01_gain_fixture.snap` - Ground truth snapshot for gain.sqns full pipeline output
- `crates/sequins-codegen/tests/snapshots/snapshots__qual01_osc_adsr_fixture.snap` - Ground truth snapshot for osc_adsr.sqns full pipeline output
- `crates/sequins-ir/src/graph.rs` - Added schedule_connected_nodes_indexed() method and test_schedule_connected_nodes_indexed unit test

## Decisions Made
- QUAL-01 snapshots accepted at plan start via `INSTA_UPDATE=always` before any refactor changes touch `emit.rs` — this is the ground truth baseline
- `schedule_connected_nodes_indexed()` reuses the identical filter predicate from `schedule_connected_nodes()` and chains `.enumerate()` — no new filtering logic, no behavioral divergence risk

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- QUAL-01 guard is live: Plan 02 codegen changes to emit.rs will fail immediately if gain.sqns or osc_adsr.sqns output changes unexpectedly
- `schedule_connected_nodes_indexed()` is available for Plan 02 to use for state field indexing (n{pos}_biquad_x1_l) and named-bus variable generation (n{pos}_out_l)
- No blockers.

---
*Phase: 06-ir-foundation-codegen-refactor*
*Completed: 2026-02-17*
