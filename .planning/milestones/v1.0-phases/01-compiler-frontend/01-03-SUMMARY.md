---
phase: 01-compiler-frontend
plan: "03"
subsystem: compiler
tags: [rust, chumsky, ast, parser, insta, tdd, error-recovery, span-tracking]

requires:
  - phase: 01-02
    provides: "Token enum with #[derive(Logos)], lex() returning impl ValueInput, lex_vec() for tests"
  - phase: 01-01
    provides: "DiagnosticBag collecting multiple errors, Phase::Parser error codes E0100-E0299"

provides:
  - AudioContext enum (AudioPath/NonAudioPath/Unknown) on every AST node — LANG-08 design-in-now
  - IoDecl struct with kind (Input/Output), span, audio_context
  - SampleRateRef struct with span, audio_context
  - PluginBody enum (Io/SampleRate) — extensible for future phases without restructuring
  - PluginDecl struct with name string, name_span, body Vec, span, audio_context
  - Ast enum (Plugin variant) — top-level AST type
  - parse(tokens, src) -> (Option<Ast>, DiagnosticBag) — always returns all errors
  - Error recovery via recover_with(skip_then_retry_until) inside plugin body
  - 10 insta snapshot tests covering all plan behaviors; 8 .snap files locking AST shapes
  - Error codes: E0100 generic, E0101 missing plugin name, E0102 unclosed brace

affects:
  - 01-04 (sequins-types — type checker walks Ast, resolves AudioContext::Unknown → AudioPath/NonAudioPath)

tech-stack:
  added: []
  patterns:
    - "Two-stage parse: parser_raw() returns (name_span, body, total_span); parse() extracts name string from src[name_span] — avoids closure lifetime/capture issue of threading &str into map_with"
    - "AudioContext::Unknown on all parser-produced nodes — type checker resolves in Plan 04 without AST restructuring"
    - "recover_with(skip_then_retry_until(any(), stop_set)) for body-level error recovery — emits one error per failed segment, continues to next valid item"
    - "RichPattern::Token(maybe_ref) matching to extract Token from chumsky Rich error expected list"

key-files:
  created:
    - crates/sequins-parser/src/ast.rs (AudioContext, IoKind, IoDecl, SampleRateRef, PluginBody, PluginDecl, Ast — all nodes derive Debug/Clone/PartialEq with span and audio_context fields)
    - crates/sequins-parser/src/parser.rs (parse() + parser_raw() + convert_errors() + token_display())
    - crates/sequins-parser/tests/snapshots.rs (10 snapshot tests covering all plan behaviors)
    - crates/sequins-parser/tests/snapshots/ (8 .snap files locking AST shapes and error output)
  modified:
    - crates/sequins-parser/src/lib.rs (re-exports Ast, parse, AudioContext, IoDecl, IoKind, PluginBody, PluginDecl, SampleRateRef)

key-decisions:
  - "Two-stage parser: parser_raw() returns raw spans, parse() extracts name string from src — avoids threading &str into chumsky map_with closures which have lifetime constraints"
  - "RichPattern::Token(maybe_ref) — chumsky 0.12 Rich errors wrap expected tokens in RichPattern enum; .as_ref() doesn't exist, must pattern-match on Token variant to extract the token"
  - "Test 6 (two errors reported) uses interleaved bad/good/bad body items — skip_then_retry_until emits one error per contiguous failed segment; valid items between bad ones reset the recovery counter"
  - "AudioContext::Unknown initialized on all nodes at parse time — type checker (Plan 04) resolves without AST restructuring, matching LANG-08 requirement"

patterns-established:
  - "parse() signature: (impl ValueInput<Token=Token, Span=SimpleSpan>, &str) → (Option<Ast>, DiagnosticBag) — always both return values"
  - "AST nodes: all carry span: SimpleSpan and audio_context: AudioContext — invariant enforced at struct definition level"
  - "PluginBody as extensible enum — future phases add variants (Param, Filter, etc.) without changing existing match arms"

requirements-completed:
  - LANG-01
  - LANG-02
  - LANG-05
  - LANG-08
  - TOOL-02

duration: 7min
completed: 2026-02-17
---

# Phase 1 Plan 03: Sequins Parser Summary

**chumsky-0.12 parser with AudioContext markers and span tracking on all AST nodes, error recovery collecting multiple errors in one pass, locked by 10 insta snapshot tests**

## Performance

- **Duration:** 7 min
- **Started:** 2026-02-17T15:30:05Z
- **Completed:** 2026-02-17T15:37:58Z
- **Tasks:** 3 of 3 (RED, GREEN, REFACTOR)
- **Files modified:** 12 (+ 8 snapshot files)

## Accomplishments

- AudioContext enum (AudioPath/NonAudioPath/Unknown) on every AST node — LANG-08 designed-in-now so type checker can annotate without restructuring
- parse() returns (Option<Ast>, DiagnosticBag) — all errors collected in one pass, never panics
- Error recovery via recover_with(skip_then_retry_until) inside plugin body — skips bad tokens, reports error per segment, continues to next valid item
- SampleRateRef in PluginBody enum — extensible for future phases without breaking existing match arms
- 10 snapshot tests all passing; 8 committed .snap files lock AST shapes and error messages as regression anchors
- Cleaned up 13 .snap.new files that were erroneously committed in Plan 02 before .gitignore was added

## Task Commits

1. **Task 1: Write failing snapshot tests (RED)** - `8160614` (test)
2. **Task 2: Implement ast.rs, parser.rs, lib.rs (GREEN)** - `491739a` (feat)
3. **Task 3: Cleanup .snap.new files (REFACTOR)** - `78805e4` (refactor)

**Plan metadata:** (docs commit follows)

## Files Created/Modified

- `crates/sequins-parser/src/ast.rs` — AudioContext, IoKind, IoDecl, SampleRateRef, PluginBody, PluginDecl, Ast — all nodes derive Debug/Clone/PartialEq with span + audio_context
- `crates/sequins-parser/src/parser.rs` — parse(), parser_raw(), convert_errors(), token_display(); two-stage strategy avoids &str lifetime in closures
- `crates/sequins-parser/src/lib.rs` — re-exports all public types and parse function
- `crates/sequins-parser/tests/snapshots.rs` — 10 tests: minimal valid, sample_rate, blank lines, missing brace, missing name, two errors recovery, span correctness, AudioContext::Unknown, same-line error, trailing newline
- `crates/sequins-parser/tests/snapshots/` — 8 .snap files locking output as regression anchors

## Decisions Made

- **Two-stage parse strategy**: `parser_raw()` returns `(SimpleSpan, Vec<PluginBody>, SimpleSpan)` — raw spans without name string. `parse()` extracts `name = src[name_span.start..name_span.end].to_string()` after parsing. This avoids the closure lifetime issue: chumsky `map_with` closures can't easily capture `src: &'src str` because the parser type is parameterized over `'src` and the closure lifetime doesn't line up cleanly.

- **RichPattern::Token(maybe_ref) matching**: chumsky 0.12's `Rich` error type wraps expected tokens in `RichPattern<'_, Token>`. The `.as_ref()` method doesn't exist on this type. Correct approach is `match pat { RichPattern::Token(maybe_ref) => Some(token_display(maybe_ref)), ... }` — `MaybeRef` implements `Deref<Target = Token>` so it coerces to `&Token` for the function call.

- **Test 6 interleaved pattern for two-error recovery**: `skip_then_retry_until` emits one error per contiguous "failed and recovered" segment — not one per skipped token. To test that two separate errors are both reported, the test uses `bad → good → bad` body items, so the parser recovers from the first bad item (error 1), parses the good item successfully, then fails and recovers from the second bad item (error 2).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed `optional_newlines` moved value error**
- **Found during:** Task 2 (GREEN — first compile attempt)
- **Issue:** `optional_newlines` used twice in `parser_raw()` body without cloning — Rust move semantics, parser type doesn't implement Copy
- **Fix:** Added `.clone()` on the first use: `optional_newlines.clone()`
- **Files modified:** `crates/sequins-parser/src/parser.rs`
- **Verification:** `cargo build -p sequins-parser` clean
- **Committed in:** `491739a` (Task 2 commit)

**2. [Rule 1 - Bug] Fixed chumsky RichPattern::as_ref() doesn't exist**
- **Found during:** Task 2 (GREEN — compile error)
- **Issue:** `error.expected().filter_map(|exp| exp.as_ref().map(token_display))` — `RichPattern` has no `.as_ref()` method; must pattern-match on `Token` variant
- **Fix:** Changed to `match pat { RichPattern::Token(maybe_ref) => Some(token_display(maybe_ref)), ... }`
- **Files modified:** `crates/sequins-parser/src/parser.rs`
- **Verification:** `cargo build -p sequins-parser` clean; `convert_errors` correctly extracts tokens from Rich errors
- **Committed in:** `491739a` (Task 2 commit)

**3. [Rule 1 - Bug] Fixed clippy explicit-auto-deref warning**
- **Found during:** Task 2 (GREEN — clippy run)
- **Issue:** `token_display(&**maybe_ref)` — clippy flags redundant manual deref that auto-deref handles
- **Fix:** Changed to `token_display(maybe_ref)` — Rust coerces `MaybeRef` → `&Token` automatically
- **Files modified:** `crates/sequins-parser/src/parser.rs`
- **Verification:** `cargo clippy --workspace -- -D warnings` clean
- **Committed in:** `491739a` (Task 2 commit)

**4. [Rule 1 - Bug] Removed erroneously committed .snap.new files from Plan 02**
- **Found during:** Task 3 (REFACTOR — git status check)
- **Issue:** 13 `.snap.new` files from the lexer crate were committed in Plan 02 GREEN (`fa2f1e2`) before the `.gitignore` was added in Plan 02 REFACTOR (`e674392`). Running `INSTA_UPDATE=always` caused insta to delete these files on disk, leaving git deletions tracked.
- **Fix:** `git rm -f` all 13 `.snap.new` files, committed the removals
- **Files modified:** 13 lexer `.snap.new` files (deleted from tracking)
- **Verification:** `git ls-files | grep snap.new` returns empty; `.gitignore` prevents future commits
- **Committed in:** `78805e4` (Task 3 commit)

---

**Total deviations:** 4 auto-fixed (Rule 1 — bugs in chumsky API usage, clippy, and git hygiene)
**Impact on plan:** All four were caught at compile/test time. No scope change. Implementation behavior matches plan exactly.

## Issues Encountered

**Test 6 (two errors reported) required investigation**: The initial test input (`"plugin {\n  input stereo\n}\nplugin Gain {\n  ...`) produced only 1 error because chumsky's top-level parser grammar handles exactly one plugin block — after the first `plugin {` fails on missing name, it doesn't attempt a second plugin. Changed to body-level recovery test (interleaved bad/good/bad items) which correctly demonstrates two separate error recovery cycles in one parse pass.

## User Setup Required

None — no external service configuration required.

## Next Phase Readiness

- Plan 04 (sequins-types / type checker) can start immediately
- Key imports: `use sequins_parser::{parse, Ast, AudioContext, PluginBody, PluginDecl, IoDecl, SampleRateRef};`
- Type checker receives `Ast::Plugin(PluginDecl)` from `parse(lex(src), src).0`
- All nodes have `audio_context: AudioContext::Unknown` — type checker resolves to `AudioPath`/`NonAudioPath` based on signal flow analysis
- Error codes E0300-E0399 are reserved for the type checker (Plan 01 scheme)

## Self-Check: PASSED

All created files confirmed present on disk:
- `crates/sequins-parser/src/ast.rs` confirmed
- `crates/sequins-parser/src/parser.rs` confirmed
- `crates/sequins-parser/src/lib.rs` confirmed
- `crates/sequins-parser/tests/snapshots.rs` confirmed
- `crates/sequins-parser/tests/snapshots/` (8 .snap files) confirmed

All commits confirmed in git log:
- `8160614` — RED: failing snapshot tests
- `491739a` — GREEN: implementation + accepted snapshots
- `78805e4` — REFACTOR: cleanup .snap.new files from lexer

---
*Phase: 01-compiler-frontend*
*Completed: 2026-02-17*
