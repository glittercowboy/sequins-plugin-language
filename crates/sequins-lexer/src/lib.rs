// sequins-lexer: Tokenizes Sequins source files (.sqns) into a chumsky-compatible token stream.
//
// Public API:
//   Token     — the token enum (logos-derived DFA for Sequins syntax)
//   lex()     — lex &str → impl ValueInput for chumsky parsers
//   lex_vec() — lex &str → Vec<(Token, SimpleSpan)> for snapshot testing

pub mod lexer;
pub mod token;

pub use lexer::{lex, lex_vec};
pub use token::Token;
