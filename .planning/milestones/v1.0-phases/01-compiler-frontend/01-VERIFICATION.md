---
phase: 01-compiler-frontend
verified: 2026-02-17T16:00:00Z
status: passed
score: 5/5 success criteria verified
re_verification: false
gaps: []
human_verification: []
---

# Phase 1: Compiler Frontend Verification Report

**Phase Goal:** A Sequins source file can be lexed, parsed, and type-checked with compiler errors that tell the AI exactly what's wrong and how to fix it
**Verified:** 2026-02-17T16:00:00Z
**Status:** PASSED
**Re-verification:** No — initial verification

## Goal Achievement

### Observable Truths (from ROADMAP.md Success Criteria)

| # | Truth | Status | Evidence |
|---|-------|--------|---------|
| 1 | A valid `.sqns` file with plugin block, stereo I/O, and sample_rate parses without errors and produces a typed AST | VERIFIED | `full_pipeline_success` and `valid_minimal_plugin` tests pass; `check()` returns `Some(TypedAst)` with zero errors |
| 2 | An invalid `.sqns` file produces an error with line number, description, what's valid, and a correction hint — no raw Rust errors leak | VERIFIED | E0300-E0407 all carry `code`, `span_start`/`span_end`, `message`, `hint`, `phase` fields; ariadne rendering confirmed with error code and hint text |
| 3 | The type checker enforces one canonical form — two semantically equivalent but syntactically different programs cannot both parse successfully | VERIFIED | E0300 (lowercase names), E0350 (non-PascalCase uppercase names), E0303/E0304 (duplicate I/O) all enforced; `is_valid_pascal_case()` and `to_pascal_case()` present |
| 4 | The AST's type system reserves RT-safety zones (AudioContext markers on relevant nodes) without enforcing them yet | VERIFIED | `AudioContext::AudioPath` on `IoDecl` and `SampleRateRef`; `AudioContext::NonAudioPath` on `PluginDecl`; all parser-produced nodes start as `Unknown`, type checker resolves; tests `io_decl_audio_context_resolved_to_audio_path` and `plugin_decl_audio_context_resolved_to_non_audio_path` pass |
| 5 | Every lexer, parser, and type checker layer has a passing TDD test suite — snapshot tests cover token streams, AST shapes, and error message output | VERIFIED | 50 tests pass total: 11 diagnostics unit tests, 13 lexer snapshot tests, 10 parser snapshot tests, 16 type checker tests (13 snapshot + 3 assertion-only); all `cargo test --workspace` passes |

**Score:** 5/5 success criteria verified

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `Cargo.toml` | Workspace root with shared dependency versions | VERIFIED | Contains `[workspace]`, `resolver = "2"`, all deps pinned (logos 0.16, chumsky 0.12, ariadne 0.6, serde 1.0, serde_json 1.0, insta 1) |
| `rust-toolchain.toml` | Stable channel pin | VERIFIED | File exists at workspace root |
| `.github/workflows/ci.yml` | CI with build + test + clippy | VERIFIED | Matrix on macos-latest + ubuntu-latest; runs cargo build, test, and clippy -D warnings |
| `crates/sequins-diagnostics/src/diagnostic.rs` | `Diagnostic` struct with `Serialize` derive | VERIFIED | `pub struct Diagnostic` with `#[derive(Debug, Clone, Serialize, Deserialize)]`; all required fields present |
| `crates/sequins-diagnostics/src/bag.rs` | `DiagnosticBag` collecting errors without aborting | VERIFIED | `pub struct DiagnosticBag` with `new()`, `error()`, `has_errors()`, `diagnostics()`, `len()`, `is_empty()`; 4 unit tests |
| `crates/sequins-diagnostics/src/render.rs` | ariadne-based text rendering | VERIFIED | `render_text()` uses ariadne `Report`, returns `String`; 3 unit tests including `rendered_output_contains_error_code_and_hint` |
| `crates/sequins-diagnostics/src/json.rs` | JSON output via serde_json | VERIFIED | `render_json()` produces `{ diagnostics: [...], error_count: N }`; 4 unit tests |
| `crates/sequins-lexer/src/token.rs` | `Token` enum with all Phase 1 tokens and reserved keywords | VERIFIED | `#[derive(Logos)]` present; all keywords (Plugin, Input, Output, Stereo, SampleRate) and 8 reserved keywords (Param, Filter, Delay, Osc, Env, Route, Import, Test) |
| `crates/sequins-lexer/src/lexer.rs` | `lex()` bridging logos to chumsky `Stream` | VERIFIED | `Stream::from_iter` present; `lex()` returns `impl ValueInput`; `lex_vec()` for tests |
| `crates/sequins-lexer/tests/snapshots.rs` | Snapshot tests for token streams | VERIFIED | 13 tests with `assert_debug_snapshot!`; 13 `.snap` files committed |
| `crates/sequins-parser/src/ast.rs` | AST node types with `AudioContext` markers and `span` fields | VERIFIED | `AudioContext` enum, all node types (`IoDecl`, `SampleRateRef`, `PluginBody`, `PluginDecl`, `Ast`) with `span: SimpleSpan` and `audio_context: AudioContext` fields |
| `crates/sequins-parser/src/parser.rs` | chumsky parser with error recovery | VERIFIED | `recover_with(skip_then_retry_until(...))` present; `parse()` returns `(Option<Ast>, DiagnosticBag)` |
| `crates/sequins-parser/tests/snapshots.rs` | Snapshot tests for AST shapes and error output | VERIFIED | 10 tests with `assert_debug_snapshot!`; 8 `.snap` files committed |
| `crates/sequins-types/src/types.rs` | `Type` enum | VERIFIED | `pub enum Type` with Stereo, SampleRate, PluginMeta, Unknown variants |
| `crates/sequins-types/src/context.rs` | AudioContext resolution logic | VERIFIED | `resolve_audio_context()` present; resolves IoDecl/SampleRateRef to AudioPath, PluginDecl to NonAudioPath |
| `crates/sequins-types/src/checker.rs` | Type checker with `pub fn check` | VERIFIED | `pub fn check(src, filename) -> (Option<TypedAst>, DiagnosticBag)` — full pipeline entry point; all E0300-E0407 validation rules implemented |
| `crates/sequins-types/tests/snapshots.rs` | Snapshot tests for type checker output | VERIFIED | 16 tests (13 with `assert_debug_snapshot!`, 3 with assertion-only); 13 `.snap` files committed; all 16 pass |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|----|--------|---------|
| `bag.rs` | `diagnostic.rs` | `DiagnosticBag` stores `Vec<Diagnostic>` | WIRED | `diagnostics: Vec<Diagnostic>` field; `Vec<Diagnostic>` pattern present |
| `render.rs` | `bag.rs` | `render_text` takes `&DiagnosticBag` | WIRED | `pub fn render_text(bag: &DiagnosticBag, ...)` — confirmed |
| `lexer.rs` | `token.rs` | `Token::lexer(src)` creates logos lexer | WIRED | `Token::lexer(src).spanned().map(...)` — confirmed |
| `lexer.rs` | chumsky `Stream` | `Stream::from_iter` wraps logos output | WIRED | `Stream::from_iter(token_iter).map(...)` — confirmed |
| `parser.rs` | `token.rs` | Parser matches on `Token::` variants | WIRED | `just(Token::Input)`, `just(Token::Output)`, `just(Token::Plugin)`, etc. — confirmed |
| `parser.rs` | `ast.rs` | Parser constructs `PluginDecl` AST nodes | WIRED | `Ast::Plugin(PluginDecl { ... })` construction — confirmed |
| `parser.rs` | `sequins-diagnostics` | Parser errors flow through `DiagnosticBag` | WIRED | `DiagnosticBag::new()` created in `parse()`; `convert_errors()` pushes to bag — confirmed |
| `checker.rs` | `ast.rs` (via parser) | Type checker walks `PluginDecl` | WIRED | `match ast { Ast::Plugin(mut plugin) => { validate_plugin_name(&plugin, ...) } }` — confirmed |
| `checker.rs` | `bag.rs` | Type errors pushed to `DiagnosticBag` with E0300+ codes | WIRED | All `bag.error("E030x", ...)` calls present; E0300, E0301, E0302, E0303, E0304, E0350, E0400-E0407 all implemented |
| `context.rs` | `ast.rs` (via parser) | Resolves `AudioContext::Unknown` to concrete values | WIRED | `resolve_audio_context(&mut plugin)` sets `AudioContext::AudioPath`/`NonAudioPath` in-place — confirmed |

### Requirements Coverage

| Requirement | Plans | Description | Status | Evidence |
|-------------|-------|-------------|--------|---------|
| LANG-01 | 01-02, 01-03, 01-04 | Plugin can declare metadata in a `plugin` block | SATISFIED | `PluginDecl` struct with `name` parsed from `plugin Name { }` syntax; type checker validates |
| LANG-02 | 01-02, 01-03, 01-04 | Plugin can declare stereo audio I/O | SATISFIED | `IoDecl` with `IoKind::Input`/`IoKind::Output`; `Token::Stereo`; E0301/E0302 enforce exactly one each |
| LANG-05 | 01-02, 01-03, 01-04 | Sample rate is first-class value | SATISFIED | `Token::SampleRate` dedicated keyword; `SampleRateRef` AST node; `AudioContext::AudioPath` assigned by type checker |
| LANG-06 | 01-04 | One canonical way to express each concept | SATISFIED | PascalCase enforced for plugin names (E0300/E0350); no syntax aliases; `is_valid_pascal_case()` rejects all non-canonical forms |
| LANG-08 | 01-03, 01-04 | Type system reserves RT-safety zones in AST | SATISFIED | `AudioContext` enum on every AST node; parser initializes to `Unknown`; type checker resolves to `AudioPath`/`NonAudioPath` |
| TOOL-02 | 01-01, 01-02, 01-03, 01-04 | Compiler errors include line number, what's wrong, how to fix it | SATISFIED | `DiagnosticBag` with `span_start`/`span_end`; ariadne renders line numbers; every error has `message` + `hint`; confirmed by `rendered_output_contains_error_code_and_hint` test |
| TOOL-06 | 01-01, 01-04 | Error messages written for AI comprehension with correction hints | SATISFIED | All E0300-E0407 errors include `hint` with concrete correction (e.g., "Did you mean 'Gain'?", "Add 'input stereo' to the plugin body", "'param' is recognized Sequins syntax but not supported until Phase 4") |

**Requirement traceability from REQUIREMENTS.md:**
All Phase 1 requirements (LANG-01, LANG-02, LANG-05, LANG-06, LANG-08, TOOL-02, TOOL-06) are mapped to Phase 1 in the traceability table. No orphaned requirements found.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `crates/sequins-types/src/types.rs` | 29 | Doc comment: "placeholder for future inference" on `Type::Unknown` | Info | Not a code stub — `Unknown` is a legitimate enum variant for unresolved types; doc comment is accurate |

No code stubs, no `return null` / `return {}`, no empty handlers, no `TODO`/`FIXME` in implementation code found across any of the four crates.

### Human Verification Required

None — all success criteria can be verified programmatically. The compiler pipeline produces deterministic output that is fully captured by the snapshot tests. No visual UI, no real-time behavior, no external service integration.

### Known Limitations (Documented, Not Gaps)

**camelCase plugin names cannot produce E0350.** The lexer tokenizes `myGain` as `SnakeIdent("my") + PascalIdent("Gain")` — two tokens. The parser then reads `my` as the plugin name (lowercase → E0300) and sees `Gain` where `{` is expected (parse error). This means camelCase names produce E0300 + parser error rather than the planned E0350. This behavior is documented in the Plan 04 SUMMARY as a known limitation, the test `plugin_name_camel_case_parser_error` captures the actual behavior in a snapshot, and the error still correctly tells the AI the name is wrong. This does not block any success criterion.

### Summary: Test Run Results

```
cargo test --workspace
  sequins-diagnostics: 11 passed (4 bag, 4 json, 3 render)
  sequins-lexer:       13 passed (all snapshot)
  sequins-parser:      10 passed (all snapshot)
  sequins-types:       16 passed (13 snapshot + 3 assertion-only)
  Total:               50 passed, 0 failed

cargo clippy --workspace -- -D warnings
  Finished dev profile — no warnings
```

---

_Verified: 2026-02-17T16:00:00Z_
_Verifier: Claude (gsd-verifier)_
