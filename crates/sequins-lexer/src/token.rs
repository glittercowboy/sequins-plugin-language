// Token enum for the Sequins lexer.
//
// Derives logos::Logos to generate a deterministic finite automaton (DFA) at compile time.
// Keywords are matched before identifiers due to logos's priority system (longer/literal matches win).
//
// Skip rules:
//   [ \t]+      — horizontal whitespace only (NOT newlines — newlines are statement terminators)
//   //[^\n]*    — line comments skipped entirely at lexer level (no Comment token)
//
// Newlines are significant: they terminate declarations. The parser uses Token::Newline
// as a statement terminator. Skipping newlines would break the grammar.

use logos::Logos;

#[derive(Logos, Debug, Clone, PartialEq)]
#[logos(skip r"[ \t]+")] // Skip horizontal whitespace only — NOT newlines
#[logos(skip(r"//[^\n]*", allow_greedy = true))] // Skip line comments at lexer level (no Comment token emitted)
pub enum Token {
    // --- Significant whitespace ---
    // Newlines terminate declarations (no semicolons in Sequins)
    #[token("\n")]
    Newline,

    // --- Phase 1 keywords ---
    #[token("plugin")]
    Plugin,

    #[token("input")]
    Input,

    #[token("output")]
    Output,

    #[token("stereo")]
    Stereo,

    // sample_rate is a first-class keyword (LANG-05)
    // Must be matched before SnakeIdent regex to avoid tokenizing as snake_case ident
    #[token("sample_rate")]
    SampleRate,

    // --- Phase 3 keywords ---
    // test is the keyword for test block declarations
    #[token("test")]
    Test,

    // --- Reserved keywords (future phases) ---
    // These lex successfully. The type checker emits a "not yet" error (E0400-E0406)
    // when encountered in any position. Giving them dedicated variants enables precise
    // error messages: "'param' is Sequins syntax supported in Phase 4" instead of
    // "unexpected identifier".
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

    // --- Delimiters ---
    #[token("{")]
    LBrace,

    #[token("}")]
    RBrace,

    #[token("[")]
    LBracket,

    #[token("]")]
    RBracket,

    #[token(",")]
    Comma,

    #[token("=")]
    Eq,

    #[token(":")]
    Colon,

    // --- Identifiers ---
    // logos matches longer/literal patterns first, so keywords above win over these regexes.
    // PascalCase: plugin names (e.g., "Gain", "MyEQ")
    #[regex(r"[A-Z][a-zA-Z0-9]*")]
    PascalIdent,

    // snake_case: test block keywords, param names, built-in values (e.g., "signal_nonzero")
    // Note: underscore-only or trailing-underscore idents are intentionally excluded
    #[regex(r"[a-z][a-z0-9_]*")]
    SnakeIdent,

    // --- Values ---
    // Float literals: 1.0, 0.5, 1e-6, 1.5e-3 (used in output_matches_reference tolerance)
    // Must be matched before Integer to avoid "1" in "1.0" tokenizing as Integer.
    // Supports: decimal (1.0), scientific (1e-6), decimal+scientific (1.5e-3)
    #[regex(r"[0-9]+\.[0-9]*([eE][+-]?[0-9]+)?")]
    #[regex(r"[0-9]+[eE][+-]?[0-9]+")]
    Float,

    // Integer literals (e.g., 44100 for sample rate metadata)
    #[regex(r"[0-9]+")]
    Integer,

    // String literals (e.g., "Acme Audio" for vendor metadata)
    // Does not support escape sequences in Phase 1 — raw content between quotes
    #[regex(r#""[^"]*""#)]
    StringLit,

    // --- Error recovery ---
    // logos produces this variant when no pattern matches a character.
    // The lexer maps logos's Err(()) to Token::Error, preserving the span.
    // This prevents lexer panics and lets the parser emit a proper diagnostic.
    Error,
}
