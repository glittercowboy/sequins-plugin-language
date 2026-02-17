---
phase: 04-dsp-stdlib-reference-plugin
plan: 01
subsystem: parser
tags: [lexer, parser, ast, dsp, grammar, phase4, tokens]
dependency_graph:
  requires: []
  provides:
    - Token::Arrow (->), Token::DotDot (..), Token::Dot, Token::LParen, Token::RParen
    - Token::Process, Token::Params, Token::Let
    - ParamDecl, ParamUnit, ParamsBlock AST types
    - DspNode, ChainExpr, ProcessBlock, ProcessStatement AST types
    - FilterMode, Waveform, LetBinding AST types
    - params_block() and process_block() parser combinators
    - chain_expr() and dsp_node() parser combinators
  affects:
    - crates/sequins-types (checker updated for new TopLevelItem variants)
    - 04-02-PLAN.md (type checker for param/process)
    - 04-03-PLAN.md (IR/codegen consuming new AST nodes)
tech_stack:
  added: []
  patterns:
    - Two-stage parse with raw span types (existing pattern extended)
    - RawDspNode/RawChainExpr raw intermediate types for Phase 4 grammar
key_files:
  created: []
  modified:
    - crates/sequins-lexer/src/token.rs
    - crates/sequins-lexer/tests/snapshots.rs
    - crates/sequins-parser/src/ast.rs
    - crates/sequins-parser/src/lib.rs
    - crates/sequins-parser/src/parser.rs
    - crates/sequins-parser/tests/snapshots.rs
    - crates/sequins-types/src/checker.rs
decisions:
  - Float regex changed from `[0-9]+\.[0-9]*` to `[0-9]+\.[0-9]+` — trailing dot floats not valid; required to prevent `20.` consuming the first `.` of `..` in range syntax `[20..20000]`
  - DspNode::LiteralFloat added as deviation (Rule 2) — named arg values like `q: 0.7` require a numeric literal DspNode variant; plan's DspNode list had no literal representation
  - gain_call parser matches any SnakeIdent+(float) structurally — type checker (Plan 04-02) validates the ident is "gain"
  - Params/Process TopLevelItem variants pass through type checker (checker.rs) without type-checking — Phase 4 type checker is Plan 04-02
  - DotDot token (`..`) added to lexer instead of two consecutive Dot tokens — simpler parser, no ambiguity
metrics:
  duration_minutes: 10
  completed_date: "2026-02-17"
  tasks_completed: 2
  files_modified: 14
---

# Phase 04 Plan 01: Lexer and Parser Extension for Phase 4 Grammar — Summary

Extended the Sequins lexer and parser with Phase 4 grammar: `->` routing operator, parameter declarations (`param freq: Hz = 440 [20..20000]`), process blocks (`process { input -> filter lp(...) -> output }`), and all DSP primitive call syntax.

## Tasks Completed

| Task | Name | Commit | Key Files |
|------|------|--------|-----------|
| 1 | Extend lexer with Arrow token and activate reserved keywords | 4a7d5fd | token.rs, lexer snapshots (8 new) |
| 2 | Add Phase 4 AST types and extend parser for params + process blocks | addc9fe | ast.rs, parser.rs, parser snapshots (8 new) |

## What Was Built

### Lexer Extensions (Task 1)

New token variants in `token.rs`:
- `Token::Arrow` — `->` signal routing operator
- `Token::DotDot` — `..` range separator in `[20..20000]`
- `Token::Dot` — `.` for channel access `input.left`
- `Token::LParen` / `Token::RParen` — DSP primitive argument delimiters
- `Token::Process` — `process` block keyword
- `Token::Params` — `params` block keyword
- `Token::Let` — `let` binding keyword

Also: moved `param/filter/delay/osc/env` from "Reserved" to "Active Phase 4" section. Updated `token_display()` to remove "(reserved)" suffix from active keywords.

Float regex changed from `[0-9]+\.[0-9]*` to `[0-9]+\.[0-9]+` to prevent `20.` consuming the first dot in `..`.

### AST Extensions (Task 2)

New types in `ast.rs`:
- `ParamUnit` (Hz, Db, Ms, Linear)
- `ParamDecl` with name, unit, default, range_min, range_max, display_override
- `ParamsBlock` containing Vec<ParamDecl>
- `FilterMode` (Lp, Hp, Bp, Notch)
- `Waveform` (Sine, Saw, Square, Triangle)
- `DspNode` enum (Gain, FilterCall, DelayCall, OscCall, AdsrCall, InputRef, OutputRef, ParamRef, LiteralFloat)
- `ChainExpr` containing Vec<DspNode>
- `LetBinding` for named bus bindings
- `ProcessBlock` and `ProcessStatement`
- Added `Params(ParamsBlock)` and `Process(ProcessBlock)` to `TopLevelItem`

### Parser Extensions (Task 2)

New combinators in `parser.rs`:
- `param_decl()` — parses `param name ["Display"]? : Unit? = default [min..max]`
- `params_block()` — `params { param_decl+ }`
- `dsp_node()` — choice of all DSP node types
- `chain_expr()` — `dsp_node (-> dsp_node)*`
- `let_binding()` — `let name = chain_expr`
- `process_block()` — `process { (let_binding | chain_expr)+ }`
- `named_args()` — `(key: value, ...)`

Also: updated `sequins-types/src/checker.rs` to handle `TopLevelItem::Params | TopLevelItem::Process` with passthrough (type-checking these in Plan 04-02).

## Verification

```
cargo test -p sequins-lexer && cargo test -p sequins-parser
```

- 21 lexer tests pass (13 existing + 8 new Phase 4 token tests)
- 24 parser tests pass (16 existing + 8 new Phase 4 grammar tests)
- Full workspace builds and tests pass (77 total tests, 0 failures)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical Functionality] Added DspNode::LiteralFloat variant**
- **Found during:** Task 2 implementation
- **Issue:** Named argument values like `q: 0.7` in `filter lp(freq: cutoff, q: 0.7)` require a DspNode variant for numeric literals. The plan's DspNode list specified Gain, FilterCall, DelayCall, OscCall, AdsrCall, InputRef, OutputRef, ParamRef — no numeric literal variant.
- **Fix:** Added `DspNode::LiteralFloat { value: f32, span: SimpleSpan }` to handle float literals in argument position and simple chain expressions.
- **Files modified:** `crates/sequins-parser/src/ast.rs`
- **Commit:** addc9fe

**2. [Rule 1 - Bug] Fixed Float regex to prevent DotDot ambiguity**
- **Found during:** Task 1 — test_dotdot_in_range produced Float(20.) + Dot instead of Integer(20) + DotDot
- **Issue:** The Float regex `[0-9]+\.[0-9]*` (zero or more digits after dot) matched `20.` as a float literal, consuming the first `.` of `..` in range syntax `[20..20000]`.
- **Fix:** Changed regex to `[0-9]+\.[0-9]+` (one or more digits after dot). Trailing-dot floats like `20.` are invalid in Sequins; use `20.0`.
- **Files modified:** `crates/sequins-lexer/src/token.rs`
- **Commit:** 4a7d5fd

**3. [Rule 3 - Blocking] Fixed non-exhaustive match in sequins-types checker**
- **Found during:** Task 2 — workspace build failed with E0004 after adding new TopLevelItem variants
- **Issue:** `sequins-types/src/checker.rs` had a non-exhaustive match on `TopLevelItem` variants.
- **Fix:** Added `TopLevelItem::Params(_) | TopLevelItem::Process(_) => {}` passthrough arm. Type-checking of params/process is deferred to Plan 04-02.
- **Files modified:** `crates/sequins-types/src/checker.rs`, `crates/sequins-types/tests/snapshots/`
- **Commit:** addc9fe

## Self-Check: PASSED

| Check | Result |
|-------|--------|
| `crates/sequins-lexer/src/token.rs` exists | FOUND |
| `Arrow` variant in token.rs | FOUND |
| `crates/sequins-parser/src/ast.rs` exists | FOUND |
| `ParamDecl` in ast.rs | FOUND |
| `crates/sequins-parser/src/parser.rs` exists | FOUND |
| `process_block` in parser.rs | FOUND |
| Commit 4a7d5fd (Task 1) | FOUND |
| Commit addc9fe (Task 2) | FOUND |
| cargo test -p sequins-lexer (21 tests) | PASS |
| cargo test -p sequins-parser (24 tests) | PASS |
| cargo test --workspace (0 failures) | PASS |
