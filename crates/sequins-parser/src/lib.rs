// sequins-parser: Parses a Sequins token stream into an AST.
//
// Public API:
//   parse(tokens, src) → (Option<Ast>, DiagnosticBag)
//   Ast, PluginDecl, PluginBody, IoDecl, IoKind, SampleRateRef, AudioContext

mod ast;
mod parser;

pub use ast::{Ast, AudioContext, IoDecl, IoKind, PluginBody, PluginDecl, SampleRateRef};
pub use parser::parse;
