// runner.rs — TestRunner: executes a test suite against a SfgGraph.
//
// Orchestrates:
//   1. Signal generation (impulse or silence from signals.rs)
//   2. DSP simulation (SfgInterpreter from interpreter.rs)
//   3. Assertion checking (check_* functions from assertions.rs)
//   4. Timing and result collection
//
// run_tests() is the main entry point called by the CLI test subcommand.
// It uses N_SAMPLES (64) samples per test case — enough to capture the
// impulse response of a gain node while keeping the suite fast.

use std::time::Instant;

use serde::Serialize;

use crate::assertions::{AssertionKind, AssertionResult, check_no_denormals, check_output_matches_reference, check_signal_nonzero};
use crate::interpreter::{SfgInterpreter, N_SAMPLES};
use crate::signals::{impulse, silence};

/// The kind of test signal to use as simulation input.
#[derive(Debug, Clone)]
pub enum SignalKind {
    /// Single-sample spike at t=0, then silence.
    /// The standard signal for measuring gain transfer functions.
    Impulse,
    /// All-zero signal.
    /// Used to verify no self-oscillation or DC offset.
    Silence,
}

/// A single test case with its signal and assertions.
#[derive(Debug, Clone)]
pub struct TestCase {
    /// Human-readable name of the test case (e.g. "gain_unity_pass").
    pub name: String,
    /// The signal to use as simulation input.
    pub signal: SignalKind,
    /// Assertions to check against the simulation output.
    pub assertions: Vec<AssertionKind>,
}

/// Result of running a single test case.
#[derive(Debug, Clone, Serialize)]
pub struct TestResult {
    /// Name of the test case.
    pub name: String,
    /// Whether all assertions passed.
    pub passed: bool,
    /// Results of individual assertion checks.
    pub assertion_results: Vec<AssertionResult>,
}

/// Result of running an entire test suite.
#[derive(Debug, Clone, Serialize)]
pub struct TestSuiteResult {
    /// Total number of test cases.
    pub total: usize,
    /// Number of test cases that passed all assertions.
    pub passed: usize,
    /// Number of test cases that failed at least one assertion.
    pub failed: usize,
    /// Wall-clock time for the entire suite in milliseconds.
    pub elapsed_ms: u64,
    /// Per-test results.
    pub results: Vec<TestResult>,
}

/// Run a test suite against the given SfgGraph.
///
/// For each TestCase:
///   1. Generate the signal (impulse or silence) of N_SAMPLES length
///   2. Simulate through the graph using SfgInterpreter
///   3. Check all assertions against the simulation output
///   4. Collect into TestResult
///
/// Times the entire suite and returns TestSuiteResult.
pub fn run_tests(
    graph: &sequins_ir::graph::SfgGraph,
    tests: &[TestCase],
) -> TestSuiteResult {
    let suite_start = Instant::now();
    let interpreter = SfgInterpreter::new();
    let mut results = Vec::with_capacity(tests.len());

    for test in tests {
        // 1. Generate the test signal.
        let input = match test.signal {
            SignalKind::Impulse => impulse(N_SAMPLES),
            SignalKind::Silence => silence(N_SAMPLES),
        };

        // 2. Simulate the SFG.
        let output = interpreter.simulate(graph, &input);

        // 3. Check all assertions against the simulation output.
        let assertion_results: Vec<AssertionResult> = test
            .assertions
            .iter()
            .map(|kind| match kind {
                AssertionKind::SignalNonzero { expected } => {
                    check_signal_nonzero(&output, *expected)
                }
                AssertionKind::NoDenormals => check_no_denormals(&output),
                AssertionKind::OutputMatchesReference { reference, tolerance } => {
                    check_output_matches_reference(&output, reference, *tolerance)
                }
            })
            .collect();

        // 4. A test case passes only if ALL assertions pass.
        let passed = assertion_results.iter().all(|r| r.passed);

        results.push(TestResult {
            name: test.name.clone(),
            passed,
            assertion_results,
        });
    }

    let elapsed_ms = suite_start.elapsed().as_millis() as u64;
    let passed_count = results.iter().filter(|r| r.passed).count();
    let failed_count = results.len() - passed_count;

    TestSuiteResult {
        total: results.len(),
        passed: passed_count,
        failed: failed_count,
        elapsed_ms,
        results,
    }
}
