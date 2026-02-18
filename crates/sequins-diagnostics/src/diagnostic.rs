use serde::{Deserialize, Serialize};

/// Severity of a diagnostic.
///
/// Phase 1 locked decision: "Severity::Error only — no warnings tier."
/// Phase 8 override: COMP-01 requires a warning tier for DC blocker auto-insertion
/// (W0001). Warnings do NOT abort the build — has_errors() ignores them.
/// This is a justified override: Phase 1's simplicity was appropriate then,
/// but COMP-01 makes warnings a first-class requirement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    /// Compiler warning — build continues, not an error.
    /// Added in Phase 8 for COMP-01 DC blocker auto-insertion.
    /// Overrides Phase 1 "Error only" decision per COMP-01 requirement.
    Warning,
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

/// A single compiler diagnostic. Every diagnostic has a structured code, span, message,
/// and a concrete correction hint so Claude can apply fixes without ambiguity.
///
/// Error code numbering scheme (Pattern 6 from RESEARCH.md):
///   E0001–E0099  Lexer errors (unrecognized character, invalid token)
///   E0100–E0299  Parser errors (missing delimiter, unexpected token)
///   E0300–E0399  Type checker errors (missing field, naming convention)
///   E0400–E0449  Reserved-but-unimplemented keyword errors ("not yet" errors)
///   E0500–E0549  Graph validation errors (cycles, structural violations)
///   E0550+       Reserved for future phases
///
/// Warning code numbering scheme (Phase 8+):
///   W0001        COMP-01 DC blocker auto-inserted after feedback/waveshaper path
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    /// Unique code, e.g. "E0101" or "W0001". Machine-readable first, human-readable second.
    pub code: String,
    /// Error or Warning. Warnings do not abort the build (has_errors() ignores them).
    pub severity: Severity,
    /// Byte offset of the start of the offending span (inclusive).
    pub span_start: usize,
    /// Byte offset of the end of the offending span (exclusive).
    pub span_end: usize,
    /// Human-readable description of the issue.
    pub message: String,
    /// Concrete correction hint — what Claude should do to fix this.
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

    /// Create a new Warning diagnostic. Warnings do not abort the build.
    ///
    /// Phase 8: Added for COMP-01 DC blocker auto-insertion (W0001).
    pub fn warning(
        code: impl Into<String>,
        span_start: usize,
        span_end: usize,
        message: impl Into<String>,
        hint: impl Into<String>,
        phase: Phase,
    ) -> Self {
        Self {
            code: code.into(),
            severity: Severity::Warning,
            span_start,
            span_end,
            message: message.into(),
            hint: hint.into(),
            phase,
        }
    }
}
