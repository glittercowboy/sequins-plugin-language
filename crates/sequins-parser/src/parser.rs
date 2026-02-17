// Sequins parser: converts a token stream into an AST.
//
// Uses chumsky 0.12 parser combinators with error recovery.
// Key design decisions:
//  - parse() returns (Option<Ast>, DiagnosticBag) — always returns all errors
//  - Error recovery: recover_with() inside plugin blocks; parser never panics
//  - Newlines are statement terminators — Token::Newline separates declarations
//  - AudioContext::Unknown on all produced nodes — type checker resolves in Plan 04
//  - Error codes E0100-E0299 (parser range per error scheme from Plan 01)
//
// Two-stage parse strategy:
//  1. parser_raw() builds a chumsky parser that returns (name_span, body, total_span)
//     — raw data without requiring access to `src` inside parser closures.
//  2. parse() calls parser_raw(), then extracts `name` string from `src` using name_span.
//  This avoids the closure lifetime/capture issue of threading `src` into map_with.

use chumsky::error::RichPattern;
use chumsky::prelude::*;
use chumsky::input::ValueInput;

use sequins_diagnostics::{DiagnosticBag, Phase};
use sequins_lexer::Token;

use crate::ast::{Ast, AudioContext, IoDecl, IoKind, PluginBody, PluginDecl, SampleRateRef};

/// Raw parse result before name string extraction.
type RawPlugin = (SimpleSpan, Vec<PluginBody>, SimpleSpan);

/// Parse a token stream into an AST with error recovery.
///
/// Returns the AST (if the source was parseable despite errors) and all
/// diagnostics collected during parsing. Both are always returned — the
/// caller decides what to do with partial results.
///
/// Error recovery means multiple errors can be reported in a single pass.
/// Claude never faces a fix-compile-fix cycle — all errors appear at once.
pub fn parse<'src, I>(tokens: I, src: &'src str) -> (Option<Ast>, DiagnosticBag)
where
    I: ValueInput<'src, Token = Token, Span = SimpleSpan>,
{
    let mut bag = DiagnosticBag::new();

    let (output, errors) = parser_raw().parse(tokens).into_output_errors();

    convert_errors(errors, src, &mut bag);

    let ast = output.map(|(name_span, body, total_span)| {
        // Extract name string from source using the name span
        let name = src[name_span.start..name_span.end].to_string();
        Ast::Plugin(PluginDecl {
            name,
            name_span,
            body,
            span: total_span,
            audio_context: AudioContext::Unknown,
        })
    });

    (ast, bag)
}

/// Convert chumsky Rich errors into Diagnostic structs in the bag.
///
/// Error codes:
///   E0100  Unexpected token / generic parser error
///   E0101  Missing plugin name (expected PascalCase ident)
///   E0102  Unclosed brace (expected '}')
fn convert_errors<'src>(
    errors: Vec<Rich<'src, Token, SimpleSpan>>,
    src: &'src str,
    bag: &mut DiagnosticBag,
) {
    for error in errors {
        let span = error.span();
        let span_start = span.start;
        let span_end = span.end;

        let found_desc = match error.found() {
            Some(tok) => format!("'{}'", token_display(tok)),
            None => "end of file".to_string(),
        };

        // Collect expected token descriptions by matching on RichPattern variants
        let expected: Vec<String> = error
            .expected()
            .filter_map(|pat| match pat {
                RichPattern::Token(maybe_ref) => Some(token_display(maybe_ref)),
                RichPattern::Label(label) => Some(label.to_string()),
                RichPattern::EndOfInput => Some("end of input".to_string()),
                _ => None,
            })
            .collect();

        let (code, message, hint) = if expected.iter().any(|e| e.contains("PascalCase") || e.contains("snake_case")) {
            (
                "E0101",
                format!("Expected a plugin name, found {found_desc}"),
                "Plugin declarations require a PascalCase name (e.g., 'plugin Gain {{ ... }}')".to_string(),
            )
        } else if expected.iter().any(|e| e.contains("'}'")) {
            let line = src[..span_start.min(src.len())].lines().count();
            (
                "E0102",
                format!("Expected '}}' to close plugin block, found {found_desc}"),
                format!("Add '}}' to close the plugin block (error near line {line})"),
            )
        } else if expected.is_empty() {
            (
                "E0100",
                format!("Unexpected {found_desc}"),
                "Remove or replace this token".to_string(),
            )
        } else {
            let exp_list = expected.join(", ");
            (
                "E0100",
                format!("Expected {exp_list}, found {found_desc}"),
                format!("Provide one of: {exp_list}"),
            )
        };

        bag.error(code, span_start, span_end, message, hint, Phase::Parser);
    }
}

/// Human-readable display name for a token (used in error messages).
fn token_display(tok: &Token) -> String {
    match tok {
        Token::Plugin => "'plugin'".to_string(),
        Token::Input => "'input'".to_string(),
        Token::Output => "'output'".to_string(),
        Token::Stereo => "'stereo'".to_string(),
        Token::SampleRate => "'sample_rate'".to_string(),
        Token::LBrace => "'{'".to_string(),
        Token::RBrace => "'}'".to_string(),
        Token::Colon => "':'".to_string(),
        Token::Newline => "newline".to_string(),
        Token::PascalIdent => "PascalCase name".to_string(),
        Token::SnakeIdent => "snake_case identifier".to_string(),
        Token::Integer => "integer literal".to_string(),
        Token::StringLit => "string literal".to_string(),
        Token::Error => "unrecognized character".to_string(),
        Token::Param => "'param' (reserved)".to_string(),
        Token::Filter => "'filter' (reserved)".to_string(),
        Token::Delay => "'delay' (reserved)".to_string(),
        Token::Osc => "'osc' (reserved)".to_string(),
        Token::Env => "'env' (reserved)".to_string(),
        Token::Route => "'route' (reserved)".to_string(),
        Token::Import => "'import' (reserved)".to_string(),
        Token::Test => "'test' (reserved)".to_string(),
    }
}

/// Build the chumsky parser for the Sequins grammar.
///
/// Returns: (name_span, body_items, plugin_total_span)
/// The caller (parse()) extracts the name string from src[name_span].
///
/// Grammar:
///   file         := newlines? plugin_decl newlines?
///   plugin_decl  := 'plugin' PASCAL_IDENT '{' newlines? body_items '}'
///   body_items   := (body_item newlines+)* newlines?
///   body_item    := io_decl | sample_rate_ref
///   io_decl      := ('input' | 'output') 'stereo'
///   sample_rate  := 'sample_rate'
///
/// Newlines are statement terminators. At least one newline must follow each
/// declaration. Multiple consecutive newlines (blank lines) are accepted.
/// Two declarations on the same line without a newline → parse error.
fn parser_raw<'src, I>() -> impl Parser<'src, I, RawPlugin, extra::Err<Rich<'src, Token, SimpleSpan>>>
where
    I: ValueInput<'src, Token = Token, Span = SimpleSpan>,
{
    // ── I/O declaration: 'input'|'output' 'stereo' ────────────────────────────
    let io_decl = choice((
        just(Token::Input).map(|_| IoKind::Input),
        just(Token::Output).map(|_| IoKind::Output),
    ))
    .then(just(Token::Stereo))
    .map_with(|(kind, _), e| {
        PluginBody::Io(IoDecl {
            kind,
            span: e.span(),
            audio_context: AudioContext::Unknown,
        })
    });

    // ── sample_rate reference ─────────────────────────────────────────────────
    let sample_rate_ref = just(Token::SampleRate).map_with(|_, e| {
        PluginBody::SampleRate(SampleRateRef {
            span: e.span(),
            audio_context: AudioContext::Unknown,
        })
    });

    // ── Newlines ───────────────────────────────────────────────────────────────
    // At least one newline is required between/after declarations.
    // Multiple consecutive newlines (blank lines) are accepted.
    let newlines = just(Token::Newline).repeated().at_least(1).ignored();
    let optional_newlines = just(Token::Newline).repeated().ignored();

    // ── A body item (with error recovery for unknown tokens inside the block) ──
    let body_item = choice((io_decl, sample_rate_ref));

    // ── Plugin body items ─────────────────────────────────────────────────────
    // Pattern: optional_newlines then (body_item then 1+ newlines)* then optional_newlines
    //
    // Error recovery: when the parser encounters something it can't parse as a
    // body item, skip_then_retry_until skips tokens until it reaches either:
    //   - another known body item start (Input, Output, SampleRate)
    //   - the closing brace (RBrace) — end of block
    // This allows the parser to report errors and continue, collecting all issues.
    let body_items = optional_newlines.clone()
        .ignore_then(
            body_item
                .recover_with(skip_then_retry_until(
                    any().ignored(),
                    choice((
                        just(Token::Input).ignored(),
                        just(Token::Output).ignored(),
                        just(Token::SampleRate).ignored(),
                        just(Token::RBrace).ignored(),
                    )),
                ))
                .then_ignore(newlines)
                .repeated()
                .collect::<Vec<_>>()
        )
        .then_ignore(optional_newlines.clone());

    // ── Plugin declaration ─────────────────────────────────────────────────────
    // 'plugin' (PascalIdent | SnakeIdent) '{' body '}' — captures name_span and total_span
    //
    // Both PascalIdent and SnakeIdent are accepted here. Wrong-case names (e.g., "gain")
    // are lexed as SnakeIdent — accepting them here lets the type checker emit a precise
    // E0300 error with a correction hint, instead of a generic E0101 parser error.
    let plugin_name = choice((
        just(Token::PascalIdent).map_with(|_, e| e.span()),
        just(Token::SnakeIdent).map_with(|_, e| e.span()),
    ));

    let plugin_decl = just(Token::Plugin)
        .ignore_then(plugin_name)
        .then(
            body_items.delimited_by(just(Token::LBrace), just(Token::RBrace))
        )
        .map_with(|(name_span, body), e| (name_span, body, e.span()));

    // ── Top-level: optional surrounding newlines ───────────────────────────────
    optional_newlines
        .ignore_then(plugin_decl)
        .then_ignore(just(Token::Newline).repeated())
        .then_ignore(end())
}
