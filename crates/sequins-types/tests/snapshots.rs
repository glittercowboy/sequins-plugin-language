// Snapshot tests for the Sequins type checker.
//
// Each test calls check(src, filename) and snapshots either:
//   - The typed AST (on success, no errors)
//   - The DiagnosticBag JSON (on error)
//
// Snapshots are stored in tests/snapshots/ by insta.
// Run `cargo insta review` after adding new tests to accept snapshots.

use sequins_types::{check, TypedAst};
use sequins_diagnostics::DiagnosticBag;

// ── Helper: render diagnostics to JSON string for snapshotting ───────────────

fn render_errors(bag: &DiagnosticBag) -> serde_json::Value {
    let diags: Vec<serde_json::Value> = bag.diagnostics().iter().map(|d| {
        serde_json::json!({
            "code": d.code,
            "span_start": d.span_start,
            "span_end": d.span_end,
            "message": d.message,
            "hint": d.hint,
            "phase": format!("{:?}", d.phase),
            "severity": format!("{:?}", d.severity),
        })
    }).collect();
    serde_json::json!({
        "error_count": bag.len(),
        "diagnostics": diags,
    })
}

// ── Test 1: Valid minimal plugin (input + output stereo) ─────────────────────

#[test]
fn valid_minimal_plugin() {
    let src = "plugin Gain {\n  input stereo\n  output stereo\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(!bag.has_errors(), "Expected no errors but got: {:?}", bag.diagnostics());
    assert!(typed_ast.is_some(), "Expected typed AST to be produced");

    insta::assert_debug_snapshot!(typed_ast.unwrap());
}

// ── Test 2: Valid plugin with sample_rate ─────────────────────────────────────

#[test]
fn valid_plugin_with_sample_rate() {
    let src = "plugin Gain {\n  input stereo\n  output stereo\n  sample_rate\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(!bag.has_errors(), "Expected no errors but got: {:?}", bag.diagnostics());
    assert!(typed_ast.is_some());

    insta::assert_debug_snapshot!(typed_ast.unwrap());
}

// ── Test 3: Plugin name "gain" (lowercase, not PascalCase) ───────────────────

#[test]
fn plugin_name_lowercase_e0300() {
    // "gain" starts with lowercase — E0300
    let src = "plugin gain {\n  input stereo\n  output stereo\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    // The name is wrong but we still parse and type-check — errors collected
    assert!(bag.has_errors());
    insta::assert_debug_snapshot!("plugin_name_lowercase_errors", render_errors(&bag));
    let _ = typed_ast; // may or may not be Some depending on recovery
}

// ── Test 4: Plugin name "GAIN" (all caps) → E0350 ───────────────────────────

#[test]
fn plugin_name_all_caps_e0350() {
    let src = "plugin GAIN {\n  input stereo\n  output stereo\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(bag.has_errors());
    insta::assert_debug_snapshot!("plugin_name_all_caps_errors", render_errors(&bag));
    let _ = typed_ast;
}

// ── Test 5: Plugin name "myGain" (camelCase) → parser error ──────────────────
//
// "myGain" is lexed as SnakeIdent("my") + PascalIdent("Gain") — two tokens.
// The parser reads "my" as the plugin name (SnakeIdent accepted), then sees
// "Gain" where it expects '{' → parse error.
// The type checker sees name="my" (after parse recovery), which starts lowercase → E0300.
// Note: the full "myGain" cannot be validated as-is due to lexer tokenization.

#[test]
fn plugin_name_camel_case_parser_error() {
    let src = "plugin myGain {\n  input stereo\n  output stereo\n}";
    let (_, bag) = check(src, "test.sqns");

    assert!(bag.has_errors());
    // Produces parser/type errors — snapshot captures exact behavior
    insta::assert_debug_snapshot!("plugin_name_camel_case_errors", render_errors(&bag));
}

// ── Test 6: Missing input declaration → E0301 ────────────────────────────────

#[test]
fn missing_input_e0301() {
    let src = "plugin Gain {\n  output stereo\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(bag.has_errors());
    insta::assert_debug_snapshot!("missing_input_errors", render_errors(&bag));
    let _ = typed_ast;
}

// ── Test 7: Missing output declaration → E0302 ───────────────────────────────

#[test]
fn missing_output_e0302() {
    let src = "plugin Gain {\n  input stereo\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(bag.has_errors());
    insta::assert_debug_snapshot!("missing_output_errors", render_errors(&bag));
    let _ = typed_ast;
}

// ── Test 8: Duplicate input → E0303 ─────────────────────────────────────────

#[test]
fn duplicate_input_e0303() {
    let src = "plugin Gain {\n  input stereo\n  input stereo\n  output stereo\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(bag.has_errors());
    insta::assert_debug_snapshot!("duplicate_input_errors", render_errors(&bag));
    let _ = typed_ast;
}

// ── Test 9: Duplicate output → E0304 ────────────────────────────────────────

#[test]
fn duplicate_output_e0304() {
    let src = "plugin Gain {\n  input stereo\n  output stereo\n  output stereo\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(bag.has_errors());
    insta::assert_debug_snapshot!("duplicate_output_errors", render_errors(&bag));
    let _ = typed_ast;
}

// ── Test 10: Reserved keyword 'param' → E0400 ────────────────────────────────

#[test]
fn reserved_keyword_param_e0400() {
    let src = "plugin Gain {\n  input stereo\n  output stereo\n  param gain 0.5\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(bag.has_errors());
    insta::assert_debug_snapshot!("reserved_keyword_param_errors", render_errors(&bag));
    let _ = typed_ast;
}

// ── Test 11: Reserved keyword 'test' → E0407 ─────────────────────────────────

#[test]
fn reserved_keyword_test_e0407() {
    let src = "plugin Gain {\n  input stereo\n  output stereo\n  test my_test {}\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(bag.has_errors());
    insta::assert_debug_snapshot!("reserved_keyword_test_errors", render_errors(&bag));
    let _ = typed_ast;
}

// ── Test 12: Multiple errors in one file ─────────────────────────────────────

#[test]
fn multiple_errors_all_reported() {
    // Bad name ("gain" starts lowercase) + missing output
    // "gain" is SnakeIdent → parser accepts it → type checker emits E0300
    // Missing output → type checker emits E0302
    let src = "plugin gain {\n  input stereo\n}";
    let (_, bag) = check(src, "test.sqns");

    assert!(bag.has_errors());
    // Must report both E0300 (bad name) and E0302 (missing output)
    let codes: Vec<&str> = bag.diagnostics().iter().map(|d| d.code.as_str()).collect();
    assert!(
        codes.contains(&"E0300"),
        "Expected E0300 in errors, got: {:?}", codes
    );
    assert!(
        codes.contains(&"E0302"),
        "Expected E0302 in errors, got: {:?}", codes
    );
    insta::assert_debug_snapshot!("multiple_errors", render_errors(&bag));
}

// ── Test 13: Full end-to-end (string → typed AST) ────────────────────────────

#[test]
fn full_pipeline_success() {
    let src = "plugin Chorus {\n  input stereo\n  output stereo\n}";
    let (typed_ast, bag) = check(src, "chorus.sqns");

    assert!(!bag.has_errors());
    let ast = typed_ast.expect("Pipeline should produce typed AST for valid input");
    insta::assert_debug_snapshot!(ast);
}

// ── Test 14: Error JSON includes all required fields ─────────────────────────

#[test]
fn error_json_includes_required_fields() {
    let src = "plugin gain {\n  input stereo\n  output stereo\n}";
    let (_, bag) = check(src, "test.sqns");

    assert!(bag.has_errors());
    let errors = render_errors(&bag);

    // All diagnostics must include code, span_start, span_end, message, hint, phase
    for diag in errors["diagnostics"].as_array().unwrap() {
        assert!(diag.get("code").is_some(), "Missing 'code' field");
        assert!(diag.get("span_start").is_some(), "Missing 'span_start' field");
        assert!(diag.get("span_end").is_some(), "Missing 'span_end' field");
        assert!(diag.get("message").is_some(), "Missing 'message' field");
        assert!(diag.get("hint").is_some(), "Missing 'hint' field");
        assert!(diag.get("phase").is_some(), "Missing 'phase' field");
    }
}

// ── Test 15: IoDecl nodes have AudioContext::AudioPath after type checking ────

#[test]
fn io_decl_audio_context_resolved_to_audio_path() {
    use sequins_parser::AudioContext;

    let src = "plugin Gain {\n  input stereo\n  output stereo\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(!bag.has_errors());
    let ast = typed_ast.unwrap();

    // Verify that IoDecl nodes have AudioContext::AudioPath
    for item in ast.plugin.body.iter() {
        if let sequins_parser::PluginBody::Io(io_decl) = item {
            assert_eq!(
                io_decl.audio_context,
                AudioContext::AudioPath,
                "IoDecl should have AudioContext::AudioPath after type checking"
            );
        }
    }
}

// ── Test 16: PluginDecl node has AudioContext::NonAudioPath after type checking ─

#[test]
fn plugin_decl_audio_context_resolved_to_non_audio_path() {
    use sequins_parser::AudioContext;

    let src = "plugin Gain {\n  input stereo\n  output stereo\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(!bag.has_errors());
    let ast = typed_ast.unwrap();

    assert_eq!(
        ast.plugin.audio_context,
        AudioContext::NonAudioPath,
        "PluginDecl should have AudioContext::NonAudioPath after type checking"
    );
}
