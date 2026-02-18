---
phase: 10-regression-hardening-and-reference-plugin
plan: 01
subsystem: testing
tags: [insta, snapshots, regression, reference-plugin, codegen, split, feedback, lfo, env-follower]

# Dependency graph
requires:
  - phase: 09-dsp-primitives-raw-dsp-rt-safety-au-latency
    provides: LFO, env_follower, noise, raw_dsp, RT-safety codegen — all needed by reference plugin
  - phase: 08-feedback-mechanism
    provides: feedback() EdgeKind, dc_blocker auto-insertion, 1-sample-delay write-back
  - phase: 07-parallel-routing-clap-au
    provides: split/merge lowering, mix/add/multiply nodes, CLAP export
provides:
  - "examples/reference_plugin.sqns — POC-02 reference plugin exercising split/feedback/lfo/env_follower"
  - "tests/fixtures/reference_plugin.sqns — codegen test fixture"
  - "snapshots__reference_plugin_codegen.snap — locked codegen output (85th snapshot)"
  - "test_reference_plugin_fixture_codegen — integration regression guard in snapshots.rs"
  - "Confirmed audit: 84 pre-existing snapshots stable, QUAL-01 green, 0 batch-accepted regressions"
affects: [10-02-daw-validation, POC-02]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Reference plugin as integration artifact: single .sqns file exercising all four v1.1 feature types (split/feedback/lfo/env_follower)"
    - "env_follower must be connected to output path via multiply() to appear in codegen schedule"
    - "emit_from_fixture() pattern extended to cover multi-feature composite plugin"

key-files:
  created:
    - examples/reference_plugin.sqns
    - tests/fixtures/reference_plugin.sqns
    - crates/sequins-codegen/tests/snapshots/snapshots__reference_plugin_codegen.snap
  modified:
    - crates/sequins-codegen/tests/snapshots.rs

key-decisions:
  - "env_follower connected via multiply(shaped, envelope) to ensure it appears in schedule_connected_nodes_indexed() output — disconnected nodes are filtered by the has_edges predicate"
  - "ms (lowercase) used for millisecond params — parser maps 'ms' to ParamUnit::Ms; 'Ms' (PascalIdent) falls through to Linear"
  - "Reference plugin uses lfo_rate: Hz and fb_delay/ef_attack/ef_release: ms — unit parsing confirmed consistent with osc_adsr.sqns and env_follower.sqns"

patterns-established:
  - "POC-02 integration test pattern: composite fixture + codegen snapshot + sequins test simulation"

requirements-completed: [POC-02]

# Metrics
duration: 4min
completed: 2026-02-18
---

# Phase 10 Plan 01: Snapshot Regression Audit and Reference Plugin Summary

**POC-02 reference plugin (split/feedback/lfo/env_follower) authored, codegen snapshot locked at 85 total, simulation passes signal_nonzero — all v1.1 features proven in one fixture**

## Performance

- **Duration:** 4 min
- **Started:** 2026-02-18T14:53:07Z
- **Completed:** 2026-02-18T14:57:24Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- Confirmed 84 pre-existing snapshots are stable: 0 pending `.snap.new` files, 176 total tests passing, QUAL-01 guard (gain.sqns + osc_adsr.sqns byte-identical) green, no batch-accepted regressions in git log
- Authored `examples/reference_plugin.sqns`: the POC-02 deliverable combining `split {}`, `feedback()`, `lfo`, and `env_follower` in one file with all four connected to the output path
- Added `test_reference_plugin_fixture_codegen` snapshot test — locked codegen output as 85th snapshot; verified `lfo_phase`, `fb_prev_l`, `ef_level`, and `mix` state fields all present with no `Mutex`
- `sequins test examples/reference_plugin.sqns` passes: 1/1 tests passed (`signal_nonzero` + `no_denormals` assertions green)

## Task Commits

Each task was committed atomically:

1. **Task 1: Snapshot regression audit and QUAL-01 green gate** - read-only audit, no commit needed (confirmed via cargo test and git log inspection)
2. **Task 2: Author reference plugin fixture and lock codegen snapshot** - `314c92c` (feat)

## Files Created/Modified
- `examples/reference_plugin.sqns` - POC-02 reference plugin source combining all four v1.1 features
- `tests/fixtures/reference_plugin.sqns` - Copy for emit_from_fixture() codegen test pipeline
- `crates/sequins-codegen/tests/snapshots.rs` - Added test_reference_plugin_fixture_codegen with contract checks
- `crates/sequins-codegen/tests/snapshots/snapshots__reference_plugin_codegen.snap` - Locked codegen output (85th snapshot)

## Decisions Made
- `env_follower` connected via `multiply(shaped, envelope)` to ensure it appears in the codegen schedule. `schedule_connected_nodes_indexed()` filters out nodes with no edges (the `has_edges` predicate). A disconnected `envelope` binding would be silently excluded from codegen, defeating the purpose of using env_follower as a v1.1 feature demonstration.
- Used lowercase `ms` for millisecond params (not `Ms`). Parser at line 378 maps `"ms"` to `ParamUnit::Ms`; `"Ms"` (PascalIdent) falls through to `ParamUnit::Linear`. This was verified from parser source and confirmed by checking existing fixtures (`env_follower.sqns`, `osc_adsr.sqns`).

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None. The reference plugin compiled cleanly on the first attempt. The env_follower in a split branch wired correctly (Research Pitfall #2 did not manifest). The LFO + feedback interaction in the sample-major loop worked correctly (Research Pitfall #3 did not manifest). The `sequins test` simulation passed without debug investigation.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- POC-02 code-side gate is clear: reference plugin source exists, codegen snapshot locked, simulation passes
- Ready for Plan 10-02: DAW validation (build with `--au`, load in Logic Pro, preset round-trip)
- `auval -v aufx Refe Seqn` should pass (AU subtype `Refe` is unique from `Gain`, `Feed`, `LfoT`)

---
*Phase: 10-regression-hardening-and-reference-plugin*
*Completed: 2026-02-18*
