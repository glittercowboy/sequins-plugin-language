use ariadne::{Color, ColorGenerator, Label, Report, ReportKind, Source};
use std::io;

use crate::bag::DiagnosticBag;

/// Render all diagnostics in the bag as colored, multi-span ariadne output.
///
/// Returns the rendered text as a `String`. The caller decides whether to print
/// to stdout/stderr or capture it for testing. Using a String return (rather than
/// printing directly) lets tests assert on the rendered output without capturing
/// stdout.
///
/// # Arguments
/// - `bag` — The bag of diagnostics to render.
/// - `src` — The full source text of the file being compiled.
/// - `filename` — The filename shown in ariadne's error header (e.g. "Gain.sqns").
pub fn render_text(bag: &DiagnosticBag, src: &str, filename: &str) -> io::Result<String> {
    if bag.is_empty() {
        return Ok(String::new());
    }

    let mut output = Vec::new();
    let mut colors = ColorGenerator::new();

    for diag in bag.diagnostics() {
        let color: Color = colors.next();

        // Build the ariadne report. span_start is used as the "location" anchor
        // for the report header (the line/column shown next to the filename).
        let report = Report::build(
            ReportKind::Error,
            (filename, diag.span_start..diag.span_start),
        )
        .with_code(&diag.code)
        .with_message(&diag.message)
        .with_label(
            Label::new((filename, diag.span_start..diag.span_end))
                .with_message(&diag.hint)
                .with_color(color),
        )
        .with_note(format!("Hint: {}", diag.hint))
        .finish();

        // ariadne writes to any `Write` impl. We capture to a Vec<u8> buffer.
        report.write((filename, Source::from(src)), &mut output)?;
    }

    // ariadne output is valid UTF-8 (it only outputs ASCII + ANSI escape codes).
    let rendered = String::from_utf8(output)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    Ok(rendered)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Phase;

    #[test]
    fn empty_bag_renders_empty_string() {
        let bag = DiagnosticBag::new();
        let result = render_text(&bag, "plugin Gain {}", "Gain.sqns").unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn rendered_output_contains_error_code_and_hint() {
        let mut bag = DiagnosticBag::new();
        // Source: "plugin gain { input stereo\n output stereo\n}"
        // The plugin name "gain" starts at byte 7 and ends at byte 11.
        let src = "plugin gain {\n    input stereo\n    output stereo\n}";
        bag.error(
            "E0301",
            7,
            11,
            "Plugin name 'gain' must be PascalCase",
            "Did you mean 'Gain'?",
            Phase::TypeChecker,
        );
        let rendered = render_text(&bag, src, "gain.sqns").unwrap();
        // The rendered output should mention the error code and the hint
        assert!(
            rendered.contains("E0301"),
            "Expected E0301 in output:\n{rendered}"
        );
        assert!(
            rendered.contains("Did you mean 'Gain'?"),
            "Expected hint in output:\n{rendered}"
        );
    }

    #[test]
    fn multiple_diagnostics_all_rendered() {
        let mut bag = DiagnosticBag::new();
        let src = "@ plugin gain {\n}";
        bag.error("E0001", 0, 1, "Unrecognized character '@'", "Remove '@'", Phase::Lexer);
        bag.error(
            "E0301",
            9,
            13,
            "Plugin name 'gain' must be PascalCase",
            "Did you mean 'Gain'?",
            Phase::TypeChecker,
        );
        let rendered = render_text(&bag, src, "test.sqns").unwrap();
        assert!(rendered.contains("E0001"), "Missing E0001:\n{rendered}");
        assert!(rendered.contains("E0301"), "Missing E0301:\n{rendered}");
    }
}
