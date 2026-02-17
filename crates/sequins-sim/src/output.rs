// output.rs — Text and JSON rendering of test suite results.
//
// Two output formats matching the locked decisions from CONTEXT.md:
//
//   Text (default):
//     Pass:    "3/3 tests passed (12ms)"
//     Fail:    "2/3 tests passed (18ms)\n\n  ✗ test_name\n    assertion failed at sample 0\n    ..."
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
/// Format:
///   Pass:  "N/N tests passed (Xms)"
///   Fail:  "N/M tests passed (Xms)\n\n  ✗ test_name\n    assertion_name failed ..."
pub fn render_text(_result: &TestSuiteResult) -> String {
    todo!("implement render_text")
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
///   "results": [
///     {
///       "name": "test_name",
///       "passed": false,
///       "assertion_results": [...]
///     }
///   ]
/// }
/// ```
///
/// Matches the Phase 1 diagnostics JSON pattern: structured wrapper + results array.
pub fn render_json(_result: &TestSuiteResult) -> String {
    todo!("implement render_json")
}
