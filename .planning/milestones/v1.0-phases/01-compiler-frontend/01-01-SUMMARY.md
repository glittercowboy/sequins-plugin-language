---
phase: 01-compiler-frontend
plan: "01"
subsystem: compiler
tags: [rust, cargo, diagnostics, ariadne, serde, serde_json, logos, chumsky, insta]

requires: []

provides:
  - Cargo workspace with resolver="2" and four crates (sequins-diagnostics, sequins-lexer, sequins-parser, sequins-types)
  - DiagnosticBag: collects multiple errors without aborting; never panics
  - Diagnostic struct with code, severity, span, message, hint, phase; serde Serialize/Deserialize
  - render_text: ariadne-based colored multi-span error output returned as String
  - render_json: serde_json wrapper with diagnostics array + error_count; always valid JSON
  - Error code scheme: E0001-E0099 lexer, E0100-E0299 parser, E0300-E0399 type checker, E0400-E0449 reserved-not-yet
  - GitHub Actions CI: macos-latest + ubuntu-latest, cargo build + test + clippy -D warnings
  - rust-toolchain.toml pinned to stable channel

affects:
  - 01-02 (sequins-lexer — imports DiagnosticBag, uses Phase::Lexer error codes)
  - 01-03 (sequins-parser — imports DiagnosticBag, uses Phase::Parser error codes)
  - 01-04 (sequins-types — imports DiagnosticBag, uses Phase::TypeChecker error codes)

tech-stack:
  added:
    - ariadne 0.6.0 (multi-span compiler error rendering)
    - serde 1.0 + serde_json 1.0 (JSON error output for AI tooling)
    - logos 0.16 (tokenizer — workspace dep, used in Plan 02)
    - chumsky 0.12 (parser combinator — workspace dep, used in Plans 03-04)
    - insta 1.x (snapshot testing — workspace dev-dep)
  patterns:
    - DiagnosticBag as the shared error collection type across all compiler phases
    - render_text returns String (caller decides stdout vs. capture) — enables testing without stdout capture
    - render_json always returns valid JSON even for empty bags (no special-casing by consumers)
    - Severity::Error only — no warnings tier (matches CONTEXT.md locked decision)

key-files:
  created:
    - Cargo.toml (workspace root with shared dependency versions)
    - rust-toolchain.toml (stable channel pin)
    - crates/sequins-diagnostics/src/diagnostic.rs (Diagnostic struct + Severity + Phase enums)
    - crates/sequins-diagnostics/src/bag.rs (DiagnosticBag with 4 bag tests)
    - crates/sequins-diagnostics/src/render.rs (ariadne render_text with 3 render tests)
    - crates/sequins-diagnostics/src/json.rs (serde_json render_json with 4 JSON tests)
    - crates/sequins-diagnostics/src/lib.rs (re-exports Diagnostic, DiagnosticBag, Severity, Phase, render_text, render_json)
    - .github/workflows/ci.yml (CI with build + test + clippy on macOS + Ubuntu)
  modified: []

key-decisions:
  - "Severity::Error only — no warnings tier per CONTEXT.md locked decision"
  - "render_text returns String not stdout-side-effect — enables test assertions without capturing stdout"
  - "render_json wraps diagnostics array in DiagnosticsOutput struct with error_count — consumers never need to count"
  - "Error code scheme: E0001-E0099 lexer, E0100-E0299 parser, E0300-E0399 type checker, E0400-E0449 reserved-not-yet"
  - "CI runs on both macos-latest and ubuntu-latest for cross-platform coverage"

patterns-established:
  - "DiagnosticBag: phases call bag.error(...) and return Option<Output> — bag carries all errors, never panics"
  - "Phase enum serializes as snake_case in JSON (type_checker not TypeChecker)"
  - "Diagnostic fields include explicit span_start/span_end byte offsets for ariadne rendering at phase boundaries"

requirements-completed:
  - TOOL-02
  - TOOL-06

duration: 3min
completed: 2026-02-17
---

# Phase 1 Plan 01: Workspace Scaffold and Diagnostics Infrastructure Summary

**Cargo workspace with four skeleton crates and fully-implemented DiagnosticBag using ariadne text rendering and serde_json JSON output with 11 unit tests covering all error collection and serialization paths**

## Performance

- **Duration:** 3 min
- **Started:** 2026-02-17T15:17:03Z
- **Completed:** 2026-02-17T15:20:38Z
- **Tasks:** 3 of 3
- **Files modified:** 15

## Accomplishments

- Cargo workspace with four crates in correct dependency order (diagnostics has no internal deps; lexer depends on diagnostics; parser depends on lexer + diagnostics; types depends on all three)
- DiagnosticBag that collects multiple errors across all phases without aborting, with has_errors/len/is_empty/diagnostics accessors
- Full ariadne integration: each diagnostic becomes a labeled Report with error code, message, span label, and correction note
- JSON output via serde_json: structured `{ diagnostics: [...], error_count: N }` wrapper; Phase serializes as snake_case; always valid JSON for empty and non-empty bags
- 11 unit tests passing covering bag behavior, JSON field correctness, phase serialization, and ariadne text rendering
- CI workflow on macos-latest + ubuntu-latest running build, test, and clippy -D warnings

## Task Commits

1. **Task 1: Create Cargo workspace with four crates** - `fe24ad5` (chore)
2. **Task 2: Implement sequins-diagnostics crate** - `9715b4b` (feat)
3. **Task 3: Add GitHub Actions CI workflow** - `0ee92ca` (chore)

**Plan metadata:** (docs commit follows)

## Files Created/Modified

- `Cargo.toml` — Workspace root with resolver="2" and pinned versions for logos/chumsky/ariadne/serde/insta
- `rust-toolchain.toml` — Stable channel pin
- `crates/sequins-diagnostics/Cargo.toml` — ariadne + serde + serde_json dependencies
- `crates/sequins-diagnostics/src/diagnostic.rs` — Diagnostic struct with Serialize/Deserialize; Severity and Phase enums
- `crates/sequins-diagnostics/src/bag.rs` — DiagnosticBag implementation + 4 unit tests
- `crates/sequins-diagnostics/src/render.rs` — ariadne render_text returning String + 3 unit tests
- `crates/sequins-diagnostics/src/json.rs` — serde_json render_json + 4 unit tests
- `crates/sequins-diagnostics/src/lib.rs` — Public re-exports of all diagnostics types and functions
- `crates/sequins-lexer/Cargo.toml` — logos + chumsky + diagnostics path dep
- `crates/sequins-lexer/src/lib.rs` — Skeleton placeholder (implemented in Plan 02)
- `crates/sequins-parser/Cargo.toml` — chumsky + lexer + diagnostics path deps
- `crates/sequins-parser/src/lib.rs` — Skeleton placeholder (implemented in Plan 03)
- `crates/sequins-types/Cargo.toml` — parser + lexer + diagnostics path deps
- `crates/sequins-types/src/lib.rs` — Skeleton placeholder (implemented in Plan 04)
- `.github/workflows/ci.yml` — CI with macos-latest + ubuntu-latest matrix

## Decisions Made

- `render_text` returns `String` instead of printing to stdout — enables test assertions without stdout capture gymnastics
- `render_json` wraps the array in a `DiagnosticsOutput { diagnostics, error_count }` struct so JSON consumers get metadata without counting array elements themselves
- Error code scheme: E0001-E0099 lexer, E0100-E0299 parser, E0300-E0399 type checker, E0400-E0449 reserved-not-yet keywords (E0500+ reserved for future phases)
- `Phase` enum serializes as `snake_case` (type_checker not TypeChecker) for JSON tooling compatibility
- CI runs on both `macos-latest` and `ubuntu-latest` — primary target is macOS but cross-platform catches accidental platform-specific code

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Removed unused import in render.rs**
- **Found during:** Task 2 (diagnostics implementation)
- **Issue:** `Write as IoWrite` imported but not used — clippy would fail with `-D warnings`
- **Fix:** Changed `use std::io::{self, Write as IoWrite}` to `use std::io`
- **Files modified:** `crates/sequins-diagnostics/src/render.rs`
- **Verification:** `cargo clippy --workspace -- -D warnings` passes cleanly
- **Committed in:** `9715b4b` (Task 2 commit)

---

**Total deviations:** 1 auto-fixed (Rule 1 — unused import cleanup)
**Impact on plan:** Minor cleanup; no scope change. Required to satisfy clippy -D warnings gate that CI enforces.

## Issues Encountered

None — plan executed as written. All library APIs matched RESEARCH.md patterns exactly (ariadne 0.6.0, chumsky 0.12.0, logos 0.16.1).

## User Setup Required

None — no external service configuration required.

## Next Phase Readiness

- Plan 02 (sequins-lexer) can start immediately: `sequins-diagnostics` is fully implemented and exported; `logos 0.16` and `chumsky 0.12` are already in the workspace dep table
- Key import for Plan 02: `use sequins_diagnostics::{DiagnosticBag, Phase};`
- The skeleton `sequins-lexer/src/lib.rs` is a clean starting point — no code to migrate

## Self-Check: PASSED

All created files confirmed present on disk. All three task commits confirmed in git log:
- `fe24ad5` — Task 1: workspace scaffold
- `9715b4b` — Task 2: diagnostics implementation
- `0ee92ca` — Task 3: CI workflow

---
*Phase: 01-compiler-frontend*
*Completed: 2026-02-17*
