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

    // --- Phase 4 block keywords ---
    // These introduce the params and process blocks in Phase 4 grammar.
    #[token("process")]
    Process,

    #[token("params")]
    Params,

    // let keyword for named bus bindings: `let dry = input`
    #[token("let")]
    Let,

    // --- Active keywords (Phase 4) ---
    // Previously reserved — now fully active in Phase 4 grammar.
    // param/filter/delay/osc/env are parsed in process and params blocks.
    // route and import remain reserved (future phases).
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

    // --- Phase 8 active keywords ---
    // feedback(binding_name): reads prev-cycle output of a named bus (ROUTE-05).
    // dc_blocker: explicit DC offset removal filter — must be placed before SnakeIdent regex.
    //
    // dc_blocker contains an underscore, so it would match SnakeIdent normally.
    // We must list it as a token BEFORE the SnakeIdent regex to get priority.
    // logos matches literals before regex patterns when they appear first.
    #[token("feedback")]
    Feedback,

    #[token("dc_blocker")]
    DcBlocker,

    // --- Phase 9 active keywords ---
    // latency: N — static latency declaration for DAW delay compensation (TOOL-07).
    // Must be placed before SnakeIdent regex to prevent "latency" from lexing as SnakeIdent.
    #[token("latency")]
    Latency,

    // NOTE: `lfo` is intentionally NOT a keyword token. It is parsed as a SnakeIdent
    // (same pattern as `gain`, `adsr`). This allows `lfo` to be used as a let binding
    // name in process blocks (e.g., `let lfo = osc sine(...)`).

    // --- Still reserved keywords (future phases) ---
    // These lex successfully but are not yet active grammar.
    #[token("route")]
    Route,

    #[token("import")]
    Import,

    // --- Phase 4 routing operator ---
    // Arrow `->` is the signal routing operator: `input -> gain(0.5) -> output`.
    // Must be placed before any single-char rules that could conflict.
    // There is no minus token in Sequins (all parameter values are non-negative),
    // so `->` is unambiguous with `-` + `>`.
    #[token("->")]
    Arrow,

    // --- Phase 4 range operator ---
    // DotDot `..` is used in range syntax: `[20..20000]`.
    // Must be placed BEFORE Dot so logos matches `..` over two consecutive `.`.
    #[token("..")]
    DotDot,

    // --- Delimiters ---
    #[token("{")]
    LBrace,

    #[token("}")]
    RBrace,

    #[token("[")]
    LBracket,

    #[token("]")]
    RBracket,

    // Parentheses for DSP primitive arguments: `gain(0.5)`, `filter lp(freq: cutoff)`
    #[token("(")]
    LParen,

    #[token(")")]
    RParen,

    #[token(",")]
    Comma,

    #[token("=")]
    Eq,

    #[token(":")]
    Colon,

    // Dot for channel access: `input.left`, `input.right`
    // Placed AFTER DotDot so `..` matches as DotDot, not two Dots.
    #[token(".")]
    Dot,

    // --- Identifiers ---
    // logos matches longer/literal patterns first, so keywords above win over these regexes.
    // PascalCase: plugin names (e.g., "Gain", "MyEQ"), also unit types like "Hz"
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
    //
    // NOTE: requires at least one digit AFTER the decimal point ([0-9]+)
    // so that "20..20000" lexes as Integer DotDot Integer (not Float("20.") Dot Integer).
    // This means bare trailing floats like "20." are NOT valid — use "20.0" instead.
    #[regex(r"[0-9]+\.[0-9]+([eE][+-]?[0-9]+)?")]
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
