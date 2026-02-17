# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-02-17)

**Core value:** A music producer with no coding knowledge can direct Claude to build a professional, sellable audio plugin using Sequins — and the result is correct, performant, and production-ready on the first try.
**Current focus:** Phase 2 — Codegen + Shippable Slice (Plan 2 of 4 complete)

## Current Position

Phase: 2 of 4 (Codegen + Shippable Slice)
Plan: 2 of 4 in current phase — COMPLETE
Status: Plan 02-02 complete (sequins-codegen: emit_plugin, write_project, class ID, snapshots); Plan 02-03 (sequins-cli) next
Last activity: 2026-02-17 — Plan 02-02 complete (sequins-codegen: emit_plugin(SfgGraph)→nih-plug Rust, write_project, 5 snapshot tests locked)

Progress: [██████░░░░] 37%

## Performance Metrics

**Velocity:**
- Total plans completed: 6
- Average duration: 5 min
- Total execution time: ~0.42 hours

**By Phase:**

| Phase | Plans | Total | Avg/Plan |
|-------|-------|-------|----------|
| 01-compiler-frontend | 4 | 20 min | 5 min |
| 02-codegen-shippable-slice | 2 | 8 min | 4 min |

**Recent Trend:**
- Last 5 plans: 5 min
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
- [01-04]: Parser accepts SnakeIdent as plugin name so wrong-case lowercase names (gain) reach the type checker for E0300 instead of generic E0101
- [01-04]: Reserved keyword pre-scan runs on raw token stream (lex_vec) before parsing — eliminates E0100 generic errors in favor of precise E04xx phase hints
- [01-04]: camelCase names like myGain produce parser-level errors — lexer splits my + Gain into two tokens, known limitation documented, not worth changing locked lexer snapshots
- [02-01]: source_line hardcoded to 1 in Phase 2 SFG stub — lower() lacks raw source string; plugin is always declared at line 1; Phase 3 will thread source through for exact byte-to-line conversion
- [02-01]: crate_name() returns all-lowercase with no separators — "GainPlugin" → "gainplugin" matching Cargo package name convention; bundle display name comes from bundler.toml separately
- [02-01]: GainNode param_name hardcoded to "gain" — .sqns param syntax is Phase 4; gain is implicit for shippable slice
- [02-01]: SfgGraph is a flat struct in Phase 2 — Phase 3 replaces internals with petgraph DAG; public API (plugin_name, crate_name, gain_node) kept stable for codegen
- [02-02]: String template codegen (indoc::formatdoc!) preferred over quote!/syn/prettyplease — formatdoc! preserves // GENERATED: comments which prettyplease strips
- [02-02]: emit_plugin() and write_project() do NOT run rustfmt — separation of concerns; CLI (Plan 02-03) is responsible for formatting
- [02-02]: DefaultHasher two-pass for VST3 class ID (deterministic, no external dep); Phase 3+ should switch to stable hash (FNV-1a/SHA-256)
- [02-02]: nih-plug pinned to rev 7ec69d0 in generated Cargo.toml — explicit SHA prevents silent API drift; update intentionally

### Pending Todos

None.

### Blockers/Concerns

- macOS code signing on Apple Silicon: unsigned plugins may silently fail to load in Logic Pro. Research exact signing requirements (ad-hoc vs. development certificate) before Phase 2 VST3 validation plan begins.
- chumsky 1.0-alpha stability: RESOLVED — using chumsky 0.12.0 stable (not alpha). Workspace pinned. No ongoing concern.
- nih-plug git dependency: no crates.io semver pinning. Lock exact commit SHA in Cargo.lock and update intentionally.

## Session Continuity

Last session: 2026-02-17
Stopped at: Completed 02-02-PLAN.md — sequins-codegen with emit_plugin(SfgGraph)→nih-plug Rust, write_project, plugin_class_id, 5 snapshot tests locked
Resume file: .planning/phases/02-codegen-shippable-slice/02-03-PLAN.md
