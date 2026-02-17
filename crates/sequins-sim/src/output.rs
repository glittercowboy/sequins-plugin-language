// output.rs — Text and JSON rendering of test suite results.
//
// Two output formats matching the locked decisions from CONTEXT.md:
//
//   Text (default):
//     All pass:  "3/3 tests passed (12ms)"
//     Any fail:  "2/3 tests passed (18ms)\n\n  ✗ test_name\n    assertion failed ..."
//
//   JSON (--json flag):
//     { total, passed, failed, elapsed_ms, results: [...] }
//     Matches Phase 1 diagnostics JSON pattern (structured wrapper + results array).
//
// These are pure rendering functions — no side effects, no stdout.
// The CLI is responsible for printing the returned String.

use crate::runner::TestSuiteResult;

/// Render test suite results as human-readable text.
///
/// On all pass: returns minimal summary line only.
/// On any failure: appends signal-focused diagnostics for each failed test.
///
/// Pass format:    "N/N tests passed (Xms)"
/// Failure format: "N/M tests passed (Xms)\n\n  ✗ test_name\n    assertion_name failed ..."
pub fn render_text(result: &TestSuiteResult) -> String {
    let summary = format!(
        "{}/{} tests passed ({}ms)",
        result.passed, result.total, result.elapsed_ms
    );

    if result.failed == 0 {
        return summary;
    }

    let mut output = summary;

    for test_result in &result.results {
        if test_result.passed {
            continue;
        }

        output.push_str(&format!("\n\n  \u{2717} {}", test_result.name));

        for assertion in &test_result.assertion_results {
            if assertion.passed {
                continue;
            }

            match &assertion.failure_detail {
                None => {
                    output.push_str(&format!("\n    {} failed", assertion.kind_name));
                }
                Some(detail) => {
                    output.push_str(&format!(
                        "\n    {} failed at sample {}",
                        assertion.kind_name, detail.sample_index
                    ));
                    output.push_str(&format!("\n    expected: {:.*}", 6, detail.expected));
                    output.push_str(&format!("\n    actual:   {:.*}", 6, detail.actual));
                    if detail.tolerance > 0.0 {
                        output.push_str(&format!("\n    tolerance: {:e}", detail.tolerance));
                    }
                }
            }
        }
    }

    output
}

/// Render test suite results as JSON.
///
/// Output structure:
/// ```json
/// {
///   "total": 3,
///   "passed": 2,
///   "failed": 1,
///   "elapsed_ms": 18,
///   "results": [...]
/// }
/// ```
///
/// Matches the Phase 1 diagnostics JSON pattern: structured wrapper + results array.
/// serde_json::to_string_pretty is used for human-readable output.
pub fn render_json(result: &TestSuiteResult) -> String {
    serde_json::to_string_pretty(result)
        .expect("TestSuiteResult must always be serializable to JSON — all fields implement Serialize")
}
