// sequins-cli/test_cmd.rs — Implements the `sequins test` command.
//
// Pipeline:
//   1. Read .sqns source file
//   2. Parse + type-check (sequins_types::check) — validates plugin structure
//   3. Extract TestDecl items from the TypedAst
//   4. If no test blocks found: print "0 tests found" and return Ok
//   5. Lower the plugin to SfgGraph (via sequins_ir::lower)
//   6. Graph validate (sequins_ir::graph_validate) — cycle check, emit errors on failure
//   7. Convert TestDecl items to sequins_sim::TestCase structs
//   8. Call sequins_sim::run_tests(graph, cases)
//   9. Render results (text or JSON via --json flag)
//  10. Return Ok if all pass, Err if any fail (exit code 1)
//
// The `sequins test` command is the Phase 3 user-facing deliverable (TOOL-05).
// It runs DSP simulation against inline test blocks in milliseconds — no DAW needed.

use std::fs;
use std::path::Path;

use sequins_diagnostics::render_text as render_diagnostics;
use sequins_ir::{graph_validate, lower, validate_raw_dsp_rt_safety, validate_raw_dsp_warning};
use sequins_parser::{TestAssertion, TestDecl, TestSignal};
use sequins_sim::{
    assertions::AssertionKind,
    output::{render_json, render_text},
    runner::{run_tests, SignalKind, TestCase},
};
use sequins_types::check;

/// Run the `sequins test` command.
///
/// Reads the .sqns file, parses it, extracts test blocks, runs DSP simulation,
/// and prints results. Returns Ok if all tests pass, Err on any failure.
///
/// Exit codes:
///   0 — all tests passed (or no tests found)
///   1 — one or more tests failed, or compilation/graph error
pub fn run_test(sqns_path: &Path, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    // ── Step 1: Read source file ───────────────────────────────────────────────
    let filename = sqns_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown.sqns");

    let src = fs::read_to_string(sqns_path).map_err(|e| {
        format!("Cannot read '{}': {e}", sqns_path.display())
    })?;

    // ── Step 2: Parse + type-check ────────────────────────────────────────────
    let (typed_opt, bag) = check(&src, filename);

    if bag.has_errors() {
        let rendered = render_diagnostics(&bag, &src, filename)?;
        eprint!("{rendered}");
        return Err("Sequins compilation failed".into());
    }

    // If no errors, typed_opt is always Some.
    let typed = typed_opt.expect("check() returned no TypedAst despite no errors");

    // ── Step 3: Extract test blocks ────────────────────────────────────────────
    let test_decls: Vec<TestDecl> = typed.tests.clone();

    // ── Step 4: Handle no test blocks ─────────────────────────────────────────
    if test_decls.is_empty() {
        println!("0 tests found — add test blocks to {} to use sequins test", filename);
        return Ok(());
    }

    // ── Step 5: Lower plugin to SFG IR ────────────────────────────────────────
    let graph = lower(&typed, filename);

    // ── Step 6: Validate the graph (cycle detection + RT-safety) ──────────────
    let mut validate_bag = graph_validate(&graph);

    // SAFE-01: Emit W0002 warning for every raw_dsp block.
    validate_raw_dsp_warning(&graph, &mut validate_bag);

    // SAFE-02: RT-safety static analysis — E0600 for allocation patterns in raw_dsp.
    validate_raw_dsp_rt_safety(&graph, &mut validate_bag);

    if validate_bag.has_errors() {
        let rendered = render_diagnostics(&validate_bag, &src, filename)?;
        eprint!("{rendered}");
        return Err("Signal flow graph validation failed".into());
    }

    // ── Step 7: Convert TestDecl → TestCase ───────────────────────────────────
    let test_cases: Vec<TestCase> = test_decls
        .into_iter()
        .map(convert_test_decl)
        .collect();

    // ── Step 8: Run simulation ─────────────────────────────────────────────────
    let suite_result = run_tests(&graph, &test_cases);

    // ── Step 9: Render and print results ──────────────────────────────────────
    if json {
        println!("{}", render_json(&suite_result));
    } else {
        println!("{}", render_text(&suite_result));
    }

    // ── Step 10: Return Ok/Err based on pass/fail ─────────────────────────────
    if suite_result.failed > 0 {
        Err(format!(
            "{}/{} tests failed",
            suite_result.failed, suite_result.total
        )
        .into())
    } else {
        Ok(())
    }
}

/// Convert a TestDecl AST node to a sequins_sim::TestCase struct.
///
/// Maps TestSignal → SignalKind and Vec<TestAssertion> → Vec<AssertionKind>.
/// This is the bridge between the parser AST and the simulation engine.
fn convert_test_decl(decl: TestDecl) -> TestCase {
    let signal = match decl.signal {
        TestSignal::Impulse => SignalKind::Impulse,
        TestSignal::Silence => SignalKind::Silence,
    };

    let assertions: Vec<AssertionKind> = decl
        .assertions
        .into_iter()
        .map(convert_assertion)
        .collect();

    TestCase {
        name: decl.name,
        signal,
        assertions,
    }
}

/// Convert a TestAssertion AST node to a sequins_sim::AssertionKind.
fn convert_assertion(assertion: TestAssertion) -> AssertionKind {
    match assertion {
        TestAssertion::SignalNonzero { expected, .. } => {
            AssertionKind::SignalNonzero { expected }
        }
        TestAssertion::NoDenormals { .. } => AssertionKind::NoDenormals,
        TestAssertion::OutputMatchesReference { reference, tolerance, .. } => {
            AssertionKind::OutputMatchesReference { reference, tolerance }
        }
    }
}
