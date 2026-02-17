// Sequins lexer: converts .sqns source text into a chumsky-compatible token stream.
//
// Bridge pattern: logos → chumsky MappedInput (via Stream::from_iter + .map())
// Source: https://github.com/zesterer/chumsky/blob/main/examples/logos.rs (official example)
//
// lex() returns an impl ValueInput suitable for chumsky 0.12 parsers.
// lex_vec() returns Vec<(Token, SimpleSpan)> for snapshot testing (collects the stream).

use chumsky::input::{Input, Stream, ValueInput};
use chumsky::prelude::SimpleSpan;
use logos::Logos;

use crate::token::Token;

/// Lex Sequins source text into a chumsky-compatible token stream.
///
/// The returned value implements `ValueInput<'_, Token = Token, Span = SimpleSpan>`,
/// which is what chumsky 0.12 parsers accept.
///
/// Newlines are produced as Token::Newline (not skipped).
/// Line comments (//) are skipped at the logos level — no Comment token.
/// Unrecognized characters produce Token::Error (no panics).
pub fn lex(src: &str) -> impl ValueInput<'_, Token = Token, Span = SimpleSpan> {
    let token_iter = Token::lexer(src)
        .spanned()
        .map(|(tok, span)| match tok {
            Ok(tok) => (tok, span.into()),
            // logos Err(()) means no pattern matched — produce Token::Error with the span
            // so the parser can emit a diagnostic (E0001: unrecognized character)
            Err(()) => (Token::Error, span.into()),
        });

    // Stream::from_iter wraps the iterator; .map() splits (Token, SimpleSpan) tuples
    // and provides the end-of-input span (0..src.len()).
    // This follows the official chumsky/examples/logos.rs bridge pattern.
    Stream::from_iter(token_iter).map((0..src.len()).into(), |(t, s): (Token, SimpleSpan)| (t, s))
}

/// Lex source text into a Vec of (Token, SimpleSpan) pairs.
///
/// Convenience function for snapshot testing — avoids having to understand the
/// chumsky Stream API in test code. Not intended for production use.
pub fn lex_vec(src: &str) -> Vec<(Token, SimpleSpan)> {
    Token::lexer(src)
        .spanned()
        .map(|(tok, span)| match tok {
            Ok(tok) => (tok, span.into()),
            Err(()) => (Token::Error, span.into()),
        })
        .collect()
}
