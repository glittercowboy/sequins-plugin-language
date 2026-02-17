// tests/snapshots.rs — Integration tests for sequins-sim.
//
// RED phase: all tests here should fail with todo!() panics until Task 2 (GREEN phase).
//
// Tests cover:
//   - Signal generation (impulse, silence)
//   - DSP simulation (unity gain, half gain override)
//   - Assertion checks (signal_nonzero, no_denormals, output_matches_reference)
//   - Test runner (all pass, with failure)
//   - Output rendering (text pass, text fail, JSON) — snapshot tests

use sequins_sim::assertions::{
    AssertionKind, check_no_denormals, check_output_matches_reference, check_signal_nonzero,
};
use sequins_sim::interpreter::SfgInterpreter;
use sequins_sim::output::{render_json, render_text};
use sequins_sim::runner::{SignalKind, TestCase, run_tests};
use sequins_sim::signals::{impulse, silence};

// ---------------------------------------------------------------------------
// Helper: build a gain SfgGraph via lower() for integration tests
// ---------------------------------------------------------------------------

fn make_gain_graph() -> sequins_ir::graph::SfgGraph {
    use sequins_ir::lower;
    let src = r#"plugin GainPlugin {
    input stereo
    output stereo
}"#;
    let (typed_opt, bag) = sequins_types::check(src, "gain.sqns");
    assert!(!bag.has_errors(), "test setup: {:?}", bag.diagnostics());
    let typed = typed_opt.expect("test setup: no TypedAst");
    lower(&typed, "gain.sqns")
}

// ---------------------------------------------------------------------------
// Signal generation tests
// ---------------------------------------------------------------------------

#[test]
fn test_impulse_signal() {
    let sig = impulse(4);
    assert_eq!(sig, vec![1.0f32, 0.0, 0.0, 0.0], "impulse(4) must be [1.0, 0.0, 0.0, 0.0]");
}

#[test]
fn test_silence_signal() {
    let sig = silence(4);
    assert_eq!(sig, vec![0.0f32, 0.0, 0.0, 0.0], "silence(4) must be [0.0, 0.0, 0.0, 0.0]");
}

// ---------------------------------------------------------------------------
// DSP simulation tests
// ---------------------------------------------------------------------------

#[test]
fn test_simulate_unity_gain() {
    let graph = make_gain_graph();
    let interp = SfgInterpreter::new();
    let input = impulse(4);
    let output = interp.simulate(&graph, &input);

    assert_eq!(output.len(), 4, "output length must match input length");
    assert!(
        (output[0] - 1.0f32).abs() < 1e-6,
        "unity gain on impulse: output[0] must be ~1.0, got {}",
        output[0]
    );
    assert!(
        (output[1] - 0.0f32).abs() < 1e-6,
        "unity gain on impulse: output[1] must be ~0.0, got {}",
        output[1]
    );
}

#[test]
fn test_simulate_half_gain_override() {
    let graph = make_gain_graph();
    let interp = SfgInterpreter::new().with_gain(0.5);
    let input = impulse(4);
    let output = interp.simulate(&graph, &input);

    assert_eq!(output.len(), 4, "output length must match input length");
    assert!(
        (output[0] - 0.5f32).abs() < 1e-6,
        "half gain on impulse: output[0] must be ~0.5, got {}",
        output[0]
    );
    assert!(
        (output[1] - 0.0f32).abs() < 1e-6,
        "half gain on impulse: output[1] must be ~0.0, got {}",
        output[1]
    );
}

// ---------------------------------------------------------------------------
// Assertion tests: signal_nonzero
// ---------------------------------------------------------------------------

#[test]
fn test_signal_nonzero_pass() {
    let result = check_signal_nonzero(&[1.0f32, 0.0], true);
    assert!(result.passed, "signal_nonzero should pass when output contains a non-zero sample");
    assert!(result.failure_detail.is_none(), "no failure detail on pass");
}

#[test]
fn test_signal_nonzero_fail() {
    let result = check_signal_nonzero(&[0.0f32, 0.0], true);
    assert!(!result.passed, "signal_nonzero should fail when output is all zeros");
    assert!(result.failure_detail.is_some(), "failure detail required on fail");
}

// ---------------------------------------------------------------------------
// Assertion tests: no_denormals
// ---------------------------------------------------------------------------

#[test]
fn test_no_denormals_pass() {
    let result = check_no_denormals(&[1.0f32, 0.0]);
    assert!(result.passed, "no_denormals should pass when no subnormal values present");
    assert!(result.failure_detail.is_none(), "no failure detail on pass");
}

#[test]
fn test_no_denormals_fail() {
    // f32::MIN_POSITIVE / 2.0 is a subnormal (denormal) value
    let denormal = f32::MIN_POSITIVE / 2.0;
    assert!(denormal.is_subnormal(), "test setup: value must be subnormal");
    let result = check_no_denormals(&[denormal]);
    assert!(!result.passed, "no_denormals should fail when a subnormal value is present");
    assert!(result.failure_detail.is_some(), "failure detail required on fail");
    let detail = result.failure_detail.unwrap();
    assert_eq!(detail.sample_index, 0, "first subnormal is at index 0");
}

// ---------------------------------------------------------------------------
// Assertion tests: output_matches_reference
// ---------------------------------------------------------------------------

#[test]
fn test_output_matches_reference_pass() {
    let result = check_output_matches_reference(&[1.0f32, 0.0], &[1.0f32, 0.0], 1e-6);
    assert!(result.passed, "output_matches_reference should pass when within tolerance");
    assert!(result.failure_detail.is_none(), "no failure detail on pass");
}

#[test]
fn test_output_matches_reference_fail() {
    let result = check_output_matches_reference(&[0.5f32], &[1.0f32], 1e-6);
    assert!(!result.passed, "output_matches_reference should fail when outside tolerance");
    let detail = result.failure_detail.expect("failure detail required on fail");
    assert_eq!(detail.sample_index, 0, "failure at sample 0");
    assert!((detail.expected - 1.0f32).abs() < 1e-9, "expected value is 1.0");
    assert!((detail.actual - 0.5f32).abs() < 1e-9, "actual value is 0.5");
    assert!((detail.tolerance - 1e-6f32).abs() < 1e-9, "tolerance is 1e-6");
}

// ---------------------------------------------------------------------------
// TestRunner tests
// ---------------------------------------------------------------------------

#[test]
fn test_runner_all_pass() {
    let graph = make_gain_graph();
    let tests = vec![TestCase {
        name: "unity_gain_nonzero".to_string(),
        signal: SignalKind::Impulse,
        assertions: vec![AssertionKind::SignalNonzero { expected: true }],
    }];
    let result = run_tests(&graph, &tests);
    assert_eq!(result.total, 1, "one test case");
    assert_eq!(result.passed, 1, "should pass");
    assert_eq!(result.failed, 0, "no failures");
}

#[test]
fn test_runner_with_failure() {
    let graph = make_gain_graph();
    // A silence signal through gain should produce all zeros.
    // signal_nonzero with expected=true should fail.
    let tests = vec![TestCase {
        name: "silence_should_fail_nonzero".to_string(),
        signal: SignalKind::Silence,
        assertions: vec![AssertionKind::SignalNonzero { expected: true }],
    }];
    let result = run_tests(&graph, &tests);
    assert_eq!(result.total, 1, "one test case");
    assert_eq!(result.failed, 1, "one failure");
    assert_eq!(result.passed, 0, "no passes");
}

// ---------------------------------------------------------------------------
// Output rendering snapshot tests
// ---------------------------------------------------------------------------

#[test]
fn test_render_text_pass_snapshot() {
    let graph = make_gain_graph();
    let tests = vec![
        TestCase {
            name: "impulse_nonzero".to_string(),
            signal: SignalKind::Impulse,
            assertions: vec![AssertionKind::SignalNonzero { expected: true }],
        },
        TestCase {
            name: "impulse_no_denormals".to_string(),
            signal: SignalKind::Impulse,
            assertions: vec![AssertionKind::NoDenormals],
        },
    ];
    let result = run_tests(&graph, &tests);
    let text = render_text(&result);
    // Snapshot the text output for pass case
    insta::assert_snapshot!("render_text_pass", text);
}

#[test]
fn test_render_text_fail_snapshot() {
    let graph = make_gain_graph();
    // Silence through gain produces zeros — signal_nonzero(expected=true) fails
    let tests = vec![
        TestCase {
            name: "impulse_ok".to_string(),
            signal: SignalKind::Impulse,
            assertions: vec![AssertionKind::SignalNonzero { expected: true }],
        },
        TestCase {
            name: "silence_wrong_nonzero".to_string(),
            signal: SignalKind::Silence,
            assertions: vec![AssertionKind::SignalNonzero { expected: true }],
        },
    ];
    let result = run_tests(&graph, &tests);
    let text = render_text(&result);
    // Snapshot the text output for fail case
    insta::assert_snapshot!("render_text_fail", text);
}

#[test]
fn test_render_json_snapshot() {
    let graph = make_gain_graph();
    let tests = vec![TestCase {
        name: "reference_match".to_string(),
        signal: SignalKind::Impulse,
        assertions: vec![AssertionKind::OutputMatchesReference {
            reference: vec![1.0f32, 0.0, 0.0, 0.0],
            tolerance: 1e-6,
        }],
    }];
    let result = run_tests(&graph, &tests);
    let json_str = render_json(&result);
    // Verify it's valid JSON
    let _: serde_json::Value = serde_json::from_str(&json_str)
        .expect("render_json must produce valid JSON");
    insta::assert_snapshot!("render_json", json_str);
}
