---
phase: 04-dsp-stdlib-reference-plugin
plan: 02
subsystem: compiler
tags: [type-checker, ir, ast, sfg, dsp, params, process-block, lower, petgraph]

dependency_graph:
  requires:
    - phase: 04-01
      provides: "ParamDecl, ParamsBlock, ProcessBlock, DspNode, ChainExpr AST types; Arrow/params/process tokens"
    - phase: 03-signal-flow-graph-dsp-simulation
      provides: "SfgGraph, SfgNode, lower(), graph_validate(), schedule_nodes() foundation"
  provides:
    - TypedAst extended with params: Vec<ParamDecl> and process: Option<ProcessBlock>
    - param/filter/delay/osc/env/route removed from reserved keyword scan (E0400-E0405 gone)
    - validate_param_decls() with E0310/E0311/E0312 error codes
    - SfgNode::Input, Filter, Delay, Oscillator, Envelope variants
    - IrParamDecl struct with display_name derivation
    - SfgGraph.param_decls field for codegen/sim access
    - lower() handles process blocks and synthesizes gain-only path (backward compat)
    - derive_display_name() utility (snake_case → Title Case)
  affects:
    - 04-03-PLAN.md (codegen consuming TypedAst.params, SfgGraph.param_decls, SfgNode variants)
    - sequins-sim (passthrough stubs for Phase 4 SfgNode variants — full impl in 04-03)

tech-stack:
  added:
    - sequins-parser added as direct dependency of sequins-ir (for ParamUnit re-export in IrParamDecl)
  patterns:
    - Two-case lower() dispatch: process block present vs. absent (backward compat gate)
    - let binding map HashMap<String, NodeIndex> for named signal bus resolution in process blocks
    - derive_display_name() utility: snake_case.split('_').map(capitalize).join(' ')
    - IrParamDecl wraps ParamUnit by clone (re-uses parser type, avoids drift)
    - Phase 4 SfgNode variants added with passthrough arms in sequins-sim (full impl deferred to 04-03)

key-files:
  created: []
  modified:
    - crates/sequins-types/src/checker.rs
    - crates/sequins-types/tests/snapshots.rs
    - crates/sequins-types/tests/snapshots/ (4 new + 3 updated + 1 deleted)
    - crates/sequins-ir/Cargo.toml
    - crates/sequins-ir/src/node.rs
    - crates/sequins-ir/src/lower.rs
    - crates/sequins-ir/src/graph.rs
    - crates/sequins-ir/src/lib.rs
    - crates/sequins-ir/src/validate.rs
    - crates/sequins-sim/src/interpreter.rs

key-decisions:
  - "E0400-E0405 reserved keyword scan removed — param/filter/delay/osc/env/route are now active Phase 4 keywords; only Token::Import (E0406) remains reserved"
  - "TypedAst extended with params and process fields — backward compat: empty params vec and None process for existing .sqns files"
  - "validate_param_decls() checks range validity before default validity — E0311 (inverted range) checked first so E0310 (default out of range) is not emitted on already-malformed ranges"
  - "IrParamDecl.unit: sequins_parser::ParamUnit — direct re-use of parser type avoids duplication; sequins-ir adds sequins-parser as direct dep"
  - "lower() two-case dispatch: process block present uses lower_with_process(), absent uses lower_gain_only() — clean separation, no mixed logic"
  - "let bindings in process blocks = HashMap<String, NodeIndex> alias — no new SFG node added; let is purely a name handle for an existing node index"
  - "Phase 4 SfgNode variants in sequins-sim interpreter: passthrough arms added (matching existing gain-only path) — full fundsp mapping deferred to 04-03"
  - "Synthetic placeholder GainNode added to process-block graphs — satisfies SfgGraph.gain_idx field which sequins-codegen depends on; real codegen extension in 04-03"

requirements-completed: [LANG-03, LANG-04]

duration: 20min
completed: "2026-02-17"
---

# Phase 04 Plan 02: Type Checker Extension and SFG IR for DSP Primitives — Summary

**Reserved keyword errors E0400-E0405 removed, TypedAst extended with params/process, SfgNode gains Filter/Delay/Oscillator/Envelope/Input variants, lower() builds DAGs from process blocks with param metadata**

## Performance

- **Duration:** ~20 min
- **Started:** 2026-02-17T20:12:00Z
- **Completed:** 2026-02-17T20:32:09Z
- **Tasks:** 2
- **Files modified:** 13

## Accomplishments

- Type checker now accepts Phase 4 syntax: param/filter/delay/osc/env keywords no longer produce E0400-E0404 reserved errors
- TypedAst extended with `params: Vec<ParamDecl>` and `process: Option<ProcessBlock>` for downstream consumption
- Param validation: E0310 (default out of range), E0311 (inverted range), E0312 (duplicate name) with actionable error messages
- SfgNode extended with Input, Filter, Delay, Oscillator, Envelope variants; IrParamDecl added for codegen metadata
- lower() handles process blocks — walks ChainExpr statements to build DAG with directed edges; backward compat maintained for files without process blocks
- 27 tests pass across sequins-types (22) and sequins-ir (13) with zero failures in full workspace

## Task Commits

Each task was committed atomically:

1. **Task 1: Update type checker** - `b111a7b` (feat)
2. **Task 2: Extend SfgNode and lower()** - `899207f` (feat)

## Files Created/Modified

- `crates/sequins-types/src/checker.rs` — E0400-E0405 removed, TypedAst extended, validate_param_decls() added
- `crates/sequins-types/tests/snapshots.rs` — 7 new tests (param validation, Phase 4 keyword acceptance)
- `crates/sequins-types/tests/snapshots/` — 4 new snapshots, 3 updated, 1 deleted (E0400 obsolete)
- `crates/sequins-ir/src/node.rs` — SfgNode::Input/Filter/Delay/Oscillator/Envelope; IrParamDecl, FilterMode, Waveform, node structs
- `crates/sequins-ir/src/lower.rs` — Rewritten: lower_gain_only() + lower_with_process(), lower_chain_expr(), lower_param_decl(), derive_display_name()
- `crates/sequins-ir/src/graph.rs` — SfgGraph.param_decls field added
- `crates/sequins-ir/src/lib.rs` — New exports: IrParamDecl, FilterMode, Waveform, node structs, derive_display_name
- `crates/sequins-ir/src/validate.rs` — SfgGraph constructor updated with param_decls field
- `crates/sequins-ir/Cargo.toml` — sequins-parser added as direct dependency
- `crates/sequins-sim/src/interpreter.rs` — Passthrough arms for Phase 4 SfgNode variants

## Decisions Made

- E0400-E0405 reserved errors fully removed — only E0406 (import) remains reserved
- IrParamDecl.unit re-uses `sequins_parser::ParamUnit` directly to avoid type duplication
- lower() dispatch: process block present → full DAG build; absent → gain-only backward compat
- Synthetic placeholder GainNode in process-block graphs to satisfy existing SfgGraph.gain_idx API contract
- Phase 4 simulator stubs deferred to 04-03 (full fundsp mapping for Filter/Delay/Oscillator/Envelope)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Fixed non-exhaustive match on SfgNode in sequins-sim interpreter**
- **Found during:** Task 2 (workspace cargo test after adding new SfgNode variants)
- **Issue:** The interpreter's match on `SfgNode` variants became non-exhaustive when Input/Filter/Delay/Oscillator/Envelope were added to the enum — E0004 compilation error
- **Fix:** Added passthrough arms for all Phase 4 variants. Full fundsp simulation mapping is deferred to Plan 04-03.
- **Files modified:** `crates/sequins-sim/src/interpreter.rs`
- **Verification:** `cargo test --workspace` passes (117 total tests, 0 failures)
- **Committed in:** 899207f (Task 2 commit)

**2. [Rule 3 - Blocking] Added sequins-parser as direct dep to sequins-ir**
- **Found during:** Task 2 — `IrParamDecl.unit: ParamUnit` requires direct import of `sequins_parser`
- **Issue:** sequins-ir Cargo.toml did not list sequins-parser as a direct dependency; `use sequins_parser::ParamUnit` failed
- **Fix:** Added `sequins-parser = { path = "../sequins-parser" }` to sequins-ir Cargo.toml
- **Files modified:** `crates/sequins-ir/Cargo.toml`, `Cargo.lock`
- **Verification:** Build succeeds, no import errors
- **Committed in:** 899207f (Task 2 commit)

**3. [Rule 3 - Blocking] Fixed validate.rs SfgGraph constructor for new param_decls field**
- **Found during:** Task 2 — validate.rs test constructs SfgGraph manually
- **Issue:** E0063 missing field `param_decls` in the test's SfgGraph literal after adding the new field
- **Fix:** Added `param_decls: vec![]` to the test constructor
- **Files modified:** `crates/sequins-ir/src/validate.rs`
- **Verification:** cargo test -p sequins-ir passes
- **Committed in:** 899207f (Task 2 commit)

---

**Total deviations:** 3 auto-fixed (all Rule 3 — blocking issues from new SfgNode variants and struct field additions)
**Impact on plan:** All auto-fixes are direct consequences of the planned changes. No scope creep.

## Issues Encountered

None beyond the auto-fixed blocking issues above.

## User Setup Required

None — no external service configuration required.

## Next Phase Readiness

- Plan 04-03 (codegen + sim extension) has everything it needs: TypedAst with params/process, SfgGraph with param_decls, full SfgNode variant set
- The synthetic GainNode placeholder in process-block graphs is a temporary scaffold; 04-03 will extend codegen to emit real param FloatParam declarations from param_decls
- Phase 4 SfgNode variants in sequins-sim have passthrough stubs — 04-03 completes the fundsp AudioUnit mapping

## Self-Check: PASSED

| Check | Result |
|-------|--------|
| `crates/sequins-types/src/checker.rs` exists | FOUND |
| `validate_param_decls` in checker.rs | FOUND |
| `crates/sequins-ir/src/node.rs` exists | FOUND |
| `SfgNode::Filter` in node.rs | FOUND |
| `IrParamDecl` in node.rs | FOUND |
| `crates/sequins-ir/src/lower.rs` exists | FOUND |
| `lower_with_process` in lower.rs | FOUND |
| `derive_display_name` in lower.rs | FOUND |
| `crates/sequins-ir/src/graph.rs` exists | FOUND |
| `param_decls` in graph.rs | FOUND |
| `04-02-SUMMARY.md` exists | FOUND |
| Commit b111a7b (Task 1) | FOUND |
| Commit 899207f (Task 2) | FOUND |
| cargo test -p sequins-types (22 tests) | PASS |
| cargo test -p sequins-ir (13 tests) | PASS |
| cargo test --workspace (0 failures) | PASS |

---
*Phase: 04-dsp-stdlib-reference-plugin*
*Completed: 2026-02-17*
