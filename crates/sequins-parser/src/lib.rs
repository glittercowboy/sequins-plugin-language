// sequins-parser: Parses a Sequins token stream into an AST.
//
// Public API:
//   parse(tokens, src) → (Option<Ast>, DiagnosticBag)
//
//   Phase 1 types:
//     Ast, TopLevelItem, PluginDecl, PluginBody, IoDecl, IoKind, SampleRateRef, AudioContext
//   Phase 3 types:
//     TestDecl, TestSignal, TestAssertion
//   Phase 4 types:
//     ParamDecl, ParamUnit, ParamsBlock,
//     ProcessBlock, ProcessStatement, ChainExpr, DspNode,
//     FilterMode, Waveform, LetBinding

mod ast;
mod parser;

pub use ast::{
    // Phase 1
    Ast, AudioContext, IoDecl, IoKind, PluginBody, PluginDecl, SampleRateRef,
    TopLevelItem,
    // Phase 3
    TestAssertion, TestDecl, TestSignal,
    // Phase 4
    ChainExpr, DspNode, FilterMode, LetBinding, NoiseType, ParamDecl, ParamUnit, ParamsBlock,
    ProcessBlock, ProcessStatement, Waveform,
};
pub use parser::parse;
