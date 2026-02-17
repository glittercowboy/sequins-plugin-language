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
//  1. parser_raw() builds a chumsky parser that returns raw span-based data,
//     without requiring access to `src` inside parser closures.
//  2. parse() calls parser_raw(), then extracts strings from `src` using spans.
//  This avoids the closure lifetime/capture issue of threading `src` into map_with.
//
// Test block syntax (Phase 3):
//  - `test Name { signal impulse|silence; assert ... }`
//  - Assertion keywords (signal_nonzero, no_denormals, output_matches_reference,
//    signal, assert, impulse, silence, tolerance) are SnakeIdent tokens at the
//    lexer level. The parser matches them by position/structure, then parse()
//    validates the string content via span lookups.
//  - Float literals ([1.0, 0.5] and tolerance 1e-6) use Token::Float or Token::Integer.

use chumsky::error::RichPattern;
use chumsky::prelude::*;
use chumsky::input::ValueInput;

use sequins_diagnostics::{DiagnosticBag, Phase};
use sequins_lexer::Token;

use crate::ast::{
    Ast, AudioContext, IoDecl, IoKind, PluginBody, PluginDecl, SampleRateRef,
    TestAssertion, TestDecl, TestSignal, TopLevelItem,
};

// ── Raw intermediate types (span-only, no &str) ────────────────────────────────

/// Raw plugin data before name string extraction.
struct RawPlugin {
    name_span: SimpleSpan,
    body: Vec<PluginBody>,
    span: SimpleSpan,
}

/// A float value from either Token::Float or Token::Integer, stored as a span.
/// The caller uses src[span] to parse the actual f32 value.
type FloatSpan = SimpleSpan;

/// Raw assertion variant — structural data only, strings resolved by parse().
///
/// Two structurally distinct assertion forms:
///   Bare   — `NAME (Eq NAME)?`  covers signal_nonzero [= false] and no_denormals
///   Output — `NAME LBracket FloatSpan* RBracket NAME FloatSpan`
///
/// `Bare` covers both signal_nonzero and no_denormals — the distinction is made
/// by parse() which checks the name span content against "signal_nonzero".
/// The `negated` field is only meaningful when name=="signal_nonzero".
///
/// The name span for each is used by parse() to verify the assertion name.
/// If the name span content is unrecognized, parse() emits E0100.
enum RawAssertion {
    /// signal_nonzero [= false] OR no_denormals — distinguished by name content
    Bare {
        name_span: SimpleSpan,
        /// Whether `= false` was present (only relevant for signal_nonzero)
        negated: bool,
        span: SimpleSpan,
    },
    /// output_matches_reference [...] tolerance N
    Output {
        name_span: SimpleSpan,
        ref_spans: Vec<FloatSpan>,
        tolerance_span: FloatSpan,
        span: SimpleSpan,
    },
}

/// Raw test data before string extraction.
struct RawTest {
    name_span: SimpleSpan,
    signal_span: SimpleSpan,       // "impulse" or "silence" span
    assertions: Vec<RawAssertion>,
    span: SimpleSpan,
}

/// Raw top-level item.
enum RawItem {
    Plugin(RawPlugin),
    Test(RawTest),
}

// ── Public entry point ─────────────────────────────────────────────────────────

/// Parse a token stream into an AST with error recovery.
///
/// Returns the AST (if the source was parseable despite errors) and all
/// diagnostics collected during parsing. Both are always returned — the
/// caller decides what to do with partial results.
pub fn parse<'src, I>(tokens: I, src: &'src str) -> (Option<Ast>, DiagnosticBag)
where
    I: ValueInput<'src, Token = Token, Span = SimpleSpan>,
{
    let mut bag = DiagnosticBag::new();

    let (output, errors) = parser_raw().parse(tokens).into_output_errors();

    convert_errors(errors, src, &mut bag);

    let ast = output.map(|raw_items| {
        let items = raw_items
            .into_iter()
            .map(|raw| match raw {
                RawItem::Plugin(p) => {
                    let name = src[p.name_span.start..p.name_span.end].to_string();
                    TopLevelItem::Plugin(PluginDecl {
                        name,
                        name_span: p.name_span,
                        body: p.body,
                        span: p.span,
                        audio_context: AudioContext::Unknown,
                    })
                }
                RawItem::Test(t) => {
                    let name = src[t.name_span.start..t.name_span.end].to_string();

                    // Convert signal span → TestSignal
                    let signal_str = &src[t.signal_span.start..t.signal_span.end];
                    let signal = match signal_str {
                        "silence" => TestSignal::Silence,
                        // default to Impulse for anything else (including "impulse")
                        _ => TestSignal::Impulse,
                    };

                    // Convert raw assertions → typed TestAssertion
                    let assertions: Vec<TestAssertion> = t
                        .assertions
                        .into_iter()
                        .filter_map(|raw| convert_raw_assertion(raw, src, &mut bag))
                        .collect();

                    TopLevelItem::Test(TestDecl {
                        name,
                        name_span: t.name_span,
                        signal,
                        assertions,
                        span: t.span,
                    })
                }
            })
            .collect();

        Ast { items }
    });

    (ast, bag)
}

/// Convert a RawAssertion to a typed TestAssertion using src for string validation.
///
/// Returns None and emits a diagnostic if the assertion name is unrecognized.
fn convert_raw_assertion(
    raw: RawAssertion,
    src: &str,
    bag: &mut DiagnosticBag,
) -> Option<TestAssertion> {
    match raw {
        RawAssertion::Bare { name_span, negated, span } => {
            let name = &src[name_span.start..name_span.end];
            match name {
                "signal_nonzero" => Some(TestAssertion::SignalNonzero {
                    expected: !negated,
                    span,
                }),
                "no_denormals" => Some(TestAssertion::NoDenormals { span }),
                _ => {
                    bag.error(
                        "E0100",
                        name_span.start,
                        name_span.end,
                        format!("Unknown assertion '{name}'"),
                        "Supported assertions: signal_nonzero, no_denormals, output_matches_reference".to_string(),
                        Phase::Parser,
                    );
                    None
                }
            }
        }
        RawAssertion::Output { name_span, ref_spans, tolerance_span, span } => {
            let name = &src[name_span.start..name_span.end];
            if name != "output_matches_reference" {
                bag.error(
                    "E0100",
                    name_span.start,
                    name_span.end,
                    format!("Unknown assertion '{name}'"),
                    "Supported assertions: signal_nonzero, no_denormals, output_matches_reference".to_string(),
                    Phase::Parser,
                );
                return None;
            }

            // Parse reference floats from spans
            let reference: Vec<f32> = ref_spans
                .iter()
                .filter_map(|s| {
                    let val_str = &src[s.start..s.end];
                    val_str.parse::<f32>().ok()
                })
                .collect();

            // Parse tolerance from span
            let tol_str = &src[tolerance_span.start..tolerance_span.end];
            let tolerance = tol_str.parse::<f32>().unwrap_or(1e-6);

            Some(TestAssertion::OutputMatchesReference {
                reference,
                tolerance,
                span,
            })
        }
    }
}

// ── Error conversion ───────────────────────────────────────────────────────────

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
        Token::Test => "'test'".to_string(),
        Token::Input => "'input'".to_string(),
        Token::Output => "'output'".to_string(),
        Token::Stereo => "'stereo'".to_string(),
        Token::SampleRate => "'sample_rate'".to_string(),
        // Phase 4 block keywords
        Token::Process => "'process'".to_string(),
        Token::Params => "'params'".to_string(),
        Token::Let => "'let'".to_string(),
        // Phase 4 active keywords (no longer reserved)
        Token::Param => "'param'".to_string(),
        Token::Filter => "'filter'".to_string(),
        Token::Delay => "'delay'".to_string(),
        Token::Osc => "'osc'".to_string(),
        Token::Env => "'env'".to_string(),
        // Still reserved
        Token::Route => "'route' (reserved)".to_string(),
        Token::Import => "'import' (reserved)".to_string(),
        // Phase 4 operators and punctuation
        Token::Arrow => "'->'".to_string(),
        Token::DotDot => "'..'".to_string(),
        Token::Dot => "'.'".to_string(),
        Token::LParen => "'('".to_string(),
        Token::RParen => "')'".to_string(),
        // Existing delimiters
        Token::LBrace => "'{'".to_string(),
        Token::RBrace => "'}'".to_string(),
        Token::LBracket => "'['".to_string(),
        Token::RBracket => "']'".to_string(),
        Token::Comma => "','".to_string(),
        Token::Eq => "'='".to_string(),
        Token::Colon => "':'".to_string(),
        Token::Newline => "newline".to_string(),
        Token::PascalIdent => "PascalCase name".to_string(),
        Token::SnakeIdent => "snake_case identifier".to_string(),
        Token::Integer => "integer literal".to_string(),
        Token::Float => "float literal".to_string(),
        Token::StringLit => "string literal".to_string(),
        Token::Error => "unrecognized character".to_string(),
    }
}

// ── Main grammar builder ───────────────────────────────────────────────────────

/// Build the chumsky parser for the Sequins grammar.
///
/// Returns Vec<RawItem> — name strings and float values extracted by parse()
/// from src using the spans stored in RawItem variants.
///
/// Grammar:
///   file              := newlines? top_level_item+ newlines?
///   top_level_item    := plugin_decl | test_decl
///   plugin_decl       := 'plugin' NAME '{' body_items '}'
///   test_decl         := 'test' SNAKE NAME '{' test_body '}'
///   body_items        := (body_item newlines+)* newlines?
///   body_item         := io_decl | sample_rate_ref
///   io_decl           := ('input'|'output') 'stereo'
///   sample_rate_ref   := 'sample_rate'
///   test_body         := 'signal' SNAKE newlines assert_line*
///   assert_line       := 'assert' assertion newlines
///   assertion         := SNAKE '[' float* ']' SNAKE float   (output_matches_reference)
///                      | SNAKE '=' SNAKE                     (signal_nonzero = false)
///                      | SNAKE                               (signal_nonzero | no_denormals)
///
/// SNAKE = Token::SnakeIdent. String content validated by parse() via spans.
fn parser_raw<'src, I>() -> impl Parser<'src, I, Vec<RawItem>, extra::Err<Rich<'src, Token, SimpleSpan>>>
where
    I: ValueInput<'src, Token = Token, Span = SimpleSpan>,
{
    // ── Shared helpers ─────────────────────────────────────────────────────────
    let newlines = just(Token::Newline).repeated().at_least(1).ignored();
    let optional_newlines = just(Token::Newline).repeated().ignored();

    // ── Float value: Float or Integer token ────────────────────────────────────
    let float_val = choice((
        just(Token::Float).map_with(|_, e| e.span()),
        just(Token::Integer).map_with(|_, e| e.span()),
    ));

    // ── Float list: [ float (, float)* ] ──────────────────────────────────────
    let float_list = float_val.clone()
        .separated_by(just(Token::Comma))
        .allow_trailing()
        .collect::<Vec<SimpleSpan>>()
        .delimited_by(just(Token::LBracket), just(Token::RBracket));

    // ── Plugin body items ──────────────────────────────────────────────────────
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

    let sample_rate_ref = just(Token::SampleRate).map_with(|_, e| {
        PluginBody::SampleRate(SampleRateRef {
            span: e.span(),
            audio_context: AudioContext::Unknown,
        })
    });

    let body_item = choice((io_decl, sample_rate_ref));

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
                .then_ignore(newlines.clone())
                .repeated()
                .collect::<Vec<_>>()
        )
        .then_ignore(optional_newlines.clone());

    // ── Plugin declaration ─────────────────────────────────────────────────────
    let plugin_name = choice((
        just(Token::PascalIdent).map_with(|_, e| e.span()),
        just(Token::SnakeIdent).map_with(|_, e| e.span()),
    ));

    let plugin_decl = just(Token::Plugin)
        .ignore_then(plugin_name)
        .then(
            body_items.delimited_by(just(Token::LBrace), just(Token::RBrace))
        )
        .map_with(|(name_span, body), e| {
            RawItem::Plugin(RawPlugin {
                name_span,
                body,
                span: e.span(),
            })
        });

    // ── Test block: assertion parsers ──────────────────────────────────────────
    //
    // All three assertion kinds start with SnakeIdent (the assertion name).
    // They are structurally distinguished by what follows:
    //   output_matches_reference — followed by '[' (LBracket)
    //   signal_nonzero           — followed by '=' or newline
    //   no_denormals             — followed by newline only
    //
    // Chumsky's choice() tries in order with backtracking, so:
    //   1. Try OutputRef first (has '[' after name) — fails if no '[' follows
    //   2. Try SignalNonzero (has optional '= false') — succeeds for both
    //      "signal_nonzero" and "signal_nonzero = false"
    //   3. NoDenormals — bare SnakeIdent, matches anything remaining

    // output_matches_reference [...] tolerance N
    // Structurally distinct: has LBracket after the name.
    // Try this FIRST in choice() so chumsky backtracks if no '[' follows.
    let assert_output = just(Token::SnakeIdent)
        .map_with(|_, e| e.span()) // name_span
        .then(float_list.clone())   // ref array
        .then(just(Token::SnakeIdent).map_with(|_, e| e.span())) // "tolerance" keyword
        .then(float_val.clone())    // tolerance value
        .map_with(|(((name_span, ref_spans), _tol_kw), tolerance_span), e| {
            RawAssertion::Output {
                name_span,
                ref_spans,
                tolerance_span,
                span: e.span(),
            }
        });

    // signal_nonzero [= false] OR no_denormals — both are bare SnakeIdent assertions.
    // The `= false` suffix is optional (present only for signal_nonzero negation).
    // convert_raw_assertion() distinguishes signal_nonzero vs no_denormals by string content.
    let assert_bare = just(Token::SnakeIdent)
        .map_with(|_, e| e.span()) // name_span
        .then(
            // Optional `= false` — Eq followed by SnakeIdent ("false")
            just(Token::Eq)
                .then(just(Token::SnakeIdent))
                .or_not()
        )
        .map_with(|(name_span, eq_opt), e| {
            RawAssertion::Bare {
                name_span,
                negated: eq_opt.is_some(),
                span: e.span(),
            }
        });

    // Assertion parser: try output_matches_reference first (has '[' after name),
    // then bare form (signal_nonzero / no_denormals).
    let raw_assertion = choice((
        assert_output,
        assert_bare,
    ));

    // ── Test block body ────────────────────────────────────────────────────────

    // `signal impulse` or `signal silence`
    // The first SnakeIdent is "signal" (discarded), the second is "impulse"/"silence" (kept as span).
    let signal_decl = just(Token::SnakeIdent) // "signal" keyword
        .ignore_then(just(Token::SnakeIdent).map_with(|_, e| e.span())); // "impulse" or "silence"

    // `assert assertion_kind ...`
    // The first SnakeIdent is "assert" (discarded), then the assertion kind follows.
    let assert_line = just(Token::SnakeIdent) // "assert" keyword
        .ignore_then(raw_assertion.clone());

    // Test body: required signal line, then zero or more assert lines.
    // signal_decl returns the signal kind span.
    let test_body = optional_newlines.clone()
        .ignore_then(
            signal_decl.then_ignore(newlines.clone())
        )
        .then(
            assert_line
                .then_ignore(newlines.clone())
                .repeated()
                .collect::<Vec<_>>()
        )
        .then_ignore(optional_newlines.clone());

    // ── Test declaration ────────────────────────────────────────────────────────
    let test_name = just(Token::SnakeIdent).map_with(|_, e| e.span());

    let test_decl = just(Token::Test)
        .ignore_then(test_name)
        .then(
            test_body.delimited_by(just(Token::LBrace), just(Token::RBrace))
        )
        .map_with(|(name_span, (signal_span, assertions)), e| {
            RawItem::Test(RawTest {
                name_span,
                signal_span,
                assertions,
                span: e.span(),
            })
        });

    // ── Top-level: one or more plugin/test items ────────────────────────────────
    let top_level_item = choice((
        plugin_decl,
        test_decl,
    ));

    optional_newlines.clone()
        .ignore_then(
            top_level_item
                .then_ignore(just(Token::Newline).repeated())
                .repeated()
                .at_least(1)
                .collect::<Vec<_>>()
        )
        .then_ignore(optional_newlines)
        .then_ignore(end())
}
