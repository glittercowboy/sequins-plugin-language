use crate::diagnostic::{Diagnostic, Phase, Severity};

/// Collects diagnostics from all compiler phases without aborting.
///
/// The core contract: pushing an error/warning never panics, never exits, never throws.
/// The compiler runs all phases (with error recovery) and renders the bag at
/// the end. This matches CONTEXT.md's locked decision: "all errors reported in
/// a single pass" so Claude never faces a fix-compile-fix cycle.
///
/// Phase 8: Warnings added for COMP-01 DC blocker auto-insertion.
/// Warnings are collected but do NOT trigger has_errors() — the build continues.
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

    /// Push a warning diagnostic. Never panics. Build continues after warnings.
    ///
    /// Phase 8: Added for COMP-01 DC blocker auto-insertion (W0001).
    /// Warnings appear in render output but do NOT trigger has_errors().
    pub fn warn(
        &mut self,
        code: impl Into<String>,
        span_start: usize,
        span_end: usize,
        message: impl Into<String>,
        hint: impl Into<String>,
        phase: Phase,
    ) {
        self.diagnostics.push(Diagnostic::warning(
            code,
            span_start,
            span_end,
            message,
            hint,
            phase,
        ));
    }

    /// Returns true if any errors have been collected.
    ///
    /// Always check this before continuing to the next compiler phase.
    /// Warnings do NOT trigger this — only Severity::Error diagnostics do.
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(|d| d.severity == Severity::Error)
    }

    /// Returns true if any warnings have been collected.
    ///
    /// Phase 8: Used by the build pipeline to surface COMP-01 warnings after codegen.
    pub fn has_warnings(&self) -> bool {
        self.diagnostics.iter().any(|d| d.severity == Severity::Warning)
    }

    /// Total number of Warning-severity diagnostics collected.
    pub fn warning_count(&self) -> usize {
        self.diagnostics.iter().filter(|d| d.severity == Severity::Warning).count()
    }

    /// Read access to the collected diagnostics slice.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Total number of diagnostics collected (errors + warnings).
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
        assert!(!bag.has_warnings());
        assert!(bag.is_empty());
        assert_eq!(bag.len(), 0);
        assert_eq!(bag.diagnostics().len(), 0);
        assert_eq!(bag.warning_count(), 0);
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
        assert!(!bag.has_warnings());
        assert!(!bag.is_empty());
        assert_eq!(bag.len(), 1);
        assert_eq!(bag.warning_count(), 0);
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

    // ── Phase 8: Warning tier tests ────────────────────────────────────────────

    /// warn() pushes a diagnostic with Severity::Warning.
    #[test]
    fn warn_pushes_warning_diagnostic() {
        let mut bag = DiagnosticBag::new();
        bag.warn(
            "W0001",
            0,
            0,
            "DC blocker auto-inserted after feedback path",
            "Add `dc_blocker` explicitly to suppress this warning",
            Phase::Graph,
        );
        assert!(!bag.has_errors(), "warning must not trigger has_errors()");
        assert!(bag.has_warnings(), "has_warnings() must be true after warn()");
        assert_eq!(bag.len(), 1);
        assert_eq!(bag.warning_count(), 1);

        let diag = &bag.diagnostics()[0];
        assert_eq!(diag.code, "W0001");
        assert!(matches!(diag.severity, crate::diagnostic::Severity::Warning));
    }

    /// has_errors() returns false for a warning-only bag (warnings do NOT abort the build).
    #[test]
    fn warning_only_bag_has_errors_is_false() {
        let mut bag = DiagnosticBag::new();
        bag.warn("W0001", 0, 0, "msg", "hint", Phase::Graph);
        bag.warn("W0001", 5, 10, "msg2", "hint2", Phase::Graph);
        assert!(!bag.has_errors(), "warning-only bag must not trigger has_errors()");
        assert!(bag.has_warnings());
        assert_eq!(bag.warning_count(), 2);
    }

    /// has_warnings() returns true when warnings are present, false when only errors.
    #[test]
    fn has_warnings_only_true_for_warnings() {
        let mut bag = DiagnosticBag::new();
        bag.error("E0001", 0, 1, "msg", "hint", Phase::Lexer);
        assert!(!bag.has_warnings(), "error-only bag must not trigger has_warnings()");
        assert!(bag.has_errors());

        bag.warn("W0001", 0, 0, "warn msg", "hint", Phase::Graph);
        assert!(bag.has_warnings());
        assert!(bag.has_errors());
        assert_eq!(bag.warning_count(), 1);
    }

    /// Mixed bag: errors and warnings correctly separated.
    #[test]
    fn mixed_bag_errors_and_warnings_coexist() {
        let mut bag = DiagnosticBag::new();
        bag.error("E0001", 0, 1, "err msg", "fix it", Phase::Lexer);
        bag.warn("W0001", 5, 10, "warn msg", "suppress it", Phase::Graph);
        assert!(bag.has_errors());
        assert!(bag.has_warnings());
        assert_eq!(bag.len(), 2);
        assert_eq!(bag.warning_count(), 1);

        let diags = bag.diagnostics();
        assert_eq!(diags[0].code, "E0001");
        assert_eq!(diags[1].code, "W0001");
    }
}
