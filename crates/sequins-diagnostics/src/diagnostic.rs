use serde::{Deserialize, Serialize};

/// Severity of a diagnostic. Sequins has no warnings tier — every issue is
/// either a hard error or silently accepted. This matches the CONTEXT.md locked
/// decision: "No ambiguity for AI."
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
}

/// Which compiler phase produced this diagnostic. Used in JSON output so tooling
/// knows which phase to retry after a fix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Lexer,
    Parser,
    TypeChecker,
    /// Signal Flow Graph validation phase (E0500–E0549).
    /// Emitted by graph_validate() in sequins-ir for structural errors like cycles.
    Graph,
}

/// A single compiler diagnostic. Every error has a structured code, span, message,
/// and a concrete correction hint so Claude can apply fixes without ambiguity.
///
/// Error code numbering scheme (Pattern 6 from RESEARCH.md):
///   E0001–E0099  Lexer errors (unrecognized character, invalid token)
///   E0100–E0299  Parser errors (missing delimiter, unexpected token)
///   E0300–E0399  Type checker errors (missing field, naming convention)
///   E0400–E0449  Reserved-but-unimplemented keyword errors ("not yet" errors)
///   E0500–E0549  Graph validation errors (cycles, structural violations)
///   E0550+       Reserved for future phases
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    /// Unique error code, e.g. "E0101". Machine-readable first, human-readable second.
    pub code: String,
    /// Always Error — no warnings tier.
    pub severity: Severity,
    /// Byte offset of the start of the offending span (inclusive).
    pub span_start: usize,
    /// Byte offset of the end of the offending span (exclusive).
    pub span_end: usize,
    /// Human-readable description of the error.
    pub message: String,
    /// Concrete correction hint — what Claude should do to fix this error.
    /// Format: "Did you mean X?" or "Use Y instead." Always present.
    pub hint: String,
    /// Which compiler phase emitted this diagnostic.
    pub phase: Phase,
}

impl Diagnostic {
    /// Create a new Error diagnostic.
    pub fn error(
        code: impl Into<String>,
        span_start: usize,
        span_end: usize,
        message: impl Into<String>,
        hint: impl Into<String>,
        phase: Phase,
    ) -> Self {
        Self {
            code: code.into(),
            severity: Severity::Error,
            span_start,
            span_end,
            message: message.into(),
            hint: hint.into(),
            phase,
        }
    }
}
