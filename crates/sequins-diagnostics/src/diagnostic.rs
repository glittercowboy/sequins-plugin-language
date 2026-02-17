// Placeholder — implemented in Task 2
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Severity {
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Phase {
    Lexer,
    Parser,
    TypeChecker,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: String,
    pub severity: Severity,
    pub span_start: usize,
    pub span_end: usize,
    pub message: String,
    pub hint: String,
    pub phase: Phase,
}
