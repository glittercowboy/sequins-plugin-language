---
phase: 07-parallel-routing-and-signal-math
plan: 04
subsystem: compiler
tags: [rust, signal-types, validation, e0420, type-checker, tdd]

# Dependency graph
requires:
  - phase: 07-02
    provides: SfgNode::Mix/Add/Multiply with multi-predecessor DAG edges
  - phase: 07-03
    provides: validate_signal_types() already landed in 774f668 (pre-committed)
provides:
  - SignalType::Audio/Control enum in validate.rs
  - validate_signal_types() function enforcing TYPE-01/TYPE-02
  - E0420 error with "control signal" message and "multiply" fix hint
  - Integration into build.rs pipeline (between lower() and write_project())
  - tests/fixtures/control_to_output.sqns trigger fixture
  - 4 unit tests + 2 E2E integration tests for signal type enforcement
affects:
  - sequins-cli/src/build.rs (build pipeline now validates signal types before codegen)

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "SignalType enum local to validate.rs — not in types crate; avoids cross-crate coupling"
    - "validate_signal_types takes &mut DiagnosticBag — accumulates alongside graph_validate errors"
    - "Two-phase validation in build.rs: graph_validate() + validate_signal_types() share one bag"

key-files:
  created:
    - tests/fixtures/control_to_output.sqns
  modified:
    - crates/sequins-ir/src/validate.rs
    - crates/sequins-ir/src/lib.rs
    - crates/sequins-cli/src/build.rs
    - crates/sequins-ir/tests/snapshots.rs

key-decisions:
  - "Task 1 (validate_signal_types impl) was already committed in 774f668 from Plan 07-03 — confirmed and verified clean, not re-committed"
  - "SignalType enum defined locally in validate.rs (not types crate) — avoids unnecessary cross-crate coupling"
  - "validate_signal_types() takes &mut DiagnosticBag so E0420 errors accumulate in same bag as E0500 cycle errors"
  - "build.rs validates AFTER lower() and BEFORE write_project() — invalid graphs never emit code"
  - "Multiply node classified as Audio output regardless of modulator type — semantically correct: audio * control = audio"

# Metrics
duration: 6min
completed: 2026-02-18
---

# Phase 07 Plan 04: Signal Type Enforcement Summary

**SignalType enum + validate_signal_types() enforcing TYPE-01/TYPE-02: Oscillator/Envelope → Control, E0420 on control-to-output routing with multiply() fix hint**

## Performance

- **Duration:** 6 min
- **Started:** 2026-02-18T00:59:34Z
- **Completed:** 2026-02-18T01:05:34Z
- **Tasks:** 2
- **Files modified:** 4 (1 fixture created, 3 source files modified)

## Accomplishments

- SignalType::Audio/Control enum in validate.rs with TYPE-01 classification
- validate_signal_types() walks schedule, checks Output predecessors for control signals
- E0420 error: "control signal cannot be routed directly to audio output"
- E0420 hint: "Use multiply(input, lfo_signal) to modulate audio with the control signal..."
- Integrated into build.rs between lower() and write_project() via shared DiagnosticBag
- Exported SignalType and validate_signal_types from sequins-ir public API
- 4 unit tests in validate.rs (TDD RED→GREEN): osc→output (E0420), env→output (E0420), multiply→output (clean), audio chain (clean)
- control_to_output.sqns fixture: osc sine(freq: rate) -> output
- 2 E2E integration tests: fixture test + happy path multiply(sig, lfo) → output

## Task Commits

1. **Task 1: validate_signal_types() + SignalType enum** - `774f668` (pre-committed in Plan 07-03 feat commit)
2. **Task 2: control_to_output.sqns fixture + E2E integration tests** - `083d4e3` (feat)

## Files Created/Modified

- `crates/sequins-ir/src/validate.rs` — SignalType enum, node_signal_type(), validate_signal_types(), 4 TDD unit tests
- `crates/sequins-ir/src/lib.rs` — Export validate_signal_types and SignalType from public API
- `crates/sequins-cli/src/build.rs` — Graph validation step (graph_validate + validate_signal_types) after lower()
- `crates/sequins-ir/tests/snapshots.rs` — check_signal_types() helper, 2 E2E integration tests
- `tests/fixtures/control_to_output.sqns` — Fixture triggering E0420 (osc -> output)

## Decisions Made

- Task 1 was already fully implemented in commit 774f668 (Plan 07-03). The 07-03 execution included the validate_signal_types work as a deviation fix (compilation required exhaustive SfgNode match). Tests confirmed the implementation was correct; no re-implementation needed.
- SignalType defined locally in validate.rs: no cross-crate coupling needed since only validation code uses it.
- validate_signal_types() takes `&mut DiagnosticBag` (not returns new bag): consistent with graph_validate() accumulation pattern.

## Deviations from Plan

### Pre-existing Implementation (Continuation Context)

**Task 1 implementation was pre-committed in Plan 07-03:**
- **Found during:** Plan 07-04 Task 1 execution start
- **Situation:** Plan 07-03's commit 774f668 included validate_signal_types(), SignalType enum, 4 TDD unit tests, lib.rs export, and build.rs integration. This is the correct behavior — the 07-03 executor implemented the necessary pieces to make the workspace compile after adding SfgNode::Mix/Add/Multiply.
- **Action:** Confirmed implementation was correct against plan spec. Did not re-implement. Proceeded to Task 2 (fixture + E2E tests), which was genuinely new work.
- **Impact:** Zero deviation from plan intent. All plan contracts fulfilled.

---

**Total deviations:** 1 (pre-existing implementation — zero net impact)

## Issues Encountered

None — once the pre-commitment was identified, Task 2 executed cleanly without issues.

## Verification Results

1. `cargo test --workspace` — 173 tests pass, 0 failures
2. `osc sine(freq: rate) -> output` produces E0420 with correct hint (fixture test green)
3. `let sig = input; let lfo = osc sine(freq: rate); multiply(sig, lfo) -> output` compiles clean (happy path test green)
4. Envelope → output produces E0420 (unit test green)
5. Standard audio chains (input → filter → output) produce no signal type errors (unit test green)
6. `cargo clippy --workspace -- -D warnings` — zero warnings

## Next Phase Readiness

- Phase 7 complete: CLAP output, signal math AST/IR, Mix/Add/Multiply codegen, and signal type enforcement all landed
- Phase 8 (Feedback) can start: EdgeKind enum for Signal|Feedback edges on StableDiGraph

---

## Self-Check: PASSED

All key files verified:
- `tests/fixtures/control_to_output.sqns` — FOUND
- `crates/sequins-ir/src/validate.rs` — FOUND (contains validate_signal_types)
- `crates/sequins-cli/src/build.rs` — FOUND (contains validate_signal_types call)

Commits verified:
- `774f668` — FOUND (feat 07-03, contains validate_signal_types impl)
- `083d4e3` — FOUND (feat 07-04, contains fixture + E2E tests)
