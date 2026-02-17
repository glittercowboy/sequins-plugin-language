# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-02-17)

**Core value:** A music producer with no coding knowledge can direct Claude to build a professional, sellable audio plugin using Sequins — and the result is correct, performant, and production-ready on the first try.
**Current focus:** Phase 1 — Compiler Frontend

## Current Position

Phase: 1 of 4 (Compiler Frontend)
Plan: 3 of 4 in current phase
Status: In progress
Last activity: 2026-02-17 — Plan 01-03 complete (sequins-parser with chumsky, AST, AudioContext markers, error recovery)

Progress: [███░░░░░░░] 18%

## Performance Metrics

**Velocity:**
- Total plans completed: 3
- Average duration: 4 min
- Total execution time: ~0.2 hours

**By Phase:**

| Phase | Plans | Total | Avg/Plan |
|-------|-------|-------|----------|
| 01-compiler-frontend | 3 | 13 min | 4 min |

**Recent Trend:**
- Last 5 plans: 4 min
- Trend: consistent

*Updated after each plan completion*

## Accumulated Context

### Decisions

Decisions are logged in PROJECT.md Key Decisions table.
Recent decisions affecting current work:

- [Roadmap]: Shippable slice gate — gain plugin loads in Logic Pro before any DSL feature expands. Phase 2 is the gate; Phase 3+ cannot start until it passes.
- [Roadmap]: SFG IR built twice — a minimal stub in Phase 2 (enough for gain→output), then full implementation in Phase 3. This lets Phase 2 ship without waiting for the full IR.
- [Roadmap]: TDD is enforced at every phase — each crate has snapshot tests covering its input/output contracts before moving to the next plan.
- [01-01]: Severity::Error only — no warnings tier per CONTEXT.md locked decision
- [01-01]: render_text returns String (not stdout side-effect) — enables test assertions without capturing stdout
- [01-01]: Error code scheme: E0001-E0099 lexer, E0100-E0299 parser, E0300-E0399 type checker, E0400-E0449 reserved-not-yet
- [01-01]: render_json wraps diagnostics in DiagnosticsOutput{diagnostics, error_count} — always valid JSON
- [01-01]: CI runs on macos-latest + ubuntu-latest — primary target is macOS, Linux catches platform-specific bugs
- [01-02]: lex() returns impl ValueInput not a named TokenStream type alias — Stream::from_iter().map() returns MappedInput, not Stream; impl trait avoids the mismatch and matches chumsky parser bounds directly
- [01-02]: Line comment skip uses #[logos(skip(r"//[^\n]*", allow_greedy = true))] — logos 0.16 requires allow_greedy for [^\n]* patterns; the tuple form of #[logos(skip)] enables this flag
- [01-02]: lex_vec() separate from lex() — snapshot tests need Vec<(Token, SimpleSpan)>, production parsers need impl ValueInput; two clear-intent functions
- [01-03]: Two-stage parse: parser_raw() returns raw spans, parse() extracts name string from src — avoids threading &str into chumsky map_with closures across 'src lifetime boundary
- [01-03]: RichPattern::Token(maybe_ref) — chumsky 0.12 Rich errors wrap expected tokens in RichPattern enum; must pattern-match on Token variant to extract the token (no .as_ref() method)
- [01-03]: AudioContext::Unknown initialized by parser on all AST nodes — type checker (Plan 04) resolves to AudioPath/NonAudioPath without AST restructuring (LANG-08 design-in-now)

### Pending Todos

None yet.

### Blockers/Concerns

- macOS code signing on Apple Silicon: unsigned plugins may silently fail to load in Logic Pro. Research exact signing requirements (ad-hoc vs. development certificate) before Phase 2 VST3 validation plan begins.
- chumsky 1.0-alpha stability: RESOLVED — using chumsky 0.12.0 stable (not alpha). Workspace pinned. No ongoing concern.
- nih-plug git dependency: no crates.io semver pinning. Lock exact commit SHA in Cargo.lock and update intentionally.

## Session Continuity

Last session: 2026-02-17
Stopped at: Completed 01-03-PLAN.md — sequins-parser with chumsky AST, AudioContext markers, and error recovery
Resume file: .planning/phases/01-compiler-frontend/01-04-PLAN.md
