// Snapshot tests for the Sequins type checker.
//
// Each test calls check(src, filename) and snapshots either:
//   - The typed AST (on success, no errors)
//   - The DiagnosticBag JSON (on error)
//
// Snapshots are stored in tests/snapshots/ by insta.
// Run `cargo insta review` after adding new tests to accept snapshots.

use sequins_types::check;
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

// ── Test 10: 'param' inside plugin body → parse error (no longer E0400) ───────
//
// Phase 4: 'param' is now an active keyword, not reserved.
// Using 'param' inside a plugin body (not a top-level params block) produces a
// parser error (E0102 — unexpected token) rather than E0400 reserved error.

#[test]
fn param_inside_plugin_body_parse_error() {
    let src = "plugin Gain {\n  input stereo\n  output stereo\n  param gain 0.5\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    // Still has errors — just parse errors, not E0400
    assert!(bag.has_errors());
    let codes: Vec<&str> = bag.diagnostics().iter().map(|d| d.code.as_str()).collect();
    assert!(
        !codes.contains(&"E0400"),
        "'param' must not produce E0400 in Phase 4 — it is an active keyword, got: {:?}", codes
    );
    insta::assert_debug_snapshot!("param_inside_plugin_body_errors", render_errors(&bag));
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

// ── Test 17: Param default out of range → E0310 ──────────────────────────────

#[test]
fn param_default_out_of_range_e0310() {
    // default 50000 is above range_max 20000
    let src = "plugin Filter {\n  input stereo\n  output stereo\n}\n\nparams {\n  param freq: Hz = 50000 [20..20000]\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(bag.has_errors());
    let codes: Vec<&str> = bag.diagnostics().iter().map(|d| d.code.as_str()).collect();
    assert!(
        codes.contains(&"E0310"),
        "Expected E0310 for out-of-range default, got: {:?}", codes
    );
    insta::assert_debug_snapshot!("param_default_out_of_range_errors", render_errors(&bag));
    let _ = typed_ast;
}

// ── Test 18: Param inverted range → E0311 ────────────────────────────────────

#[test]
fn param_inverted_range_e0311() {
    // range_min 20000 >= range_max 20 — inverted
    let src = "plugin Filter {\n  input stereo\n  output stereo\n}\n\nparams {\n  param freq: Hz = 440 [20000..20]\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(bag.has_errors());
    let codes: Vec<&str> = bag.diagnostics().iter().map(|d| d.code.as_str()).collect();
    assert!(
        codes.contains(&"E0311"),
        "Expected E0311 for inverted range, got: {:?}", codes
    );
    insta::assert_debug_snapshot!("param_inverted_range_errors", render_errors(&bag));
    let _ = typed_ast;
}

// ── Test 19: Valid params block → no errors ───────────────────────────────────

#[test]
fn valid_params_block_no_errors() {
    let src = "plugin Filter {\n  input stereo\n  output stereo\n}\n\nparams {\n  param freq: Hz = 440 [20..20000]\n  param q: Linear = 0.7 [0.1..10.0]\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(!bag.has_errors(), "Expected no errors but got: {:?}", bag.diagnostics());
    let ast = typed_ast.unwrap();
    assert_eq!(ast.params.len(), 2, "Expected 2 params");
    assert_eq!(ast.params[0].name, "freq");
    assert_eq!(ast.params[1].name, "q");
}

// ── Test 20: Duplicate param name → E0312 ────────────────────────────────────

#[test]
fn param_duplicate_name_e0312() {
    let src = "plugin Filter {\n  input stereo\n  output stereo\n}\n\nparams {\n  param freq: Hz = 440 [20..20000]\n  param freq: Ms = 10 [1..1000]\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(bag.has_errors());
    let codes: Vec<&str> = bag.diagnostics().iter().map(|d| d.code.as_str()).collect();
    assert!(
        codes.contains(&"E0312"),
        "Expected E0312 for duplicate param name, got: {:?}", codes
    );
    insta::assert_debug_snapshot!("param_duplicate_name_errors", render_errors(&bag));
    let _ = typed_ast;
}

// ── Test 21: Valid process block → no errors ─────────────────────────────────

#[test]
fn valid_process_block_no_errors() {
    let src = "plugin Filter {\n  input stereo\n  output stereo\n}\n\nprocess {\n  input -> output\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    assert!(!bag.has_errors(), "Expected no errors but got: {:?}", bag.diagnostics());
    let ast = typed_ast.unwrap();
    assert!(ast.process.is_some(), "Expected process block in TypedAst");
}

// ── Test 22: param/filter/delay/osc/env are not reserved in Phase 4 ──────────

#[test]
fn phase4_keywords_not_reserved() {
    // A valid .sqns with params and process blocks using Phase 4 keywords
    let src = "plugin Filter {\n  input stereo\n  output stereo\n}\n\nparams {\n  param cutoff: Hz = 1000 [20..20000]\n}";
    let (typed_ast, bag) = check(src, "test.sqns");

    // No E0400-E0404 reserved errors
    let codes: Vec<&str> = bag.diagnostics().iter().map(|d| d.code.as_str()).collect();
    for code in &["E0400", "E0401", "E0402", "E0403", "E0404", "E0405"] {
        assert!(
            !codes.contains(code),
            "Phase 4 keyword must not produce {} reserved error, got: {:?}", code, codes
        );
    }
    assert!(!bag.has_errors(), "Expected no errors but got: {:?}", bag.diagnostics());
    assert!(typed_ast.is_some());
}
