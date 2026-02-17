---
phase: 01-compiler-frontend
plan: "02"
subsystem: compiler
tags: [rust, logos, chumsky, insta, tdd, lexer, tokenizer]

requires:
  - phase: 01-01
    provides: "Cargo workspace with sequins-lexer skeleton, logos + chumsky + insta in workspace deps"

provides:
  - Token enum with #[derive(Logos)] covering all Phase 1 syntax and 8 reserved keywords
  - Newline produced as Token::Newline (significant, not skipped) — statement terminator semantics
  - Line comments skipped at logos level via #[logos(skip)] — no Comment token emitted
  - lex() function bridging logos output to chumsky 0.12 ValueInput via Stream::from_iter
  - lex_vec() helper returning Vec<(Token, SimpleSpan)> for test assertions
  - 13 insta snapshot tests covering all Phase 1 token behaviors

affects:
  - 01-03 (sequins-parser — imports Token, calls lex(), uses Newline as statement terminator)
  - 01-04 (sequins-types — imports Token for reserved keyword checking)

tech-stack:
  added:
    - logos 0.16 with allow_greedy skip for // comments
  patterns:
    - lex() returns impl ValueInput<'_, Token = Token, Span = SimpleSpan> — avoids concrete type alias complexity
    - lex_vec() as test-only counterpart to lex() — collects stream into Vec for snapshot assertions
    - INSTA_UPDATE=always for accepting initial snapshots (cargo-insta CLI not required)
    - .snap.new files excluded via .gitignore — only committed .snap files are regression anchors

key-files:
  created:
    - crates/sequins-lexer/src/token.rs (Token enum with logos DFA — all Phase 1 tokens)
    - crates/sequins-lexer/src/lexer.rs (lex() and lex_vec() functions)
    - crates/sequins-lexer/tests/snapshots.rs (13 snapshot tests)
    - crates/sequins-lexer/tests/snapshots/ (13 .snap files locking token output)
    - .gitignore (workspace .gitignore: /target/, **/*.snap.new)
  modified:
    - crates/sequins-lexer/src/lib.rs (re-exports Token, lex, lex_vec)

key-decisions:
  - "lex() returns impl ValueInput not a concrete TokenStream type alias — Stream::from_iter().map() returns MappedInput, not Stream; using impl trait avoids the type mismatch"
  - "Line comments skipped via #[logos(skip(r\"//[^\\n]*\", allow_greedy = true))] — logos 0.16 requires allow_greedy for [^\\n]* patterns in skip rules"
  - "lex_vec() separate from lex() — snapshot tests need Vec<(Token, SimpleSpan)>, production parsers need impl ValueInput; two functions with clear intent"
  - ".gitignore added at workspace root — .snap.new ephemeral review files should not be committed"

patterns-established:
  - "Token enum: literals before regex — logos priority handles keyword-before-identifier disambiguation automatically"
  - "logos → chumsky bridge: Stream::from_iter(iter).map(eoi, f) → impl ValueInput — official pattern from chumsky/examples/logos.rs"
  - "Snapshot tests with INSTA_UPDATE=always for initial acceptance; subsequent runs compare against locked .snap files"

requirements-completed:
  - LANG-01
  - LANG-02
  - LANG-05
  - LANG-06
  - TOOL-02

duration: 3min
completed: 2026-02-17
---

# Phase 1 Plan 02: Sequins Lexer Summary

**logos-derived Token enum with newline-as-statement-terminator semantics, 8 reserved keywords, and logos-to-chumsky-0.12 bridge via Stream::from_iter, locked by 13 insta snapshot tests**

## Performance

- **Duration:** 3 min
- **Started:** 2026-02-17T15:23:36Z
- **Completed:** 2026-02-17T15:26:41Z
- **Tasks:** 3 of 3 (RED, GREEN, REFACTOR)
- **Files modified:** 7 (+ 13 snapshot files)

## Accomplishments

- Token enum with logos DFA for all Phase 1 syntax: Plugin, Input, Output, Stereo, SampleRate, 8 reserved keywords, delimiters, PascalIdent, SnakeIdent, Integer, StringLit, Error
- Newlines are `Token::Newline` (not skipped) — correct statement-terminator semantics for Sequins grammar
- Line comments skipped at logos level (`#[logos(skip)]`) — no Comment token; parser never sees comments
- `lex()` bridges logos to chumsky 0.12 via official `Stream::from_iter + .map()` pattern — returns `impl ValueInput`
- 13 snapshot tests covering every lexer behavior from the plan; all pass with committed .snap files
- Workspace .gitignore added to exclude /target/ and *.snap.new ephemeral files

## Task Commits

1. **Task 1: Write failing snapshot tests (RED)** - `7039a12` (test)
2. **Task 2: Implement token.rs and lexer.rs (GREEN)** - `fa2f1e2` (feat)
3. **Task 3: Clean up .snap.new, add .gitignore (REFACTOR)** - `e674392` (refactor)

**Plan metadata:** (docs commit follows)

## Files Created/Modified

- `crates/sequins-lexer/src/token.rs` — Token enum: logos DFA, all Phase 1 keywords and reserved keywords
- `crates/sequins-lexer/src/lexer.rs` — lex() → impl ValueInput; lex_vec() → Vec for tests
- `crates/sequins-lexer/src/lib.rs` — Public re-exports: Token, lex, lex_vec
- `crates/sequins-lexer/tests/snapshots.rs` — 13 snapshot tests, one per lexer behavior
- `crates/sequins-lexer/tests/snapshots/` — 13 .snap files locking token output as regression anchors
- `.gitignore` — Workspace gitignore: /target/, **/*.snap.new

## Decisions Made

- `lex()` returns `impl ValueInput<'_, Token = Token, Span = SimpleSpan>` instead of a named type alias. The concrete type `Stream::from_iter().map()` returns is `MappedInput`, not `Stream` — a named alias of `Stream<...>` causes a type mismatch. The `impl` return type is simpler and matches how chumsky parsers consume the stream.
- Line comment skip uses `#[logos(skip(r"//[^\n]*", allow_greedy = true))]` — logos 0.16 reports an error for `[^\n]*` in skip rules without `allow_greedy = true` because the pattern consumes arbitrarily many characters. This flag opts into the intended behavior.
- `lex_vec()` is a separate function (not a method on a wrapper type) — it's test-only sugar that collects the logos iterator without going through the chumsky bridge. Keeps production and test paths distinct.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed logos skip syntax for greedy comment pattern**
- **Found during:** Task 2 (GREEN — implementation)
- **Issue:** `#[logos(skip r"//[^\n]*")]` fails with logos 0.16 — `[^\n]*` is a greedy pattern that logos rejects without explicit opt-in
- **Fix:** Changed to `#[logos(skip(r"//[^\n]*", allow_greedy = true))]` — the tuple form allows passing additional attributes
- **Files modified:** `crates/sequins-lexer/src/token.rs`
- **Verification:** Cargo compiles cleanly; `test_line_comment_skipped` passes with empty token list
- **Committed in:** `fa2f1e2` (Task 2 commit)

**2. [Rule 1 - Bug] Fixed chumsky Input trait not in scope**
- **Found during:** Task 2 (GREEN — implementation)
- **Issue:** `Stream::from_iter(...).map(...)` requires `use chumsky::input::Input` in scope — `.map()` is a method on the `Input` trait, not a free method on `Stream`
- **Fix:** Added `use chumsky::input::{Input, Stream}` (the final fix used `impl ValueInput` return type which avoids this entirely)
- **Files modified:** `crates/sequins-lexer/src/lexer.rs`
- **Verification:** Cargo compiles; all 13 tests pass
- **Committed in:** `fa2f1e2` (Task 2 commit)

**3. [Rule 1 - Bug] Fixed TokenStream type alias using wrong concrete type**
- **Found during:** Task 2 (GREEN — second compile attempt)
- **Issue:** Research pattern used a `TokenStream<'src>` type alias defined as `Stream<Map<...>>`. But `Stream::from_iter().map()` returns `MappedInput`, not `Stream` — Rust type mismatch error
- **Fix:** Dropped the type alias entirely; `lex()` returns `impl ValueInput<'_, Token = Token, Span = SimpleSpan>` — matches chumsky's parser generic bounds exactly
- **Files modified:** `crates/sequins-lexer/src/lexer.rs`, `crates/sequins-lexer/src/lib.rs`
- **Verification:** `cargo build --workspace` clean; `cargo clippy --workspace -- -D warnings` clean
- **Committed in:** `fa2f1e2` (Task 2 commit)

---

**Total deviations:** 3 auto-fixed (Rule 1 — bugs in logos and chumsky API usage)
**Impact on plan:** All three were API version/usage issues caught at compile time. No scope change. Implementation behavior matches plan exactly.

## Issues Encountered

logos 0.16's `#[logos(skip)]` attribute has a stricter greedy-pattern policy than documented in the RESEARCH.md patterns. The code examples in RESEARCH.md used `#[logos(skip r"//[^\n]*")]` which worked in older logos but now requires the `allow_greedy = true` flag. The fix is correct and well-understood.

## User Setup Required

None — no external service configuration required.

## Next Phase Readiness

- Plan 03 (sequins-parser) can start immediately: `sequins-lexer` fully exports `Token`, `lex()`, and `lex_vec()`
- Key parser import: `use sequins_lexer::{Token, lex};`
- The parser receives `impl ValueInput<'_, Token = Token, Span = SimpleSpan>` from `lex()` — type matches chumsky's generic parser bounds
- `Token::Newline` is the statement terminator — parser uses `just(Token::Newline).repeated().at_least(1)` between declarations
- Reserved keywords (Param, Filter, Delay, Osc, Env, Route, Import, Test) produce their own token variants — parser can emit specific "not yet" errors

## Self-Check: PASSED

All created files confirmed present on disk:
- `crates/sequins-lexer/src/token.rs` ✓
- `crates/sequins-lexer/src/lexer.rs` ✓
- `crates/sequins-lexer/src/lib.rs` ✓
- `crates/sequins-lexer/tests/snapshots.rs` ✓
- `crates/sequins-lexer/tests/snapshots/` (13 .snap files) ✓
- `.gitignore` ✓

All commits confirmed in git log:
- `7039a12` — RED: failing snapshot tests
- `fa2f1e2` — GREEN: implementation + accepted snapshots
- `e674392` — REFACTOR: gitignore for .snap.new files

---
*Phase: 01-compiler-frontend*
*Completed: 2026-02-17*
