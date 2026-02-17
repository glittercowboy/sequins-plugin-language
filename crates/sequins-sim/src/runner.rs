// runner.rs — TestRunner: executes a test suite against a SfgGraph.
//
// Orchestrates:
//   1. Signal generation (impulse or silence from signals.rs)
//   2. DSP simulation (SfgInterpreter from interpreter.rs)
//   3. Assertion checking (check_* functions from assertions.rs)
//   4. Timing and result collection
//
// run_tests() is the main entry point called by the CLI test subcommand.

use serde::Serialize;

use crate::assertions::{AssertionKind, AssertionResult};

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
    _graph: &sequins_ir::graph::SfgGraph,
    _tests: &[TestCase],
) -> TestSuiteResult {
    todo!("implement run_tests")
}
