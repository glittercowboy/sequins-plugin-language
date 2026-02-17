// sequins-types: Type checker for the Sequins compiler.
//
// Validates Phase 1 constructs (plugin metadata, I/O declarations, sample_rate),
// resolves AudioContext markers in the AST, enforces naming conventions (LANG-06),
// and produces AI-actionable error messages (TOOL-02, TOOL-06).
//
// Public API:
//   check(src, filename)            → (Option<TypedAst>, DiagnosticBag)  — full pipeline
//   check_ast(ast, src, filename)   → (Option<TypedAst>, DiagnosticBag)  — type check only
//   TypedAst                        — the validated, context-resolved AST
//   Type                            — the Phase 1 type enum

pub mod checker;
pub mod context;
pub mod types;

pub use checker::{check, check_ast, TypedAst};
pub use types::Type;
