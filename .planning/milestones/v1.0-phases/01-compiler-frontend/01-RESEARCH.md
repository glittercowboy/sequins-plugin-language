# Phase 1: Compiler Frontend - Research

**Researched:** 2026-02-17
**Domain:** Rust compiler frontend — lexer, parser, AST, type checker, diagnostics infrastructure
**Confidence:** HIGH (core stack verified via crates.io API and official docs), MEDIUM (newline-significant grammar patterns), HIGH (ariadne structured output)

---

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Error message voice
- Primary audience is Claude (AI) — errors optimized for machine consumption with structured output
- Every error includes a concrete suggested fix ("did you mean X?") — Claude can apply fixes without reasoning about valid alternatives
- All errors reported in a single pass (error recovery in parser) — no fix-compile-fix cycles
- Each error has a unique error code (e.g., E0012) and supports `--format=json` structured output for tooling
- Human-readable text is still present but secondary to structured metadata

#### Syntax feel
- Engineering excellence is the priority — code should impress any engineer who reads it, elegant and precise
- Curly braces for block delimiters: `plugin MyGain { ... }`
- No semicolons — newlines terminate statements (declarative DSL, one declaration per line)
- Units are type annotations in the type system: `param freq: Hz = 440` — enables type checker to catch unit mismatches
- The language should read as beautifully engineered, not dumbed-down

#### File conventions
- `.sqns` file extension confirmed
- Minimal valid file: a named plugin block with I/O declarations only (`plugin Gain { input stereo\n output stereo }`)
- One plugin per file — file name matches plugin name, unambiguous for build system
- Reserve keywords now for all known future features (import, route, test, param, filter, delay, osc, env, etc.) — prevents naming collisions across phases
- `//` line comments supported (no block comments)

#### Strictness level
- No warnings tier — everything is either a hard error or silently accepted. No ambiguity for AI.
- Accept minimal valid files — a plugin with just I/O and no processing logic is valid (codegen can generate passthrough)
- Reserved-but-unimplemented keywords produce specific "not yet" errors: `'param' is recognized Sequins syntax but not supported until Phase 4` — tells Claude exactly when the feature lands
- Naming conventions enforced: PascalCase for plugin names, snake_case for future params — error with suggestion if wrong. One canonical form.

### Claude's Discretion
- Exact error code numbering scheme
- Parser error recovery strategy (which tokens to synchronize on)
- AST node structure and internal representations
- Span propagation implementation details
- Exact set of reserved keywords beyond the obvious ones

### Deferred Ideas (OUT OF SCOPE)
None — discussion stayed within phase scope
</user_constraints>

---

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| LANG-01 | Plugin can declare metadata (name, vendor, unique ID, category) in a `plugin` block | Lexer tokenizes `plugin` keyword + PascalCase ident; parser produces PluginDecl AST node with named fields; type checker validates all required fields present |
| LANG-02 | Plugin can declare stereo audio I/O (`inputs: stereo, outputs: stereo`) | Lexer tokenizes `input`/`output` keywords + `stereo` value; parser produces IoDecl nodes; type checker validates exactly one input and one output declared |
| LANG-05 | Sample rate is a first-class value accessible in signal processing context | Lexer tokenizes `sample_rate` as a reserved identifier; type checker marks it as AudioPath-scoped, resolves to a built-in SampleRate type; no runtime value needed at Phase 1 — just that it parses and type-checks |
| LANG-06 | One canonical way to express each concept — no syntax aliases or alternate forms | Enforced in lexer (no synonymous tokens) and type checker (reject equivalent constructs with different syntax); error messages give the one canonical form |
| LANG-08 | Type system architecture reserves RT-safety zones in the AST (designed for enforcement in v1.x) | AST nodes in signal-path positions carry an `AudioContext` marker enum variant; type checker sets this marker during traversal without enforcing rules yet; enforcement added Phase 4+ |
| TOOL-02 | Compiler errors include line number, what's wrong, and how to fix it (Elm-quality) | ariadne 0.6.0 produces multi-span errors with labels and notes; DiagnosticBag collects all errors before rendering; error messages follow a template: what's wrong + what's valid + correction hint |
| TOOL-06 | Error messages are written for AI comprehension with correction hints | Each error has a unique code (E0001–E0999 Phase 1 range), a `hint` field with a correction string, and `--format=json` structured output via serde_json; human-readable text preserved but secondary |
</phase_requirements>

---

## Summary

Phase 1 builds four crates from scratch inside a Cargo workspace: `sequins-diagnostics`, `sequins-lexer`, `sequins-parser`, and `sequins-types`. The scope is deliberately narrow — by phase end, the compiler can lex, parse, and type-check a minimal Sequins file containing a plugin declaration with stereo I/O and a sample rate reference. No code generation. No SFG. Just the compiler's ability to read Sequins source and tell Claude exactly what's wrong with it.

The standard stack from prior project research is confirmed and has an important version update: chumsky has shipped a stable 0.12.0 (December 2025) that supersedes the 1.0.0-alpha.8 recommendation from January 2025. The API is the same rewrite-series (extra::Err, Rich, SimpleSpan, recover_with) — same patterns apply, just use the stable release. The logos → chumsky bridge uses the official `logos.rs` example pattern: `Token::lexer(src).spanned()` produces `(Token, Range<usize>)` pairs, which are converted to `(Token, SimpleSpan)` and wrapped in `Stream::from_iter()` for chumsky consumption. logosky 0.2.0 (updated October 2025) provides a zero-copy adapter for this if preferred over the manual stream construction.

The one non-obvious implementation challenge in Phase 1 is **newline-as-statement-terminator**. The Sequins DSL has no semicolons — newlines end declarations. This must be handled in the **lexer** (by producing `Newline` tokens rather than skipping them) and in the **parser** (by treating `Newline` as a statement terminator). Logos's `#[logos(skip)]` must NOT skip newlines — they are significant. The parser synchronizes on `}` and `Newline` tokens for error recovery.

**Primary recommendation:** Use chumsky 0.12.0 (stable), logos 0.16.1 (latest), ariadne 0.6.0, insta for snapshot tests. Bridge logos → chumsky using the official `logos.rs` example's `Stream::from_iter` pattern. Handle newlines as tokens in the lexer, not padding in the parser.

---

## Standard Stack

### Core (Phase 1 only — no codegen crates needed)

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| logos | 0.16.1 | Tokenizer — source text to token stream | Attribute-macro NFA generation; `spanned()` method pairs each token with `Range<usize>` for free; fastest Rust lexer generator; `Skip` return value for whitespace |
| chumsky | 0.12.0 | Parser combinator | **Version update from alpha.8:** 0.12.0 is the stable release of the same rewrite series; `extra::Err<Rich<...>>`, `SimpleSpan`, `recover_with`, `nested_delimiters` all present; use this instead of alpha |
| ariadne | 0.6.0 | Compiler error rendering | Same author as chumsky; `Report::build().with_code(N).with_label().with_note()` produces Elm-quality multi-span diagnostics; spans are compatible with chumsky's `SimpleSpan` |
| insta | 1.x | Snapshot testing | Standard for compiler output regression tests — token streams, AST shapes, error message text; `assert_debug_snapshot!` and `assert_snapshot!` macros; `cargo insta review` for interactive approval |
| serde + serde_json | 1.0 | JSON error output (`--format=json`) | Derive `#[derive(Serialize)]` on `Diagnostic` struct; serialize to JSON for AI tooling integration |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| logosky | 0.2.0 | Zero-copy logos → chumsky adapter | Use if the manual `Stream::from_iter` pattern in the official logos.rs example feels verbose; implements chumsky's `Input`, `ValueInput`, `SliceInput` traits for a logos token stream |
| proc-macro2 | 1.0.x | Token type shared by quote/syn (not needed Phase 1 | Don't add yet — Phase 1 has no codegen; defer to Phase 2 |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| chumsky 0.12.0 | 1.0.0-alpha.8 | alpha.8 is the prior research recommendation — now superseded by the stable 0.12.0 release in December 2025. Use 0.12.0. |
| logos | hand-rolled lexer | logos generates a DFA from attribute macros; zero benefit to hand-rolling for this domain |
| ariadne | miette | miette is more widely used generally; ariadne has better multi-span rendering and is designed to pair with chumsky; ariadne is correct choice here |
| ariadne | codespan-reporting | ariadne supersedes codespan-reporting with better multi-label rendering; codespan-reporting is older prior art |

**Installation (workspace Cargo.toml):**

```toml
# Workspace root Cargo.toml
[workspace]
members = [
    "crates/sequins-diagnostics",
    "crates/sequins-lexer",
    "crates/sequins-parser",
    "crates/sequins-types",
]
resolver = "2"

[workspace.dependencies]
logos       = "0.16"
chumsky     = "0.12"
ariadne     = "0.6"
serde       = { version = "1.0", features = ["derive"] }
serde_json  = "1.0"
insta       = "1"

# Per-crate usage (inherit from workspace):
# [dependencies]
# logos = { workspace = true }
```

---

## Architecture Patterns

### Recommended Crate Structure (Phase 1 only)

```
sequins/                              # workspace root
├── Cargo.toml                        # [workspace] — members + shared deps
├── Cargo.lock                        # checked in — deterministic builds
├── crates/
│   ├── sequins-diagnostics/          # First to build — no other crate deps
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── diagnostic.rs         # Diagnostic { code, span, message, hint, severity }
│   │       ├── bag.rs                # DiagnosticBag — collects, never panics on error
│   │       ├── render.rs             # ariadne integration — renders to stdout or String
│   │       └── json.rs               # --format=json output via serde_json
│   │
│   ├── sequins-lexer/                # Depends on sequins-diagnostics
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── token.rs              # Token enum with #[derive(Logos)]
│   │       └── lexer.rs             # lex() fn: &str → Vec<(Token, SimpleSpan)>
│   │
│   ├── sequins-parser/               # Depends on sequins-lexer, sequins-diagnostics
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── ast.rs                # AST node definitions
│   │       └── parser.rs            # parse() fn: token stream → Ast + DiagnosticBag
│   │
│   └── sequins-types/                # Depends on sequins-parser, sequins-diagnostics
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs
│           ├── types.rs              # Type enum: Stereo, SampleRate, PluginMeta, ...
│           ├── context.rs            # AudioContext marker enum (RT-safety zone placeholder)
│           └── checker.rs           # type_check() fn: Ast → TypedAst + DiagnosticBag
```

### Pattern 1: DiagnosticBag — Collect, Never Abort

**What:** A shared mutable bag that every phase writes errors into. Phases return `Option<Output>` (None if the phase produced errors that prevent downstream progress). CLI renders the bag once at the end.

**Why this matters for Phase 1:** The CONTEXT.md locked decision "all errors reported in a single pass" requires this architecture. Without it, the parser stops at the first error and Claude has to fix-compile-fix cyclically.

```rust
// sequins-diagnostics/src/bag.rs
#[derive(Debug)]
pub struct DiagnosticBag {
    diagnostics: Vec<Diagnostic>,
}

impl DiagnosticBag {
    pub fn new() -> Self { Self { diagnostics: Vec::new() } }

    pub fn error(&mut self, code: ErrorCode, span: SimpleSpan, message: impl Into<String>, hint: impl Into<String>) {
        self.diagnostics.push(Diagnostic {
            code,
            severity: Severity::Error,
            span,
            message: message.into(),
            hint: hint.into(),
        });
    }

    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(|d| d.severity == Severity::Error)
    }

    pub fn render_text(&self, src: &str, filename: &str) -> Result<(), Box<dyn std::error::Error>> {
        // ariadne rendering — see Code Examples section
    }

    pub fn render_json(&self) -> String {
        serde_json::to_string_pretty(&self.diagnostics).unwrap()
    }
}
```

### Pattern 2: Logos Token Enum with Newline as Significant Token

**What:** In Sequins, newlines terminate statements. Logos must NOT skip newlines — they must be produced as `Token::Newline` variants. Whitespace other than newlines is skipped.

**Critical decision:** The `#[logos(skip)]` attribute applies to spaces and tabs only. `\n` produces `Token::Newline`. This is the lexer's responsibility, not the parser's.

```rust
// sequins-lexer/src/token.rs
use logos::Logos;

#[derive(Logos, Debug, Clone, PartialEq)]
#[logos(skip r"[ \t]+")] // Skip spaces and tabs ONLY — NOT newlines
pub enum Token {
    // Significant whitespace
    #[token("\n")]
    Newline,

    // Keywords
    #[token("plugin")]
    Plugin,
    #[token("input")]
    Input,
    #[token("output")]
    Output,
    #[token("stereo")]
    Stereo,
    #[token("sample_rate")]
    SampleRate,

    // Reserved-but-unimplemented (Phase 1 scope)
    // These lex successfully but type checker rejects with "not yet" error
    #[token("param")]
    Param,
    #[token("filter")]
    Filter,
    #[token("delay")]
    Delay,
    #[token("osc")]
    Osc,
    #[token("env")]
    Env,
    #[token("route")]
    Route,
    #[token("import")]
    Import,
    #[token("test")]
    Test,

    // Delimiters
    #[token("{")]
    LBrace,
    #[token("}")]
    RBrace,
    #[token(":")]
    Colon,

    // Line comments — skip entirely (no block comments per CONTEXT.md)
    #[regex(r"//[^\n]*")]
    Comment,  // Could also be skipped via logos(skip) — see note below

    // Identifiers (matched after keywords due to priority)
    #[regex(r"[A-Z][a-zA-Z0-9]*")]   // PascalCase — plugin names
    PascalIdent,
    #[regex(r"[a-z][a-z0-9_]*")]      // snake_case — future params, values
    SnakeIdent,

    // Numbers (for metadata values)
    #[regex(r"[0-9]+")]
    Integer,

    // String literals (for metadata: vendor name, etc.)
    #[regex(r#""[^"]*""#)]
    StringLit,

    // Error token — logos error recovery
    Error,
}
```

**Note on comments:** `#[regex(r"//[^\n]*")]` without a skip rule produces a `Comment` token. This can be either produced as a token (and filtered in the parser) or skipped via `#[logos(skip r"//[^\n]*")]`. Using the token variant lets the parser emit better errors if a comment appears mid-statement. Recommendation: produce the token, filter in parser.

### Pattern 3: Logos → Chumsky Bridge

**What:** Convert the logos token stream to a chumsky-compatible `Stream` via the official pattern from `chumsky/examples/logos.rs`.

**Source:** https://github.com/zesterer/chumsky/blob/main/examples/logos.rs (HIGH confidence — official example, confirmed exists)

```rust
// sequins-lexer/src/lexer.rs
use logos::Logos;
use chumsky::input::Stream;
use chumsky::prelude::*;
use crate::token::Token;

pub fn lex(src: &str) -> impl chumsky::input::ValueInput<'_, Token = Token, Span = SimpleSpan> {
    let token_iter = Token::lexer(src)
        .spanned()
        .map(|(tok, span)| match tok {
            Ok(tok) => (tok, span.into()),
            Err(()) => (Token::Error, span.into()), // logos errors → Error token
        });

    Stream::from_iter(token_iter)
        .map((0..src.len()).into(), |(t, s): (Token, SimpleSpan)| (t, s))
}
```

This produces a chumsky-compatible stream where each element is `(Token, SimpleSpan)`. The parser then takes `I: ValueInput<'_, Token = Token, Span = SimpleSpan>` as its input type.

### Pattern 4: Parser Structure for Block Grammar

**What:** Recursive descent for declarations, `just(Token::Newline)` as statement terminator. The plugin block uses `nested_delimiters` for error recovery inside `{...}`.

```rust
// sequins-parser/src/parser.rs
use chumsky::prelude::*;
use crate::ast::*;
use sequins_lexer::token::Token;

pub fn parser<'src>()
    -> impl Parser<'src, impl ValueInput<'src, Token = Token, Span = SimpleSpan>, Ast, extra::Err<Rich<'src, Token>>>
{
    // PascalCase identifier for plugin names
    let pascal_ident = select! { Token::PascalIdent => () }
        .map_with(|_, e| e.span());

    // I/O declaration: "input stereo" or "output stereo"
    let io_decl = choice((
        just(Token::Input).then(just(Token::Stereo)).map(|_| IoKind::Input),
        just(Token::Output).then(just(Token::Stereo)).map(|_| IoKind::Output),
    ))
    .then_ignore(just(Token::Newline).or_not())
    .map_with(|kind, e| IoDecl { kind, span: e.span() });

    // Plugin body: one or more declarations separated by newlines
    let plugin_body = io_decl
        .repeated()
        .at_least(1)
        .collect::<Vec<_>>()
        .recover_with(nested_delimiters(
            Token::LBrace,
            Token::RBrace,
            [],
            |span| vec![], // Empty body on recovery
        ));

    // Plugin declaration: "plugin PascalName { ... }"
    let plugin_decl = just(Token::Plugin)
        .ignore_then(pascal_ident)
        .then(plugin_body.delimited_by(
            just(Token::LBrace).padded_by(just(Token::Newline).repeated()),
            just(Token::RBrace),
        ))
        .map_with(|(name_span, body), e| PluginDecl {
            name: name_span,
            body,
            span: e.span(),
        });

    plugin_decl
        .map(Ast::Plugin)
        .recover_with(skip_then_retry_until(any().ignored(), end()))
}
```

### Pattern 5: AST with AudioContext Marker (LANG-08)

**What:** AST nodes that appear in "signal processing context" positions carry an `AudioContext` marker. Phase 1 marks nodes but does NOT enforce any rules — that's Phase 4. The marker is the reserved zone.

**Why it must be in Phase 1:** The CONTEXT.md decision locks LANG-08 to Phase 1. If the AST is designed without these markers, Phase 4 cannot add RT-safety enforcement without restructuring the entire AST.

```rust
// sequins-parser/src/ast.rs
use chumsky::span::SimpleSpan;

/// Marks whether an AST node is in the audio-thread execution context.
/// Phase 1: set by the parser/type checker but rules NOT enforced.
/// Phase 4: type checker will enforce RT-safety rules against this marker.
#[derive(Debug, Clone, PartialEq)]
pub enum AudioContext {
    /// Node is in the audio processing path (signal graph context)
    AudioPath,
    /// Node is NOT in the audio processing path (init, metadata, etc.)
    NonAudioPath,
    /// Context not yet determined (set during type checking)
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum IoKind { Input, Output }

#[derive(Debug, Clone, PartialEq)]
pub struct IoDecl {
    pub kind: IoKind,
    pub span: SimpleSpan,
    pub audio_context: AudioContext, // Always AudioPath for I/O declarations
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginDecl {
    pub name: SimpleSpan,  // span into source for the name
    pub name_str: String,  // actual name text
    pub body: Vec<IoDecl>,
    pub span: SimpleSpan,
    pub audio_context: AudioContext, // NonAudioPath — metadata context
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ast {
    Plugin(PluginDecl),
}
```

### Pattern 6: Error Code Numbering Scheme

**What:** CONTEXT.md leaves this to Claude's discretion. Recommendation: Phase-prefixed numeric codes.

```
E0001–E0099: Lexer errors (unrecognized character, invalid token)
E0100–E0299: Parser errors (missing delimiter, unexpected token, invalid syntax)
E0300–E0499: Type checker errors (missing required field, naming convention, reserved keyword)
E0500–E0699: Reserved for future phases (not emitted in Phase 1)

Reserved keyword "not yet" errors: E0400–E0449
  E0400: 'param' is Phase 4 syntax
  E0401: 'filter' is Phase 4 syntax
  E0402: 'delay' is Phase 4 syntax
  E0403: 'osc' is Phase 4 syntax
  E0404: 'env' is Phase 4 syntax
  E0405: 'route' is Phase 4 syntax
  E0406: 'import' is reserved for future use
  E0407: 'test' is Phase 3 syntax
```

### Pattern 7: JSON Error Output Structure

```rust
// sequins-diagnostics/src/diagnostic.rs
use serde::{Serialize, Deserialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: String,         // "E0301"
    pub severity: String,     // "error" (no warnings tier per CONTEXT.md)
    pub file: String,         // "Gain.sqns"
    pub line: usize,          // 1-indexed
    pub column: usize,        // 1-indexed
    pub span_start: usize,    // byte offset
    pub span_end: usize,      // byte offset
    pub message: String,      // human-readable "Plugin name 'gain' must be PascalCase"
    pub hint: String,         // correction: "Did you mean 'Gain'?"
    pub phase: String,        // "lexer" | "parser" | "type_checker"
}

// CLI usage:
// sequins check Gain.sqns --format=json
// → { "diagnostics": [...], "error_count": 1, "file": "Gain.sqns" }
```

### Anti-Patterns to Avoid

- **Skip newlines in logos:** `#[logos(skip r"[ \t\n]+")] ` is wrong — Sequins newlines are statement terminators, not whitespace. Skip only `[ \t]+`.
- **Parse directly from `&str` in chumsky:** Use the logos bridge. Parsing character-by-character loses the ability to test the lexer independently.
- **Return `Result<Ast, Error>` from parse():** Return `(Option<Ast>, DiagnosticBag)` — the bag carries errors and parse() returns Some(ast) even with errors if recovery succeeded.
- **Panic or `.unwrap()` in any phase:** All phases receive `&mut DiagnosticBag`. Push errors, return None, never panic.
- **Mixing AudioContext logic with parsing:** The parser sets `AudioContext::Unknown` on all nodes. The type checker resolves to AudioPath or NonAudioPath. Keep this separate.

---

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Token DFA | Custom character-by-character tokenizer | logos 0.16.1 | logos generates an NFA/DFA at compile time via attributes; correct and faster than any hand-rolled version |
| Error recovery | Custom "skip to next valid token" logic | chumsky's `recover_with(nested_delimiters(...))` and `skip_then_retry_until(...)` | chumsky's recovery is battle-tested; hand-rolled recovery almost always misses edge cases |
| Error rendering | String formatting with ANSI codes | ariadne 0.6.0 | Multi-span rendering, color, notes, and labels are non-trivial; ariadne handles line/column math, terminal width, and Unicode correctly |
| Snapshot test assertions | `assert_eq!(format!("{:?}", ast), "...")` | insta's `assert_debug_snapshot!` | insta stores snapshots as files, diffs on change, and has interactive review; manual string comparison breaks on any minor AST change |
| JSON serialization | Manual `format!("{{{}}}", ...)` for error JSON | serde + serde_json | Type-safe serialization; impossible to produce malformed JSON; free from adding `#[derive(Serialize)]` |

**Key insight:** Every item in this table looks simple until it hits an edge case. ariadne's multi-span rendering handles the case where two errors point to the same line correctly. insta's snapshot approval handles the case where an AST change is intentional. Use the libraries.

---

## Common Pitfalls

### Pitfall 1: Skipping Newlines Makes Them Unavailable as Statement Terminators

**What goes wrong:** `#[logos(skip r"[ \t\n\f]+")]` is logos's default example — it skips ALL whitespace including newlines. For Sequins, this means the parser never sees newline tokens and cannot use them as statement terminators.

**Why it happens:** Every logos tutorial uses the skip-all-whitespace pattern. It's the right default for most languages that use semicolons or braces for statement termination.

**How to avoid:** Use `#[logos(skip r"[ \t]+")]` — skip only horizontal whitespace. Produce `Token::Newline` for `\n`. The parser filters multiple consecutive newlines and ignores trailing newlines.

**Warning signs:** Parser accepts multi-statement-per-line programs. `plugin Gain { input stereo output stereo }` on one line parses the same as the multi-line form. Reject this — one declaration per line is the rule.

### Pitfall 2: chumsky 1.0.0-alpha.8 vs. 0.12.0 Confusion

**What goes wrong:** The prior project research (STACK.md, SUMMARY.md) recommends chumsky 1.0.0-alpha.8. That was the latest at research time (January 2025). Since then, chumsky shipped a stable 0.12.0 (December 2025) in the same API lineage.

**Why it happens:** The version numbers are confusing — 0.12.0 is "newer" than 1.0.0-alpha.8 despite the lower major version number. chumsky's versioning reflects that the 0.x stable track and 1.0.x pre-release track are converging.

**How to avoid:** Use `chumsky = "0.12"` in Cargo.toml. The API (extra::Err, Rich, SimpleSpan, recover_with, nested_delimiters) is identical to alpha.8. The official chumsky examples (logos.rs) work with 0.12.0.

**Warning signs:** `cargo add chumsky` installs 0.12.0. If you specify `chumsky = "1.0.0-alpha.8"` explicitly, you get the older pre-release. Don't do that.

### Pitfall 3: PascalCase Validation via Regex Is Fragile

**What goes wrong:** Trying to match PascalCase names with a regex in the lexer (`[A-Z][a-zA-Z0-9]*`) will produce valid tokens for `GAin` or `GAIN`. Type-level validation is needed.

**Why it happens:** It's tempting to use the lexer to enforce naming conventions. But the lexer operates character by character — it can distinguish "starts with uppercase" from "starts with lowercase" but not "is idiomatic PascalCase."

**How to avoid:** The lexer produces `PascalIdent` for `[A-Z][a-zA-Z0-9]*`. The type checker validates it is actual PascalCase (each word starts uppercase, rest lowercase) and emits E0350 if not. The type checker has the full name string and can reason about it.

**Warning signs:** `GAIN` or `gaIn` parse successfully through the type checker. Add a specific test for this.

### Pitfall 4: Reserved Keywords That Are Valid Identifiers

**What goes wrong:** The CONTEXT.md decision locks reserved keywords like `param`, `filter`, `delay` to produce "not yet" errors. If these are lexed as `SnakeIdent` rather than dedicated keyword tokens, the type checker can't distinguish them from ordinary identifiers.

**Why it happens:** The natural pattern is: lex `param` as `SnakeIdent("param")`, check the string value in the type checker. But this produces a confusing error ("unexpected identifier 'param'") instead of ("'param' is Sequins syntax supported in Phase 4").

**How to avoid:** Give every reserved keyword its own `Token` variant (as shown in the Token enum above). The parser produces `ParseError::ReservedKeyword { keyword: Token::Param, available_in: "Phase 4" }` when it encounters these in unexpected positions.

**Warning signs:** The reserved keyword `param` appears in user source and the error says "unexpected identifier" rather than "recognized syntax, not yet available."

### Pitfall 5: No Error Recovery Means One Error Per Compile

**What goes wrong:** A parser that aborts on the first error forces Claude into a fix-compile-fix cycle even when multiple errors exist in the same file. The CONTEXT.md decision locked "all errors reported in a single pass."

**Why it happens:** The natural chumsky pattern (`just(Token::Plugin).then(...).parse(input)`) returns `Err` on first failure. Without explicit `recover_with(...)` combinator usage, the parser stops.

**How to avoid:** Every block-level parser combinator must use `recover_with(nested_delimiters(...))`. The outer plugin parser must use `recover_with(skip_then_retry_until(..., end()))`. The token synchronization points are `Token::Newline` and `Token::RBrace`.

**Warning signs:** A Sequins file with two errors only reports one. Insert two separate errors in a test fixture and verify both appear in the DiagnosticBag.

### Pitfall 6: Span Propagation Breaks at Phase Boundaries

**What goes wrong:** The lexer produces byte-offset spans. The parser produces AST nodes with those spans. The type checker produces new errors — but if the type checker creates errors with made-up spans (e.g., `0..0`), the ariadne rendering points at the wrong location.

**Why it happens:** The type checker doesn't have direct access to the source text — it walks the AST, which carries spans. If any AST node loses its span (set to `0..0` or `SimpleSpan::zero()`), the error location is wrong.

**How to avoid:** Every AST node carries a `span: SimpleSpan` field. The parser uses `.map_with(|node, e| Node { ..., span: e.span() })` consistently. The type checker passes the AST node's span to `DiagnosticBag::error(code, node.span, ...)`. Never construct a `SimpleSpan` from scratch in the type checker.

**Warning signs:** Error messages point to line 1, column 0 for errors that should point elsewhere. Write a test: introduce an error on line 5, verify the diagnostic span matches line 5.

---

## Code Examples

Verified patterns from official sources:

### Lexer: Full Minimal Token Enum

```rust
// Source: logos official docs + CONTEXT.md decisions
use logos::Logos;

#[derive(Logos, Debug, Clone, PartialEq)]
#[logos(skip r"[ \t]+")] // Spaces and tabs only — NOT newlines
#[logos(skip r"//[^\n]*")] // Line comments skipped at lexer level
pub enum Token {
    // Statement terminator
    #[token("\n")]
    Newline,

    // Phase 1 keywords
    #[token("plugin")]  Plugin,
    #[token("input")]   Input,
    #[token("output")]  Output,
    #[token("stereo")]  Stereo,
    #[token("sample_rate")] SampleRate,

    // Reserved for future phases (lex OK, type checker rejects)
    #[token("param")]   Param,
    #[token("filter")]  Filter,
    #[token("delay")]   Delay,
    #[token("osc")]     Osc,
    #[token("env")]     Env,
    #[token("route")]   Route,
    #[token("import")]  Import,
    #[token("test")]    Test,

    // Delimiters
    #[token("{")]  LBrace,
    #[token("}")]  RBrace,
    #[token(":")]  Colon,

    // Identifiers (checked after keywords — logos priority handles this)
    #[regex(r"[A-Z][a-zA-Z0-9]*")]  PascalIdent,
    #[regex(r"[a-z][a-z0-9_]*")]    SnakeIdent,

    // Values
    #[regex(r"[0-9]+")]             Integer,
    #[regex(r#""[^"]*""#)]          StringLit,

    // Error recovery token
    Error,
}
```

### Logos → Chumsky Bridge

```rust
// Source: https://github.com/zesterer/chumsky/blob/main/examples/logos.rs
// Adapted for Sequins Token type
use logos::Logos;
use chumsky::input::Stream;
use chumsky::prelude::SimpleSpan;
use crate::token::Token;

pub type TokenStream<'src> = Stream<
    std::iter::Map<
        logos::SpannedIter<'src, Token>,
        impl FnMut((Result<Token, ()>, std::ops::Range<usize>)) -> (Token, SimpleSpan),
    >,
>;

pub fn lex(src: &str) -> TokenStream<'_> {
    let token_iter = Token::lexer(src)
        .spanned()
        .map(|(tok, span)| match tok {
            Ok(tok) => (tok, span.into()),
            Err(()) => (Token::Error, span.into()),
        });

    Stream::from_iter(token_iter)
        .map((0..src.len()).into(), |(t, s)| (t, s))
}
```

### Ariadne Error Rendering from DiagnosticBag

```rust
// Source: https://github.com/zesterer/ariadne — README example adapted
use ariadne::{Color, ColorGenerator, Label, Report, ReportKind, Source};

impl DiagnosticBag {
    pub fn render_text(&self, src: &str, filename: &str) -> std::io::Result<()> {
        let mut colors = ColorGenerator::new();

        for diag in &self.diagnostics {
            let color = colors.next();
            Report::build(ReportKind::Error, (filename, diag.span_start..diag.span_start))
                .with_code(&diag.code)
                .with_message(&diag.message)
                .with_label(
                    Label::new((filename, diag.span_start..diag.span_end))
                        .with_message(&diag.hint)
                        .with_color(color),
                )
                .with_note(format!("Hint: {}", diag.hint))
                .finish()
                .print((filename, Source::from(src)))?;
        }
        Ok(())
    }
}
```

### insta Snapshot Tests for Compiler Output

```rust
// sequins-lexer/tests/snapshots.rs
// Source: https://github.com/mitsuhiko/insta — README

#[test]
fn test_minimal_valid_plugin_tokens() {
    let src = r#"plugin Gain {
    input stereo
    output stereo
}"#;
    let tokens: Vec<_> = sequins_lexer::lex(src).collect();
    insta::assert_debug_snapshot!(tokens);
    // On first run: creates tests/snapshots/test_minimal_valid_plugin_tokens.snap
    // On subsequent runs: compares against saved snapshot
    // Diff review: cargo insta review
}

#[test]
fn test_error_messages_snapshot() {
    let src = "plugin gain { input stereo\n output stereo\n}";
    let (_, bag) = sequins_types::check(src, "gain.sqns");
    insta::assert_snapshot!(bag.render_json());
    // Locks the exact JSON error output including code, message, hint, span
}
```

### Minimal Valid Sequins File (Phase 1)

Per CONTEXT.md: minimal valid file is `plugin Gain { input stereo\n output stereo }`.

```
plugin Gain {
    input stereo
    output stereo
}
```

This file must parse and type-check successfully in Phase 1. The `sample_rate` identifier can appear in the plugin body but is a no-op in Phase 1 (marked AudioPath, type SampleRate, no enforcement).

---

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| chumsky 1.0.0-alpha.8 | chumsky 0.12.0 (stable) | December 2025 | Use the stable release; same API, no alpha risk; logosky 0.2.0 compatible |
| chumsky 0.9.x | chumsky 0.10+ rewrite | March 2025 | Complete API break; 0.9 is dead; use 0.10+ lineage (which includes 0.12) |
| codespan-reporting | ariadne | 2022+ | ariadne supersedes codespan-reporting with better multi-label rendering |
| vst-rs | nih-plug | 2021+ | Not relevant to Phase 1 but document: vst-rs is dead, nih-plug is the standard |
| logos 0.13 | logos 0.16.1 | January 2026 | 0.16.1 latest; requires Rust 1.80+; same attribute API, incremental improvements |

**Deprecated/outdated:**
- chumsky 0.9.x: Pre-rewrite version — completely different API, no error recovery, do not use
- codespan-reporting: Superseded by ariadne — older, less capable multi-span rendering
- nom for language parsing: Wrong tool for DSL with rich error requirements

---

## Open Questions

1. **Comment token handling: skip at lexer vs. produce token**
   - What we know: logos can skip `//[^\n]*` via `#[logos(skip r"//[^\n]*")]` or produce `Token::Comment`
   - What's unclear: If comments are skipped at lexer level, they're invisible to the parser (which is fine for Phase 1 since `//` comments are valid anywhere). If produced as tokens, the parser must handle them explicitly everywhere.
   - Recommendation: Skip at lexer level (`#[logos(skip r"//[^\n]*")]`). Phase 1 has no need to preserve comment content. This simplifies the parser significantly.

2. **Multiple consecutive newlines: how many to require**
   - What we know: The parser uses `Token::Newline` as a statement terminator. But what about blank lines between declarations?
   - What's unclear: Should `plugin Gain {\n\n    input stereo\n\n    output stereo\n}` parse? The extra blank lines are `Token::Newline` sequences.
   - Recommendation: The parser accepts `just(Token::Newline).repeated().at_least(1)` between and after declarations. This naturally handles blank lines.

3. **`sample_rate` in Phase 1: how deep does parsing go**
   - What we know: LANG-05 requires sample rate to be "accessible in signal processing context." In Phase 1, there's no signal processing — just the plugin declaration with I/O.
   - What's unclear: Does `sample_rate` need to appear in a Phase 1 test? Or is it just reserved as a keyword that type-checks correctly?
   - Recommendation: `sample_rate` is a reserved keyword in Phase 1 (lexes as `Token::SampleRate`). A test verifies it doesn't cause a parse error when referenced in the plugin body. Type checker marks it `AudioContext::AudioPath` and type `SampleRate`. No enforcement. This satisfies LANG-05 at the structural level without needing signal routing.

4. **logosky vs. manual Stream::from_iter**
   - What we know: logosky 0.2.0 (October 2025) provides a zero-copy adapter. The official chumsky logos example provides a manual bridge.
   - What's unclear: Whether logosky 0.2.0 is compatible with chumsky 0.12.0 (research confirmed logosky was updated October 2025, chumsky 0.12.0 released December 2025 — slight timing gap).
   - Recommendation: Use the manual `Stream::from_iter` pattern from the official chumsky logos example. It's 8 lines of code, fully understood, and has no external dependency risk. If logosky compatibility with 0.12.0 is confirmed, it can be adopted later.

---

## Sources

### Primary (HIGH confidence)
- crates.io API — logos 0.16.1 (published 2026-01-30): verified current version
- crates.io API — chumsky 0.12.0 (published 2025-12-15): **version update from prior research**; confirmed stable
- crates.io API — ariadne 0.6.0: confirmed current
- crates.io API — logosky 0.2.0 (published 2025-10-20): confirmed current
- Context7 / logos official docs (logos.maciej.codes): span tracking, skip attributes, token enum patterns
- Context7 / chumsky (zesterer/chumsky): error recovery, Rich error type, nested_delimiters, SimpleSpan
- Context7 / ariadne (zesterer/ariadne): Report::build, with_code, with_label, with_note API
- Context7 / insta (mitsuhiko/insta): assert_debug_snapshot!, assert_snapshot! macros
- https://github.com/zesterer/chumsky/blob/main/examples/logos.rs — official logos bridge pattern (confirmed exists via WebFetch)

### Secondary (MEDIUM confidence)
- Prior project research (STACK.md, ARCHITECTURE.md, SUMMARY.md) — 2026-02-17, comprehensive; main update needed is chumsky version
- WebSearch results confirming logosky as zero-copy logos→chumsky adapter
- WebSearch results confirming chumsky 0.12.0 is in the same rewrite lineage as 0.10.x and 1.0.0-alpha

### Tertiary (LOW confidence)
- Exact logosky 0.2.0 ↔ chumsky 0.12.0 compatibility — timing gap (Oct 2025 vs Dec 2025); not directly verified; manual bridge pattern recommended as fallback

---

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — versions verified via crates.io API as of 2026-02-17; one important version update (chumsky 1.0.0-alpha.8 → 0.12.0)
- Architecture patterns: HIGH — DiagnosticBag, lexer bridge, parser structure all backed by official examples and prior project research
- Newline-as-terminator: MEDIUM — pattern is correct (produce Token::Newline, not skip) but no chumsky official example uses this exact pattern; recommended approach is sound
- JSON output format: HIGH — serde_json `#[derive(Serialize)]` is standard Rust practice
- Pitfalls: HIGH — backed by prior project research which was comprehensive; Phase 1-specific pitfalls added here

**Research date:** 2026-02-17
**Valid until:** 2026-03-17 (logos and chumsky are active crates; check for 0.13/1.0 releases within 30 days)
