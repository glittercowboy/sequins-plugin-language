---
phase: 07-parallel-routing-and-signal-math
plan: 02
subsystem: compiler
tags: [rust, chumsky, petgraph, ast, ir, dsp, signal-math, parallel-routing]

# Dependency graph
requires:
  - phase: 06-ir-foundation-codegen-refactor
    provides: named-bus codegen model and schedule_connected_nodes_indexed()
provides:
  - DspNode::MixCall, AddCall, MultiplyCall, SplitBlock AST variants with parser support
  - SfgNode::Mix, Add, Multiply IR variants with multi-predecessor DAG lowering
  - node_to_position() and schedule_connected_with_idx() graph methods for codegen
affects:
  - 07-03 (codegen for mix/add/multiply uses these IR variants and graph methods)
  - 07-04 (type checker may validate signal math function args)

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "FnCall3/FnCall2 generic parser pattern — disambiguate by function name span in convert stage"
    - "SplitBlock desugaring at convert_raw_process_block() — hoist to enclosing process block"
    - "Multi-predecessor DAG edges with `continue` to skip automatic chain prev→this edge"
    - "modulator_is_binding check before node creation to avoid borrow-after-move on DspNode fields"

key-files:
  created:
    - crates/sequins-parser/tests/snapshots/snapshots__parse_mix_call.snap
    - crates/sequins-parser/tests/snapshots/snapshots__parse_add_call.snap
    - crates/sequins-parser/tests/snapshots/snapshots__parse_multiply_call.snap
    - crates/sequins-parser/tests/snapshots/snapshots__parse_split_block_desugars_to_let_bindings.snap
    - crates/sequins-parser/tests/snapshots/snapshots__existing_parsers_unaffected_by_signal_math.snap
  modified:
    - crates/sequins-parser/src/ast.rs
    - crates/sequins-parser/src/parser.rs
    - crates/sequins-parser/tests/snapshots.rs
    - crates/sequins-ir/src/node.rs
    - crates/sequins-ir/src/lower.rs
    - crates/sequins-ir/src/graph.rs
    - crates/sequins-codegen/src/emit.rs
    - crates/sequins-sim/src/interpreter.rs

key-decisions:
  - "FnCall3/FnCall2 generic raw parser + span-based disambiguation in convert_raw_dsp_node() — avoids duplicating all DSP parsers for each function name"
  - "SplitBlock desugars at convert_raw_process_block() level (not inside chain) — enables emitting multiple ProcessStatement::Let from a single statement position"
  - "split_block parser uses recursive() inner chain — avoids forward-reference to outer chain_expr while still handling full filter/gain/delay/osc syntax inside split blocks"
  - "Mix/Add/Multiply use `continue` in lower_chain_expr() — skips automatic prev→this chain edge; predecessors come from named bindings only"
  - "MultiplyCall: modulator_is_binding checked before SfgNode creation — avoids borrow-after-move on modulator String field moved into the node"
  - "Phase 7 codegen/sim stubs: placeholder pass-through arms for Mix/Add/Multiply — Plan 07-03 implements real codegen; keeps workspace compiling cleanly"

patterns-established:
  - "Multi-predecessor nodes skip chain edge via `continue` after pushing their index"
  - "node_to_position() and schedule_connected_with_idx() are paired — codegen uses both for predecessor lookups and indexed traversal"

requirements-completed:
  - ROUTE-01
  - ROUTE-02
  - ROUTE-03

# Metrics
duration: 11min
completed: 2026-02-18
---

# Phase 07 Plan 02: Signal Math AST and IR Summary

**Parser and IR support for mix()/add()/multiply() signal math functions with multi-predecessor DAG edges and split{} block desugaring**

## Performance

- **Duration:** 11 min
- **Started:** 2026-02-18T00:44:35Z
- **Completed:** 2026-02-18T00:55:42Z
- **Tasks:** 2
- **Files modified:** 8 (5 parser, 3 IR/codegen/sim)

## Accomplishments
- Parser: `mix(dry, wet, amount)`, `add(a, b)`, `multiply(signal, mod)` parse correctly into DspNode::MixCall, AddCall, MultiplyCall with TDD tests
- Parser: `split { let dry = ...; let wet = ...; }` desugars into let bindings at the process block level
- IR: SfgNode::Mix, Add, Multiply with multi-predecessor DAG edges from named bindings
- IR: `node_to_position()` and `schedule_connected_with_idx()` graph methods for Plan 07-03 codegen
- No regressions: all 29 parser tests and 14 IR tests pass; full workspace clean

## Task Commits

1. **Task 1: AST and parser for MixCall/AddCall/MultiplyCall/SplitBlock** - `cb80752` (feat)
2. **Task 2: SfgNode::Mix/Add/Multiply + IR lowering + graph methods** - `cb293a5` (feat)

## Files Created/Modified
- `crates/sequins-parser/src/ast.rs` — Added DspNode::MixCall, AddCall, MultiplyCall, SplitBlock variants
- `crates/sequins-parser/src/parser.rs` — Added FnCall3/FnCall2/SplitBlock raw parsers and convert_raw_process_block()
- `crates/sequins-parser/tests/snapshots.rs` — Added 5 new parser tests (25-29)
- `crates/sequins-ir/src/node.rs` — Added SfgNode::Mix, Add, Multiply variants with label()/span() arms
- `crates/sequins-ir/src/lower.rs` — Added lowering for MixCall/AddCall/MultiplyCall with multi-predecessor edges; 4 new TDD tests
- `crates/sequins-ir/src/graph.rs` — Added node_to_position() and schedule_connected_with_idx() methods
- `crates/sequins-codegen/src/emit.rs` — Placeholder match arms for Mix/Add/Multiply (Plan 07-03)
- `crates/sequins-sim/src/interpreter.rs` — Placeholder match arms for Mix/Add/Multiply (Plan 07-03)

## Decisions Made
- FnCall3/FnCall2 generic parser pattern: parse any `ident(ident, ident [, ident])` structurally, then check function name in convert stage. Avoids duplicating all DSP parsers per signal math function.
- SplitBlock desugaring at `convert_raw_process_block()`: needed because SplitBlock hoist requires emitting multiple `ProcessStatement::Let` items from a single statement position — impossible to handle inside `convert_raw_dsp_node()` which returns a single DspNode.
- `split_block` parser uses inline `recursive()` inner chain — breaks forward-reference dependency on outer `chain_expr` while still supporting full DSP syntax (filter/gain/delay/osc) inside split blocks.
- Mix/Add/Multiply use `continue` after pushing index: skips the automatic `dag.add_edge(prev_idx, idx, ())` chain connection; predecessors come from named bindings only.
- `modulator_is_binding` computed before `SfgNode::Multiply` creation: avoids borrow-after-move on the `modulator` String field which is moved into the node.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Added placeholder match arms in sequins-codegen and sequins-sim**
- **Found during:** Task 2 (IR lowering implementation)
- **Issue:** Adding SfgNode::Mix/Add/Multiply to the enum caused non-exhaustive match errors in emit.rs (line 696) and interpreter.rs (line 255). These matches must be exhaustive at compile time.
- **Fix:** Added `SfgNode::Mix { .. } | SfgNode::Add { .. } | SfgNode::Multiply { .. }` arms with TODO comments pointing to Plan 07-03. Emits `0.0f32` placeholder buses in codegen; pass-through in sim.
- **Files modified:** `crates/sequins-codegen/src/emit.rs`, `crates/sequins-sim/src/interpreter.rs`
- **Verification:** `cargo test --workspace` passes; `cargo clippy --workspace -- -D warnings` clean.
- **Committed in:** `cb293a5` (Task 2 commit)

---

**Total deviations:** 1 auto-fixed (Rule 2 — missing critical compilation requirement)
**Impact on plan:** Fix was necessary for workspace compilation. No scope creep — stubs are explicitly marked TODO(07-03).

## Issues Encountered
None — plan executed cleanly once the compilation stubs were added.

## Next Phase Readiness
- Plan 07-03 (Codegen for signal math) can now match on SfgNode::Mix/Add/Multiply and use `node_to_position()` + `schedule_connected_with_idx()` for predecessor lookups
- Plan 07-04 (Type checker validation for signal math) can validate that mix/add/multiply reference declared let bindings

---
*Phase: 07-parallel-routing-and-signal-math*
*Completed: 2026-02-18*

## Self-Check: PASSED

All key files found. All commits verified. No missing artifacts.
