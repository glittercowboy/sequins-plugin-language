// assertions.rs — Assertion checking functions for DSP simulation output.
//
// Three assertion types are supported in Phase 3:
//   - signal_nonzero: verify that the output contains at least one non-zero sample
//   - no_denormals: verify that no output sample is subnormal (f32::is_subnormal)
//   - output_matches_reference: compare output against a reference array within tolerance
//
// Each check function returns an AssertionResult with pass/fail and optional
// FailureDetail for signal-focused diagnostics on failure.

use serde::Serialize;

/// The kind of assertion to check, parameterized with assertion-specific data.
#[derive(Debug, Clone)]
pub enum AssertionKind {
    /// Check whether the signal is nonzero (has at least one non-zero sample).
    /// `expected = true` means the signal SHOULD be nonzero (e.g. impulse through gain).
    /// `expected = false` means the signal SHOULD be all zeros (e.g. silence passthrough).
    SignalNonzero { expected: bool },

    /// Check that no output sample is subnormal.
    /// Subnormal (denormal) values cause CPU performance cliffs in DSP code.
    NoDenormals,

    /// Compare output against a reference array within a tolerance.
    /// Default tolerance is 1e-6. Fails at the first divergent sample.
    OutputMatchesReference { reference: Vec<f32>, tolerance: f32 },
}

/// The result of running a single assertion against simulation output.
#[derive(Debug, Clone, Serialize)]
pub struct AssertionResult {
    /// Human-readable name of the assertion kind.
    pub kind_name: String,
    /// Whether the assertion passed.
    pub passed: bool,
    /// Diagnostic detail when the assertion fails.
    pub failure_detail: Option<FailureDetail>,
}

/// Diagnostic data for a failed assertion — identifies the exact divergence point.
#[derive(Debug, Clone, Serialize)]
pub struct FailureDetail {
    /// Index of the first sample that caused the failure.
    pub sample_index: usize,
    /// Expected value at that sample (reference or threshold).
    pub expected: f32,
    /// Actual value produced by the simulation.
    pub actual: f32,
    /// Tolerance used for comparison (0.0 for boolean checks).
    pub tolerance: f32,
}

/// Check whether the output signal is nonzero.
///
/// If `expected = true`: passes when at least one sample is != 0.0.
/// If `expected = false`: passes when all samples are == 0.0.
///
/// On failure, reports sample_index=0 and the expectation in FailureDetail.
pub fn check_signal_nonzero(output: &[f32], expected: bool) -> AssertionResult {
    let is_nonzero = output.iter().any(|&s| s != 0.0);

    let passed = is_nonzero == expected;

    let failure_detail = if !passed {
        Some(FailureDetail {
            sample_index: 0,
            expected: if expected { 1.0 } else { 0.0 },
            actual: output.first().copied().unwrap_or(0.0),
            tolerance: 0.0,
        })
    } else {
        None
    };

    AssertionResult {
        kind_name: "signal_nonzero".to_string(),
        passed,
        failure_detail,
    }
}

/// Check that no output sample is subnormal (denormal).
///
/// Uses `f32::is_subnormal()` — stable since Rust 1.53.
/// On failure, reports the first subnormal sample index.
pub fn check_no_denormals(output: &[f32]) -> AssertionResult {
    let first_subnormal = output
        .iter()
        .enumerate()
        .find(|(_, &s)| s.is_subnormal());

    match first_subnormal {
        None => AssertionResult {
            kind_name: "no_denormals".to_string(),
            passed: true,
            failure_detail: None,
        },
        Some((index, &actual)) => AssertionResult {
            kind_name: "no_denormals".to_string(),
            passed: false,
            failure_detail: Some(FailureDetail {
                sample_index: index,
                expected: 0.0,
                actual,
                tolerance: 0.0,
            }),
        },
    }
}

/// Compare output against a reference array within tolerance.
///
/// Compares element-by-element: |output[i] - reference[i]| <= tolerance.
/// Fails at the first divergent sample and reports the expected/actual values.
pub fn check_output_matches_reference(
    output: &[f32],
    reference: &[f32],
    tolerance: f32,
) -> AssertionResult {
    let compare_len = output.len().min(reference.len());

    let first_mismatch = (0..compare_len).find(|&i| {
        (output[i] - reference[i]).abs() > tolerance
    });

    match first_mismatch {
        None => AssertionResult {
            kind_name: "output_matches_reference".to_string(),
            passed: true,
            failure_detail: None,
        },
        Some(index) => AssertionResult {
            kind_name: "output_matches_reference".to_string(),
            passed: false,
            failure_detail: Some(FailureDetail {
                sample_index: index,
                expected: reference[index],
                actual: output[index],
                tolerance,
            }),
        },
    }
}
