use crate::diagnostic::{Diagnostic, Phase, Severity};

/// Collects diagnostics from all compiler phases without aborting.
///
/// The core contract: pushing an error never panics, never exits, never throws.
/// The compiler runs all phases (with error recovery) and renders the bag at
/// the end. This matches CONTEXT.md's locked decision: "all errors reported in
/// a single pass" so Claude never faces a fix-compile-fix cycle.
#[derive(Debug, Default)]
pub struct DiagnosticBag {
    diagnostics: Vec<Diagnostic>,
}

impl DiagnosticBag {
    pub fn new() -> Self {
        Self::default()
    }

    /// Push an error diagnostic. Never panics. Phase continues after this call.
    pub fn error(
        &mut self,
        code: impl Into<String>,
        span_start: usize,
        span_end: usize,
        message: impl Into<String>,
        hint: impl Into<String>,
        phase: Phase,
    ) {
        self.diagnostics.push(Diagnostic::error(
            code,
            span_start,
            span_end,
            message,
            hint,
            phase,
        ));
    }

    /// Returns true if any errors have been collected.
    /// Always check this before continuing to the next compiler phase.
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(|d| d.severity == Severity::Error)
    }

    /// Read access to the collected diagnostics slice.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Total number of diagnostics collected.
    pub fn len(&self) -> usize {
        self.diagnostics.len()
    }

    /// True if no diagnostics have been collected.
    pub fn is_empty(&self) -> bool {
        self.diagnostics.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_bag_has_no_errors() {
        let bag = DiagnosticBag::new();
        assert!(!bag.has_errors());
        assert!(bag.is_empty());
        assert_eq!(bag.len(), 0);
        assert_eq!(bag.diagnostics().len(), 0);
    }

    #[test]
    fn pushing_single_error_makes_has_errors_true() {
        let mut bag = DiagnosticBag::new();
        bag.error(
            "E0001",
            0,
            5,
            "Unrecognized character '@'",
            "Remove '@' — it is not valid Sequins syntax",
            Phase::Lexer,
        );
        assert!(bag.has_errors());
        assert!(!bag.is_empty());
        assert_eq!(bag.len(), 1);
    }

    #[test]
    fn multiple_errors_all_collected() {
        let mut bag = DiagnosticBag::new();
        bag.error("E0001", 0, 1, "error one", "fix one", Phase::Lexer);
        bag.error("E0002", 5, 10, "error two", "fix two", Phase::Lexer);
        bag.error(
            "E0101",
            12,
            15,
            "error three",
            "fix three",
            Phase::Parser,
        );
        assert_eq!(bag.len(), 3);
        assert!(bag.has_errors());

        let diags = bag.diagnostics();
        assert_eq!(diags[0].code, "E0001");
        assert_eq!(diags[1].code, "E0002");
        assert_eq!(diags[2].code, "E0101");
    }

    #[test]
    fn error_fields_are_stored_correctly() {
        let mut bag = DiagnosticBag::new();
        bag.error(
            "E0301",
            10,
            20,
            "Plugin name 'gain' must be PascalCase",
            "Did you mean 'Gain'?",
            Phase::TypeChecker,
        );
        let diag = &bag.diagnostics()[0];
        assert_eq!(diag.code, "E0301");
        assert_eq!(diag.span_start, 10);
        assert_eq!(diag.span_end, 20);
        assert_eq!(diag.message, "Plugin name 'gain' must be PascalCase");
        assert_eq!(diag.hint, "Did you mean 'Gain'?");
        assert!(matches!(diag.phase, Phase::TypeChecker));
        assert!(matches!(diag.severity, crate::diagnostic::Severity::Error));
    }
}
