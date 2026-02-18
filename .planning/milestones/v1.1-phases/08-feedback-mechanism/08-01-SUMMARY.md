---
phase: 08-feedback-mechanism
plan: 01
subsystem: ir
tags: [petgraph, EdgeKind, feedback, toposort, validation, E0321]

# Dependency graph
requires:
  - phase: 07-parallel-routing-and-signal-math
    provides: StableDiGraph<SfgNode, ()> with schedule/predecessors/schedule_connected_with_idx API
provides:
  - EdgeKind enum (Signal | Feedback) as StableDiGraph edge type
  - FeedbackNode and DcBlocker SfgNode variants
  - schedule() and predecessors() using signal-edge-only EdgeFiltered views
  - feedback_predecessors() API for feedback path traversal
  - validate_feedback_loops() emitting E0321 for algebraic loops (ROUTE-06)
  - graph_validate() allows feedback-edge-only cycles (no false E0500)
affects:
  - 08-02-PLAN (feedback codegen needs EdgeKind and FeedbackNode)
  - 08-03-PLAN (DcBlocker codegen needs DcBlocker variant)
  - sequins-codegen emit.rs (placeholder arms for Feedback/DcBlocker)
  - sequins-sim interpreter.rs (placeholder arms for Feedback/DcBlocker)

# Tech tracking
tech-stack:
  added: []
  patterns:
    - EdgeKind enum as petgraph edge weight to distinguish Signal vs Feedback edges
    - EdgeFiltered adapter for signal-only toposort (schedule() and graph_validate())
    - feedback_predecessors() parallel to predecessors() for Feedback-edge traversal
    - BFS path_contains_delay() for algebraic loop detection in validate_feedback_loops()

key-files:
  created: []
  modified:
    - crates/sequins-ir/src/graph.rs
    - crates/sequins-ir/src/node.rs
    - crates/sequins-ir/src/lower.rs
    - crates/sequins-ir/src/validate.rs
    - crates/sequins-ir/src/lib.rs
    - crates/sequins-codegen/src/emit.rs
    - crates/sequins-sim/src/interpreter.rs

key-decisions:
  - "EdgeKind enum lives in graph.rs (not node.rs) — it describes edge metadata, not node metadata"
  - "schedule() and graph_validate() use EdgeFiltered::from_fn to exclude Feedback edges from toposort — feedback-edge-only cycles are valid (ROUTE-05)"
  - "predecessors() filters to Signal edges only — feedback_predecessors() is a new parallel method for Feedback edges"
  - "FeedbackNode and DcBlocker match arms in emit.rs/interpreter.rs panic with 'not yet implemented' — real codegen in Plans 08-02/08-03"
  - "TDD tests for validate_feedback_loops() placed in validate.rs unit tests (not snapshots.rs) — require pub(crate) dag access to construct feedback graphs with EdgeKind::Feedback edges"
  - "path_contains_delay() uses BFS via Signal-edge predecessors from feedback source — only needs to find IF a Delay exists, not reconstruct the full path"

patterns-established:
  - "EdgeKind::Signal for all new dag.add_edge() calls in lower.rs — EdgeKind::Feedback reserved for feedback parser work in Plan 08-02"
  - "EdgeFiltered pattern for subsetting petgraph graphs by edge weight — reusable for any future edge-type filtering"

requirements-completed: [ROUTE-06]

# Metrics
duration: 8min
completed: 2026-02-18
---

# Phase 08 Plan 01: Feedback Mechanism Foundation Summary

**EdgeKind(Signal|Feedback) on StableDiGraph + FeedbackNode/DcBlocker variants + validate_feedback_loops() E0321 algebraic loop detection satisfying ROUTE-06**

## Performance

- **Duration:** ~8 min
- **Started:** 2026-02-18T02:57:38Z
- **Completed:** 2026-02-18T03:05:04Z
- **Tasks:** 2
- **Files modified:** 7

## Accomplishments
- Changed StableDiGraph edge type from `()` to `EdgeKind` — zero behavioral change for all existing tests
- Updated schedule(), predecessors(), and graph_validate() to use EdgeFiltered signal-only views
- Added feedback_predecessors() API for Feedback-edge predecessor traversal
- Added FeedbackNode struct and DcBlocker SfgNode variant with placeholder codegen/sim arms
- Implemented validate_feedback_loops() with E0321 for feedback cycles lacking a Delay node
- All 157 existing workspace tests pass unchanged after the blast-radius EdgeKind migration

## Task Commits

Each task was committed atomically:

1. **Task 1: EdgeKind enum + SfgNode variants + mechanical add_edge migration** - `2cba499` (feat)
2. **Task 2: validate_feedback_loops() — E0321 algebraic loop detection (TDD)** - `109cb59` (feat)

## Files Created/Modified
- `crates/sequins-ir/src/graph.rs` - Added EdgeKind enum; changed dag type; updated schedule/predecessors; added feedback_predecessors
- `crates/sequins-ir/src/node.rs` - Added FeedbackNode struct and Feedback/DcBlocker SfgNode variants with label/span support
- `crates/sequins-ir/src/lower.rs` - Mechanical migration: all dag.add_edge(a, b, ()) → EdgeKind::Signal
- `crates/sequins-ir/src/validate.rs` - Updated graph_validate/dfs_cycle to signal-only; added validate_feedback_loops + path_contains_delay + 3 TDD tests
- `crates/sequins-ir/src/lib.rs` - Added EdgeKind, FeedbackNode, validate_feedback_loops to public exports
- `crates/sequins-codegen/src/emit.rs` - Added panic placeholder arms for Feedback/DcBlocker in emit_process_from_sfg
- `crates/sequins-sim/src/interpreter.rs` - Added panic placeholder arms for Feedback/DcBlocker in process_node

## Decisions Made
- EdgeKind lives in graph.rs alongside SfgGraph — co-location with the struct that uses it
- predecessors() filters to Signal only (existing callers get unchanged behavior); feedback_predecessors() is additive
- TDD tests in validate.rs not snapshots.rs — required pub(crate) dag access to build feedback graphs

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
- FeedbackNode needed #[derive(Debug, Clone)] — caught by cargo check immediately, added as Rule 1 fix

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plan 08-01 foundation is complete. Plan 08-02 can now add feedback DSL syntax, FeedbackNode lowering, and codegen/sim implementation.
- The EdgeKind::Feedback edge type is available for lower.rs in Plan 08-02 to create feedback back-edges
- validate_feedback_loops() is exported and ready for CLI pipeline integration in Plan 08-02
- Placeholder panic arms ensure non-exhaustive match safety until Plans 08-02/08-03 fill them in

---
*Phase: 08-feedback-mechanism*
*Completed: 2026-02-18*
