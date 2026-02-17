// Snapshot tests for sequins-parser.
//
// Tests cover all behaviors from the original plan plus new Phase 3 test block parsing:
//
// Original tests (1-10):
//  1. Minimal valid plugin → PluginDecl with 2 IoDecl children
//  2. plugin with sample_rate → IoDecls + SampleRateRef
//  3. Blank lines between declarations accepted
//  4. Missing closing brace → error in DiagnosticBag
//  5. Missing plugin name → error with PascalCase hint
//  6. Two errors in same file → both in DiagnosticBag (recovery works)
//  7. Span correctness: name span points to actual name bytes
//  8. All AST nodes have AudioContext::Unknown
//  9. Two declarations on one line → parse error (newline required)
// 10. Trailing newline before } → accepted
//
// Phase 3 test block tests (11-16):
// 11. Parse test block with signal impulse + signal_nonzero assertion
// 12. Parse test block with signal silence
// 13. Parse test block with output_matches_reference + tolerance
// 14. Parse plugin + multiple test blocks
// 15. Parse plugin with no test blocks — still valid
// 16. Parse test block with signal_nonzero = false

use insta::assert_debug_snapshot;
use sequins_lexer::lex;
use sequins_parser::{parse, Ast, TopLevelItem};

// Helper: tokenize and parse, panic on any diagnostic (for valid-input tests)
fn parse_valid(src: &str) -> Ast {
    let tokens = lex(src);
    let (ast, bag) = parse(tokens, src);
    assert!(
        bag.is_empty(),
        "Expected no diagnostics but got: {:?}",
        bag.diagnostics()
    );
    ast.expect("Valid source should produce an AST")
}

// Helper: tokenize and parse, return (Option<Ast>, DiagnosticBag) for error tests
fn parse_with_errors(src: &str) -> (Option<sequins_parser::Ast>, sequins_diagnostics::DiagnosticBag) {
    let tokens = lex(src);
    parse(tokens, src)
}

// Helper: extract PluginDecl from an Ast, panicking if not found
fn extract_plugin(ast: &Ast) -> &sequins_parser::PluginDecl {
    for item in &ast.items {
        if let TopLevelItem::Plugin(p) = item {
            return p;
        }
    }
    panic!("No PluginDecl found in AST items: {:?}", ast.items);
}

// ─── Test 1: Minimal valid plugin ───────────────────────────────────────────

#[test]
fn test_minimal_valid_plugin() {
    let src = "plugin Gain {\n  input stereo\n  output stereo\n}";
    let ast = parse_valid(src);
    assert_debug_snapshot!(ast);
}

// ─── Test 2: Plugin with sample_rate ────────────────────────────────────────

#[test]
fn test_plugin_with_sample_rate() {
    let src = "plugin Gain {\n  input stereo\n  output stereo\n  sample_rate\n}";
    let ast = parse_valid(src);
    assert_debug_snapshot!(ast);
}

// ─── Test 3: Blank lines between declarations are accepted ───────────────────

#[test]
fn test_blank_lines_between_declarations() {
    let src = "plugin Gain {\n\n  input stereo\n\n  output stereo\n\n}";
    let ast = parse_valid(src);
    assert_debug_snapshot!(ast);
}

// ─── Test 4: Missing closing brace → error, no panic ────────────────────────

#[test]
fn test_missing_closing_brace() {
    let src = "plugin Gain {\n  input stereo\n  output stereo\n";
    let (ast, bag) = parse_with_errors(src);
    assert!(bag.has_errors(), "Missing }} should produce an error");
    assert_debug_snapshot!("missing_brace_errors", bag.diagnostics());
    // AST may be partial but we don't assert on it (recovery may produce Some or None)
    let _ = ast;
}

// ─── Test 5: Missing plugin name → error with PascalCase hint ───────────────

#[test]
fn test_missing_plugin_name() {
    let src = "plugin {\n  input stereo\n}";
    let (ast, bag) = parse_with_errors(src);
    assert!(bag.has_errors(), "Missing plugin name should produce an error");
    // At least one diagnostic should mention PascalCase
    let hints: Vec<&str> = bag.diagnostics().iter().map(|d| d.hint.as_str()).collect();
    assert!(
        hints.iter().any(|h| h.contains("PascalCase")),
        "Expected a PascalCase hint but got: {:?}",
        hints
    );
    assert_debug_snapshot!("missing_name_errors", bag.diagnostics());
    let _ = ast;
}

// ─── Test 6: Two errors in same file → both reported ────────────────────────

#[test]
fn test_two_errors_both_reported() {
    // Valid items interleaved with invalid items — error recovery emits an error for
    // each invalid segment and continues so the next valid item is still parsed.
    // Pattern: bad → good → bad — ensures parser recovers between errors.
    let src = "plugin Gain {\n  param foo\n  output stereo\n  filter bar\n  input stereo\n}";
    let (_ast, bag) = parse_with_errors(src);
    assert!(
        bag.len() >= 2,
        "Expected at least 2 errors (one per bad body item), got {}: {:?}",
        bag.len(),
        bag.diagnostics()
    );
    assert_debug_snapshot!("two_errors_bag", bag.diagnostics());
}

// ─── Test 7: Span correctness — name span points to actual bytes ─────────────

#[test]
fn test_name_span_correctness() {
    // "Gain" starts at byte 7 in "plugin Gain {\n  ..."
    let src = "plugin Gain {\n  input stereo\n  output stereo\n}";
    let tokens = lex(src);
    let (ast, _bag) = parse(tokens, src);
    let ast = ast.expect("Valid source should parse");
    let decl = extract_plugin(&ast);
    // "plugin " is 7 bytes; "Gain" starts at byte 7 and is 4 bytes (ends at 11)
    assert_eq!(&src[decl.name_span.start..decl.name_span.end], "Gain",
        "name_span should point to 'Gain' in source");
    assert_eq!(decl.name_span.start, 7);
    assert_eq!(decl.name_span.end, 11);
}

// ─── Test 8: All AST nodes have AudioContext::Unknown ────────────────────────

#[test]
fn test_audio_context_unknown_on_all_nodes() {
    use sequins_parser::{AudioContext, PluginBody};

    let src = "plugin Gain {\n  input stereo\n  output stereo\n  sample_rate\n}";
    let tokens = lex(src);
    let (ast, bag) = parse(tokens, src);
    assert!(bag.is_empty());
    let ast = ast.unwrap();

    let decl = extract_plugin(&ast);
    assert_eq!(decl.audio_context, AudioContext::Unknown,
        "PluginDecl.audio_context should be Unknown");
    for item in &decl.body {
        match item {
            PluginBody::Io(io) => {
                assert_eq!(io.audio_context, AudioContext::Unknown,
                    "IoDecl.audio_context should be Unknown");
            }
            PluginBody::SampleRate(sr) => {
                assert_eq!(sr.audio_context, AudioContext::Unknown,
                    "SampleRateRef.audio_context should be Unknown");
            }
        }
    }
}

// ─── Test 9: Two declarations on one line → parse error ─────────────────────

#[test]
fn test_two_decls_on_same_line_is_error() {
    // "input stereo output stereo" — no newline between them — must fail
    let src = "plugin Gain {\n  input stereo output stereo\n}";
    let (_ast, bag) = parse_with_errors(src);
    assert!(
        bag.has_errors(),
        "Two declarations on one line (no newline separator) should be a parse error"
    );
    assert_debug_snapshot!("same_line_decls_errors", bag.diagnostics());
}

// ─── Test 10: Trailing newline before } is accepted ──────────────────────────

#[test]
fn test_trailing_newline_before_close_brace_accepted() {
    // After last declaration, a newline before } should be fine
    let src = "plugin Gain {\n  input stereo\n  output stereo\n\n}";
    let ast = parse_valid(src);
    assert_debug_snapshot!("trailing_newline_accepted", ast);
}

// ─── Test 11: Test block with signal impulse + signal_nonzero ───────────────

#[test]
fn test_parse_test_block_impulse() {
    let src = "plugin Gain {\n  input stereo\n  output stereo\n}\n\ntest gain_impulse {\n  signal impulse\n  assert signal_nonzero\n  assert no_denormals\n}\n";
    let ast = parse_valid(src);
    assert_debug_snapshot!(ast);
}

// ─── Test 12: Test block with signal silence ─────────────────────────────────

#[test]
fn test_parse_test_block_silence() {
    let src = "plugin Gain {\n  input stereo\n  output stereo\n}\n\ntest gain_silence {\n  signal silence\n  assert signal_nonzero = false\n  assert no_denormals\n}\n";
    let ast = parse_valid(src);
    assert_debug_snapshot!(ast);
}

// ─── Test 13: Test block with output_matches_reference + tolerance ───────────

#[test]
fn test_parse_test_block_output_reference() {
    let src = "plugin Gain {\n  input stereo\n  output stereo\n}\n\ntest gain_reference {\n  signal impulse\n  assert output_matches_reference [1.0, 0.0, 0.0, 0.0] tolerance 1e-6\n}\n";
    let ast = parse_valid(src);
    assert_debug_snapshot!(ast);
}

// ─── Test 14: Plugin + multiple test blocks ──────────────────────────────────

#[test]
fn test_parse_plugin_with_tests() {
    let src = concat!(
        "plugin GainPlugin {\n",
        "  input stereo\n",
        "  output stereo\n",
        "  sample_rate\n",
        "}\n",
        "\n",
        "test gain_impulse {\n",
        "  signal impulse\n",
        "  assert signal_nonzero\n",
        "  assert no_denormals\n",
        "}\n",
        "\n",
        "test gain_silence {\n",
        "  signal silence\n",
        "  assert signal_nonzero = false\n",
        "  assert no_denormals\n",
        "}\n",
    );
    let ast = parse_valid(src);
    // Verify we have 1 plugin + 2 tests
    let plugin_count = ast.items.iter().filter(|i| matches!(i, TopLevelItem::Plugin(_))).count();
    let test_count = ast.items.iter().filter(|i| matches!(i, TopLevelItem::Test(_))).count();
    assert_eq!(plugin_count, 1, "Expected exactly 1 plugin");
    assert_eq!(test_count, 2, "Expected exactly 2 test blocks");
    assert_debug_snapshot!(ast);
}

// ─── Test 15: Plugin with no test blocks — still valid ───────────────────────

#[test]
fn test_parse_no_test_blocks() {
    let src = "plugin Gain {\n  input stereo\n  output stereo\n}\n";
    let ast = parse_valid(src);
    let test_count = ast.items.iter().filter(|i| matches!(i, TopLevelItem::Test(_))).count();
    assert_eq!(test_count, 0, "Expected 0 test blocks in plugin-only file");
    assert_debug_snapshot!(ast);
}

// ─── Test 16: signal_nonzero = false ─────────────────────────────────────────

#[test]
fn test_parse_signal_nonzero_false() {
    let src = concat!(
        "plugin Gain {\n",
        "  input stereo\n",
        "  output stereo\n",
        "}\n",
        "\n",
        "test silence_check {\n",
        "  signal silence\n",
        "  assert signal_nonzero = false\n",
        "}\n",
    );
    let ast = parse_valid(src);
    // Verify the assertion was parsed as expected=false
    for item in &ast.items {
        if let TopLevelItem::Test(t) = item {
            for assertion in &t.assertions {
                if let sequins_parser::TestAssertion::SignalNonzero { expected, .. } = assertion {
                    assert!(!expected, "signal_nonzero = false should set expected=false");
                }
            }
        }
    }
    assert_debug_snapshot!(ast);
}
