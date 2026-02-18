---
phase: 08-feedback-mechanism
plan: 03
subsystem: compiler-diagnostics
tags: [rust, diagnostics, validation, dsp, comp-01, dc-blocker, warnings]

# Dependency graph
requires:
  - phase: 08-02
    provides: SfgNode::DcBlocker + Feedback lowering + DC blocker IIR codegen
  - phase: 08-01
    provides: Feedback parse + lower + validate_feedback_loops + EdgeKind::Feedback
provides:
  - Severity::Warning variant in diagnostics system (Phase 1 decision overridden per COMP-01)
  - DiagnosticBag::warn() + has_warnings() + warning_count() methods
  - Warning tier in render_text() (yellow ariadne label) and render_json() (warning_count field)
  - validate_dc_blocker() in sequins-ir: COMP-01 auto-insertion of DcBlocker after Feedback paths
  - W0001 warning code with message + hint per COMP-01 spec
  - feedback_no_dc_blocker.sqns fixture for COMP-01 testing
  - Build pipeline: validate_dc_blocker() runs after validate_feedback_loops(), before codegen
  - Phase 9 waveshaper stub in validate_dc_blocker()
  - COMP-01 fully satisfied for feedback paths

affects:
  - phase-09-au-waveshaper
  - phase-09-rt-safety

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "W-prefix warning codes (W0001) distinguished from E-prefix error codes"
    - "validate_dc_blocker takes &mut SfgGraph — validation pass may mutate graph (auto-insertion)"
    - "BFS on Signal-edge successors to detect DcBlocker downstream of Feedback node"
    - "Warnings collected in same DiagnosticBag as errors — has_errors() ignores warnings"
    - "Build pipeline aborts on has_errors() but continues through has_warnings()"

key-files:
  created:
    - tests/fixtures/feedback_no_dc_blocker.sqns
  modified:
    - crates/sequins-diagnostics/src/diagnostic.rs
    - crates/sequins-diagnostics/src/bag.rs
    - crates/sequins-diagnostics/src/render.rs
    - crates/sequins-diagnostics/src/json.rs
    - crates/sequins-ir/src/validate.rs
    - crates/sequins-ir/src/lib.rs
    - crates/sequins-ir/Cargo.toml
    - crates/sequins-ir/tests/snapshots.rs
    - crates/sequins-cli/src/build.rs

key-decisions:
  - "Phase 1 decision 'Severity::Error only — no warnings tier' overridden per COMP-01 requirement; justified because COMP-01 makes warnings a first-class compiler feature, not a complexity/ambiguity concern"
  - "W0001 is the first warning code; W-prefix distinguishes from E-prefix errors for tooling"
  - "validate_dc_blocker() takes &mut SfgGraph — required for graph mutation (auto-insertion); validates only structurally-valid graphs (runs after error checks)"
  - "path_has_dc_blocker() uses BFS on Signal-edge successors (outgoing) from Feedback node — not predecessors; the DC offset accumulates after the Feedback source writes into the signal chain"
  - "Auto-inserted DcBlocker uses synthesized span (0..0) — no source location exists for compiler-synthesized nodes"
  - "Build pipeline emits W0001 warnings to stderr only in verbose mode; warnings always collected in bag for programmatic access"
  - "sequins-codegen added as dev-dependency to sequins-ir for COMP-01 codegen validation test"

patterns-established:
  - "Validation passes that mutate graph (e.g., auto-insertion) take &mut SfgGraph"
  - "Warning passes run after error passes and after structural validity is confirmed"
  - "W0001 hint explicitly tells user how to suppress the warning (add dc_blocker explicitly)"

requirements-completed: [COMP-01]

# Metrics
duration: 6min
completed: 2026-02-18
---

# Phase 8 Plan 03: COMP-01 DC Blocker Auto-Insertion Summary

**Severity::Warning tier added to diagnostics system; validate_dc_blocker() auto-inserts DcBlocker after feedback paths lacking one and emits W0001 — COMP-01 fully satisfied for feedback paths**

## Performance

- **Duration:** 6 min
- **Started:** 2026-02-18T03:27:04Z
- **Completed:** 2026-02-18T03:33:00Z
- **Tasks:** 2
- **Files modified:** 9

## Accomplishments

- Added Severity::Warning to diagnostics (Phase 1 decision overridden with documented justification per COMP-01)
- DiagnosticBag::warn() emits warnings that don't trigger has_errors() — build continues through warnings
- validate_dc_blocker() auto-inserts DcBlocker{auto_inserted:true} after Feedback paths lacking one
- W0001 warning message + hint tells user what happened and how to suppress it
- Build pipeline: validate_dc_blocker() runs after validate_feedback_loops(), before codegen
- Explicit dc_blocker in source suppresses W0001 (verified with feedback_delay.sqns fixture)
- Phase 9 waveshaper stub in place for future activation

## Task Commits

1. **Task 1: Add Severity::Warning to diagnostics system** - `62bc7be` (feat)
2. **Task 2: validate_dc_blocker() COMP-01 auto-insertion + build pipeline** - `c070333` (feat)

**Plan metadata:** (docs commit below)

## Files Created/Modified

- `crates/sequins-diagnostics/src/diagnostic.rs` - Added Severity::Warning variant + Diagnostic::warning() constructor
- `crates/sequins-diagnostics/src/bag.rs` - Added warn(), has_warnings(), warning_count(); 7 new tests
- `crates/sequins-diagnostics/src/render.rs` - ReportKind::Warning for warning severity; 1 new test
- `crates/sequins-diagnostics/src/json.rs` - warning_count field in DiagnosticsOutput; 2 new tests
- `crates/sequins-ir/src/validate.rs` - validate_dc_blocker() + path_has_dc_blocker() + waveshaper stub
- `crates/sequins-ir/src/lib.rs` - Export validate_dc_blocker
- `crates/sequins-ir/Cargo.toml` - Added sequins-codegen as dev-dependency
- `crates/sequins-ir/tests/snapshots.rs` - 3 new COMP-01 integration tests
- `crates/sequins-cli/src/build.rs` - Integrate validate_feedback_loops + validate_dc_blocker into pipeline
- `tests/fixtures/feedback_no_dc_blocker.sqns` - COMP-01 trigger fixture (feedback without explicit dc_blocker)

## Decisions Made

- Phase 1 "Severity::Error only" decision overridden per COMP-01: warnings are required for COMP-01 and make the compiler more useful without adding ambiguity
- W-prefix warning codes (W0001) kept separate from E-prefix error codes for tooling differentiation
- path_has_dc_blocker() BFS follows outgoing Signal edges (downstream of Feedback node) — correct because DC offset accumulates after the feedback source writes into the signal chain
- validate_dc_blocker() takes &mut SfgGraph (not &SfgGraph) because it may add nodes; only called after structural validation passes confirm the graph is error-free
- Warnings rendered to stderr only in verbose mode in build.rs; always accessible programmatically via bag

## Deviations from Plan

**1. [Rule 2 - Missing Critical] Added sequins-codegen as dev-dependency to sequins-ir**
- **Found during:** Task 2 (COMP-01 codegen validation test)
- **Issue:** Test `test_auto_inserted_dc_blocker_produces_valid_codegen` calls `sequins_codegen::emit_plugin()` but sequins-ir Cargo.toml didn't include sequins-codegen as dev-dependency
- **Fix:** Added `sequins-codegen = { path = "../sequins-codegen" }` to [dev-dependencies]
- **Files modified:** crates/sequins-ir/Cargo.toml
- **Verification:** Test compiles and passes
- **Committed in:** c070333 (Task 2 commit)

**2. [Rule 1 - Bug] emit_plugin() returns String not Result**
- **Found during:** Task 2 (writing codegen test)
- **Issue:** Plan's test template used `.expect()` on emit_plugin() return value but emit_plugin() returns String directly (not Result)
- **Fix:** Removed `.expect()` — assigned return value directly
- **Files modified:** crates/sequins-ir/tests/snapshots.rs
- **Verification:** Compiles and test passes
- **Committed in:** c070333 (Task 2 commit)

---

**Total deviations:** 2 auto-fixed (1 missing dev-dependency, 1 incorrect return type assumption)
**Impact on plan:** Both minor. The core COMP-01 implementation executed exactly as planned.

## Issues Encountered

Pre-existing timing-sensitive snapshot test `test_render_json_snapshot` in sequins-sim fails when elapsed_ms ≥ 1ms (snapshot hardcodes `elapsed_ms: 0`). This is unrelated to Phase 08-03 changes — exists in prior phases. Logged to deferred-items.md.

## Next Phase Readiness

- COMP-01 fully satisfied: W0001 warnings emitted for feedback paths without dc_blocker
- Phase 9 waveshaper stub in validate_dc_blocker() ready for activation
- Diagnostics system now has full warning tier for future use (W-prefix codes)
- Build pipeline: lower → graph_validate → validate_signal_types → validate_feedback_loops → validate_dc_blocker → codegen

---
*Phase: 08-feedback-mechanism*
*Completed: 2026-02-18*
