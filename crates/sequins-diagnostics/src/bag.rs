// Placeholder — implemented in Task 2
use crate::diagnostic::{Diagnostic, Phase, Severity};

#[derive(Debug, Default)]
pub struct DiagnosticBag {
    diagnostics: Vec<Diagnostic>,
}

impl DiagnosticBag {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn error(
        &mut self,
        code: impl Into<String>,
        span_start: usize,
        span_end: usize,
        message: impl Into<String>,
        hint: impl Into<String>,
        phase: Phase,
    ) {
        self.diagnostics.push(Diagnostic {
            code: code.into(),
            severity: Severity::Error,
            span_start,
            span_end,
            message: message.into(),
            hint: hint.into(),
            phase,
        });
    }

    pub fn has_errors(&self) -> bool {
        !self.diagnostics.is_empty()
    }

    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    pub fn len(&self) -> usize {
        self.diagnostics.len()
    }

    pub fn is_empty(&self) -> bool {
        self.diagnostics.is_empty()
    }
}
