use serde::Serialize;

use crate::bag::DiagnosticBag;
use crate::diagnostic::Diagnostic;

/// Top-level JSON output structure.
///
/// Matches Pattern 7 from RESEARCH.md. The wrapper struct carries metadata
/// (error_count) so consumers don't need to count the array themselves.
///
/// CLI usage: `sequins check Gain.sqns --format=json`
#[derive(Serialize)]
struct DiagnosticsOutput<'a> {
    diagnostics: &'a [Diagnostic],
    error_count: usize,
}

/// Serialize all diagnostics in the bag to pretty-printed JSON.
///
/// Returns an empty diagnostics array (not an empty string) when there are no
/// errors, so consumers always receive valid JSON they can parse without
/// special-casing the no-error case.
///
/// # Panics
/// Never — serde_json serialization of this type is infallible (no custom
/// serializers, no IO, no floating point edge cases).
pub fn render_json(bag: &DiagnosticBag) -> String {
    let output = DiagnosticsOutput {
        diagnostics: bag.diagnostics(),
        error_count: bag.len(),
    };
    // unwrap is safe: DiagnosticsOutput and Diagnostic both have straightforward
    // derives with no custom serializers that could fail.
    serde_json::to_string_pretty(&output).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Phase;

    #[test]
    fn empty_bag_produces_valid_json_with_zero_count() {
        let bag = DiagnosticBag::new();
        let json = render_json(&bag);

        let parsed: serde_json::Value =
            serde_json::from_str(&json).expect("render_json produced invalid JSON");

        assert_eq!(parsed["error_count"], 0);
        assert!(parsed["diagnostics"].as_array().unwrap().is_empty());
    }

    #[test]
    fn single_error_json_has_expected_fields() {
        let mut bag = DiagnosticBag::new();
        bag.error(
            "E0301",
            7,
            11,
            "Plugin name 'gain' must be PascalCase",
            "Did you mean 'Gain'?",
            Phase::TypeChecker,
        );

        let json = render_json(&bag);
        let parsed: serde_json::Value =
            serde_json::from_str(&json).expect("render_json produced invalid JSON");

        assert_eq!(parsed["error_count"], 1);

        let diags = parsed["diagnostics"].as_array().unwrap();
        assert_eq!(diags.len(), 1);

        let d = &diags[0];
        assert_eq!(d["code"], "E0301");
        assert_eq!(d["severity"], "error");
        assert_eq!(d["span_start"], 7);
        assert_eq!(d["span_end"], 11);
        assert_eq!(d["message"], "Plugin name 'gain' must be PascalCase");
        assert_eq!(d["hint"], "Did you mean 'Gain'?");
        assert_eq!(d["phase"], "type_checker");
    }

    #[test]
    fn multiple_errors_all_appear_in_json() {
        let mut bag = DiagnosticBag::new();
        bag.error("E0001", 0, 1, "msg one", "hint one", Phase::Lexer);
        bag.error("E0101", 5, 10, "msg two", "hint two", Phase::Parser);
        bag.error("E0301", 15, 20, "msg three", "hint three", Phase::TypeChecker);

        let json = render_json(&bag);
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed["error_count"], 3);
        let diags = parsed["diagnostics"].as_array().unwrap();
        assert_eq!(diags.len(), 3);
        assert_eq!(diags[0]["code"], "E0001");
        assert_eq!(diags[1]["code"], "E0101");
        assert_eq!(diags[2]["code"], "E0301");
    }

    #[test]
    fn json_phase_serializes_correctly_for_all_phases() {
        let mut bag = DiagnosticBag::new();
        bag.error("E0001", 0, 1, "msg", "hint", Phase::Lexer);
        bag.error("E0101", 0, 1, "msg", "hint", Phase::Parser);
        bag.error("E0301", 0, 1, "msg", "hint", Phase::TypeChecker);

        let json = render_json(&bag);
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        let diags = parsed["diagnostics"].as_array().unwrap();

        assert_eq!(diags[0]["phase"], "lexer");
        assert_eq!(diags[1]["phase"], "parser");
        assert_eq!(diags[2]["phase"], "type_checker");
    }
}
