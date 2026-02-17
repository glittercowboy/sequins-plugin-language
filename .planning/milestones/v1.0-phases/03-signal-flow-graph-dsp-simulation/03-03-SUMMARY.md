---
phase: 03-signal-flow-graph-dsp-simulation
plan: "03"
type: execute
subsystem: sequins-parser, sequins-types, sequins-cli
tags: [dsp, testing, parsing, cli, grammar]
dependency_graph:
  requires: [03-01, 03-02]
  provides: [TOOL-05]
  affects: [sequins-parser, sequins-types, sequins-ir, sequins-cli]
tech_stack:
  added:
    - Token::Float, Token::LBracket, Token::RBracket, Token::Comma, Token::Eq (lexer tokens for test syntax)
    - TestDecl, TestSignal, TestAssertion AST nodes (sequins-parser)
    - TopLevelItem enum wrapping Plugin and Test variants
    - Ast struct with Vec<TopLevelItem> items field
    - sequins test CLI subcommand
    - test_cmd::run_test() — full lex→parse→typecheck→lower→validate→simulate→render pipeline
  patterns:
    - Two-stage parsing: parser_raw() returns span-only RawAssertion variants, parse() converts using src
    - Structural disambiguation: OutputRef tried before Bare assertion (brackets signal output_matches_reference)
    - convert_raw_assertion() validates assertion names by string content, emits E0100 for unknowns
    - TestDecl pass-through: type checker carries tests: Vec<TestDecl> without validating contents
    - Adapter pattern: convert_test_decl() bridges AST TestDecl → sequins_sim TestCase
key_files:
  created:
    - crates/sequins-cli/src/test_cmd.rs
    - crates/sequins-parser/tests/snapshots/snapshots__parse_test_block_impulse.snap
    - crates/sequins-parser/tests/snapshots/snapshots__parse_test_block_silence.snap
    - crates/sequins-parser/tests/snapshots/snapshots__parse_test_block_output_reference.snap
    - crates/sequins-parser/tests/snapshots/snapshots__parse_plugin_with_tests.snap
    - crates/sequins-parser/tests/snapshots/snapshots__parse_no_test_blocks.snap
    - crates/sequins-parser/tests/snapshots/snapshots__parse_signal_nonzero_false.snap
  modified:
    - crates/sequins-lexer/src/token.rs
    - crates/sequins-parser/src/ast.rs
    - crates/sequins-parser/src/parser.rs
    - crates/sequins-parser/src/lib.rs
    - crates/sequins-parser/tests/snapshots.rs
    - crates/sequins-types/src/checker.rs
    - crates/sequins-types/src/lib.rs
    - crates/sequins-cli/Cargo.toml
    - crates/sequins-cli/src/main.rs
    - tests/fixtures/gain.sqns
decisions:
  - "Ast changed from enum Ast { Plugin(PluginDecl) } to struct Ast { items: Vec<TopLevelItem> } — supports one plugin + zero or more test blocks at top level"
  - "Token::Test removed from reserved keyword scanner (E0407) — test blocks are now supported in Phase 3"
  - "TypedAst gains tests: Vec<TestDecl> field — type checker passes test blocks through without validation (sequins-sim handles test correctness)"
  - "Assertion disambiguation by structure: output_matches_reference has '[' after name; signal_nonzero and no_denormals are 'Bare' variants disambiguated by string in convert_raw_assertion()"
  - "Lexer extended with Float, LBracket, RBracket, Comma, Eq tokens — required for output_matches_reference [1.0, 0.0] tolerance 1e-6 syntax"
  - "test_cmd.rs uses sequins-parser directly (not via sequins-types re-export) — sequins-parser added as direct CLI dependency"
  - "0 tests found case: print helpful message and return Ok (not an error)"
metrics:
  duration_seconds: 805
  completed_date: "2026-02-17"
  tasks_completed: 2
  tasks_total: 2
  files_created: 8
  files_modified: 10
---

# Phase 3 Plan 03: Sequins Test CLI and Test Block Grammar Summary

Full `sequins test` experience: test blocks parse inline with plugin declarations, CLI runs DSP simulation against assertions, results reported as text or JSON in under 500ms.

## What Was Built

### Task 1: Test block parsing and AST extension

Extended the Sequins grammar to support `test Name { signal impulse|silence; assert ... }` blocks at the top level alongside `plugin` declarations.

**Lexer additions** (token.rs):
- `Token::Float` — float literals for reference arrays and tolerance (`1.0`, `1e-6`)
- `Token::LBracket`, `Token::RBracket` — square brackets for reference arrays
- `Token::Comma` — separator in reference arrays
- `Token::Eq` — for `signal_nonzero = false` syntax
- `Token::Test` removed from reserved keyword scanner — it's now active syntax

**AST additions** (ast.rs):
- `TestSignal { Impulse, Silence }` — input signal kind
- `TestAssertion { SignalNonzero, NoDenormals, OutputMatchesReference }` — assertion variants
- `TestDecl { name, signal, assertions, span }` — full test declaration
- `TopLevelItem { Plugin(PluginDecl), Test(TestDecl) }` — top-level item enum
- `Ast { items: Vec<TopLevelItem> }` — replaces the old `enum Ast { Plugin(PluginDecl) }`

**Parser extension** (parser.rs):
- Two-stage parse: `parser_raw()` returns `RawItem`/`RawAssertion` carrying spans only; `parse()` converts using src
- `RawAssertion::Output` (output_matches_reference — has `[` after name) and `RawAssertion::Bare` (signal_nonzero / no_denormals — disambiguated by string content in `convert_raw_assertion()`)
- `test_decl` combinator parses `test SNAKE { signal SNAKE assert BARE|OUTPUT* }`
- Top-level grammar accepts 1+ items (at least one plugin or test)

**Type checker updates** (checker.rs):
- Removed `Token::Test => Some(("E0407", ...))` — `test` is no longer reserved
- `check_ast_inner` extracts plugins and tests from `ast.items` separately
- Validates exactly one plugin (E0300 if zero or multiple)
- Passes `TestDecl` items through to `TypedAst.tests` without validation
- `TypedAst` gains `tests: Vec<TestDecl>` field

All 16 parser snapshot tests updated and passing. All 16 type checker snapshot tests updated and passing.

### Task 2: sequins test CLI command

Wired the end-to-end `sequins test` pipeline:

**test_cmd.rs**:
- `run_test(path, json)` — full pipeline from file read to result output
- 0 tests found → print helpful message, return `Ok`
- Errors at any stage (parse, type-check, graph validate) → render diagnostics and return `Err`
- `convert_test_decl()` — bridges `TestDecl` AST → `sequins_sim::TestCase`
- `convert_assertion()` — bridges `TestAssertion` → `sequins_sim::AssertionKind`
- JSON output via `sequins_sim::render_json()`, text via `render_text()`
- Exit code 1 if any tests fail

**gain.sqns fixture updated**:
```
test gain_impulse    { signal impulse;  assert signal_nonzero; assert no_denormals }
test gain_silence    { signal silence;  assert signal_nonzero = false; assert no_denormals }
test gain_reference  { signal impulse;  assert output_matches_reference [1.0, 0.0, 0.0, 0.0] tolerance 1e-6 }
```

**Results**:
- `sequins test gain.sqns` → `3/3 tests passed (0ms)` — exit 0
- `sequins test gain.sqns --json` → valid JSON, all 3 tests passing
- `sequins build gain.sqns` → `✓ Built GainPlugin.vst3 (1.1s)` — test blocks ignored by codegen

## Verification Results

| Check | Result |
|-------|--------|
| `sequins test gain.sqns` | 3/3 tests passed (0ms) |
| `sequins test gain.sqns --json` | valid JSON, total=3, passed=3, failed=0 |
| `sequins build gain.sqns` | GainPlugin.vst3 built (test blocks ignored) |
| `cargo test --workspace` | all test suites pass, 0 failures |
| `cargo clippy --workspace -- -D warnings` | clean |
| Execution time | 0ms (simulation), well under 500ms target |

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Functionality] Added Float, LBracket, RBracket, Comma, Eq tokens to lexer**
- **Found during:** Task 1 parser design
- **Issue:** The plan described `output_matches_reference [1.0, 0.0] tolerance 1e-6` syntax but the lexer had no Float token — "1.0" would lex as `Integer(1) Error(.) Integer(0)` (dot is unrecognized). LBracket, RBracket, Comma, Eq were also missing.
- **Fix:** Added all required tokens to token.rs before implementing the parser
- **Files modified:** crates/sequins-lexer/src/token.rs
- **Commit:** 14a2b70

**2. [Rule 1 - Bug] Changed assertion disambiguation from 3-way to 2-way (Bare + Output)**
- **Found during:** Task 1 testing
- **Issue:** Initial design used three RawAssertion variants (SignalNonzero, NoDenormals, OutputRef). Since all start with SnakeIdent, chumsky's choice() tried SignalNonzero first and consumed "no_denormals" as a bare SignalNonzero, causing convert_raw_assertion() to emit E0100 for "no_denormals".
- **Fix:** Collapsed SignalNonzero and NoDenormals into a single `Bare` variant. convert_raw_assertion() distinguishes them by string content.
- **Files modified:** crates/sequins-parser/src/parser.rs
- **Commit:** 14a2b70

**3. [Rule 2 - Missing Functionality] Added sequins-parser as direct CLI dependency**
- **Found during:** Task 2 implementation
- **Issue:** test_cmd.rs uses TestDecl, TestSignal, TestAssertion types from sequins_parser. sequins-cli only depended on sequins-types which internally uses sequins-parser but doesn't re-export these test types publicly.
- **Fix:** Added `sequins-parser = { path = "../sequins-parser" }` to sequins-cli/Cargo.toml
- **Files modified:** crates/sequins-cli/Cargo.toml
- **Commit:** 006b3a8

## Commits

| Hash | Message |
|------|---------|
| 14a2b70 | feat(03-03): add test block parsing to Sequins grammar |
| 006b3a8 | feat(03-03): wire sequins test CLI command with end-to-end DSP validation |

## Self-Check: PASSED

Files verified on disk:
- FOUND: crates/sequins-cli/src/test_cmd.rs
- FOUND: crates/sequins-parser/src/ast.rs
- FOUND: crates/sequins-parser/src/parser.rs
- FOUND: tests/fixtures/gain.sqns
- FOUND: .planning/phases/03-signal-flow-graph-dsp-simulation/03-03-SUMMARY.md

Commits verified in git log:
- 006b3a8: feat(03-03): wire sequins test CLI command with end-to-end DSP validation
- 14a2b70: feat(03-03): add test block parsing to Sequins grammar
