// sequins-parser: Parses a Sequins token stream into an AST.
//
// Public API:
//   parse(tokens, src) → (Option<Ast>, DiagnosticBag)
//   Ast, TopLevelItem, PluginDecl, PluginBody, IoDecl, IoKind, SampleRateRef, AudioContext
//   TestDecl, TestSignal, TestAssertion

mod ast;
mod parser;

pub use ast::{
    Ast, AudioContext, IoDecl, IoKind, PluginBody, PluginDecl, SampleRateRef,
    TestAssertion, TestDecl, TestSignal, TopLevelItem,
};
pub use parser::parse;
