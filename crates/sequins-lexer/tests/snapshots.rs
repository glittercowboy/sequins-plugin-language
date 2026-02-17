// Snapshot tests for the Sequins lexer.
// These tests lock the token output for all Phase 1 syntax.
// Written in RED phase — all tests fail until token.rs and lexer.rs are implemented.
//
// Run: cargo test -p sequins-lexer
// Accept snapshots: cargo insta review

use sequins_lexer::lex_vec;

// Helper: lex source and collect into a Vec of (Token, span) debug strings.
// We use lex_vec() which returns Vec<(Token, SimpleSpan)> for snapshot testing.

// --- Test 1: Minimal valid plugin ---
// Expected: [Plugin, PascalIdent, LBrace, Newline, Input, Stereo, Newline, Output, Stereo, Newline, RBrace]
#[test]
fn test_minimal_valid_plugin() {
    let src = "plugin Gain {\n  input stereo\n  output stereo\n}";
    let tokens = lex_vec(src);
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 2: Reserved keyword "param" lexes to Token::Param, not SnakeIdent ---
#[test]
fn test_param_is_reserved_keyword() {
    let tokens = lex_vec("param");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 3: All reserved keywords lex to their respective variants ---
#[test]
fn test_all_reserved_keywords() {
    let src = "param filter delay osc env route import test";
    let tokens = lex_vec(src);
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 4: Line comment is skipped entirely, not in token stream ---
#[test]
fn test_line_comment_skipped() {
    let tokens = lex_vec("// this is a comment");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 5: Comment before newline — newline still produced ---
#[test]
fn test_comment_before_newline_produces_newline() {
    let tokens = lex_vec("plugin Gain // the plugin\n");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 6: Multiple blank lines produce multiple Newline tokens ---
#[test]
fn test_multiple_blank_lines() {
    let tokens = lex_vec("\n\n\n");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 7: Unrecognized character produces Token::Error with correct span ---
#[test]
fn test_unrecognized_character_produces_error() {
    let tokens = lex_vec("@");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 8: PascalCase identifier "MyGain" lexes to PascalIdent ---
#[test]
fn test_pascal_ident() {
    let tokens = lex_vec("MyGain");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 9: snake_case identifier "my_param" lexes to SnakeIdent ---
#[test]
fn test_snake_ident() {
    let tokens = lex_vec("my_param");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 10: String literal lexes to StringLit ---
#[test]
fn test_string_literal() {
    let tokens = lex_vec(r#""hello world""#);
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 11: Integer literal lexes to Integer ---
#[test]
fn test_integer_literal() {
    let tokens = lex_vec("44100");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 12: Tabs and spaces between tokens are skipped, not in output ---
#[test]
fn test_whitespace_skipped() {
    let tokens = lex_vec("plugin\t  Gain");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 13: sample_rate lexes to Token::SampleRate, not SnakeIdent ---
#[test]
fn test_sample_rate_is_keyword() {
    let tokens = lex_vec("sample_rate");
    insta::assert_debug_snapshot!(tokens);
}

// ─── Phase 4 token tests ─────────────────────────────────────────────────────

// --- Test 14: Arrow `->` lexes as Token::Arrow distinct from minus and greater-than ---
#[test]
fn test_arrow_token() {
    let tokens = lex_vec("->");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 15: Arrow in routing context: `input -> output` ---
#[test]
fn test_arrow_in_routing_context() {
    let tokens = lex_vec("input -> output");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 16: DotDot `..` in range syntax: `20..20000` ---
#[test]
fn test_dotdot_in_range() {
    let tokens = lex_vec("[20..20000]");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 17: Dot `.` for channel access: `input.left` ---
#[test]
fn test_dot_channel_access() {
    let tokens = lex_vec("input.left");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 18: LParen and RParen for DSP primitive arguments ---
#[test]
fn test_parens_for_dsp_args() {
    let tokens = lex_vec("gain(0.5)");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 19: process keyword lexes as Token::Process ---
#[test]
fn test_process_keyword() {
    let tokens = lex_vec("process");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 20: params keyword lexes as Token::Params ---
#[test]
fn test_params_keyword() {
    let tokens = lex_vec("params");
    insta::assert_debug_snapshot!(tokens);
}

// --- Test 21: let keyword lexes as Token::Let ---
#[test]
fn test_let_keyword() {
    let tokens = lex_vec("let");
    insta::assert_debug_snapshot!(tokens);
}
