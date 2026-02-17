// Sequins type checker — validates Phase 1 AST constructs and resolves AudioContext markers.
//
// Entry points:
//   check(src, filename)          — full pipeline: lex → parse → type check
//   check_ast(ast, src, filename) — type check only (for testing parser output directly)
//
// Error codes (E0300-E0449):
//   E0300   Plugin name must start with uppercase (starts with lowercase)
//   E0301   Plugin missing 'input' declaration
//   E0302   Plugin missing 'output' declaration
//   E0303   Duplicate 'input' declaration (more than one)
//   E0304   Duplicate 'output' declaration (more than one)
//   E0350   Plugin name is not valid PascalCase (starts uppercase but wrong casing pattern)
//   E0406   'import' reserved — future use
//
//   E0310   param default value is outside [range_min..range_max]
//   E0311   param range is empty or inverted (range_min >= range_max)
//   E0312   duplicate param name within the same params block
//
// Design:
//   - All errors are collected (no early exit) so Claude sees all issues at once
//   - Error spans come from the AST node's span field (per RESEARCH.md Pitfall 6)
//   - PascalCase validation auto-corrects the name for the hint
//   - Reserved keyword scan runs on the raw token stream before parsing
//   - test blocks are consumed by sequins-sim and passed through without type-checking
//   - params/process blocks are validated and passed to TypedAst for IR lowering

use sequins_diagnostics::{DiagnosticBag, Phase};
use sequins_lexer::{lex, lex_vec, Token};
use sequins_parser::{
    parse, Ast, IoDecl, IoKind, ParamDecl, PluginBody, PluginDecl, ProcessBlock, TestDecl,
    TopLevelItem,
};

use crate::context::resolve_audio_context;

/// The typed AST produced by the type checker.
///
/// Carries the validated plugin declaration (with AudioContext markers resolved),
/// any test declarations (passed through without type-checking — they are
/// consumed by sequins-sim during `sequins test`), and Phase 4 params/process
/// blocks that are passed to the IR lowering step.
#[derive(Debug, Clone, PartialEq)]
pub struct TypedAst {
    /// The validated plugin declaration with resolved AudioContext markers.
    pub plugin: PluginDecl,
    /// Test declarations from the .sqns file (zero or more).
    /// Type checker does not validate test block contents — sequins-sim handles that.
    pub tests: Vec<TestDecl>,
    /// Parameter declarations from the `params { ... }` block.
    /// Empty vec if no params block is present (backward compat: synthesize gain).
    pub params: Vec<ParamDecl>,
    /// Signal routing from the `process { ... }` block.
    /// None if no process block is present (backward compat: synthesize gain→output).
    pub process: Option<ProcessBlock>,
}

/// Run the full lex → parse → type-check pipeline.
///
/// This is the main entry point for the Sequins compiler's Phase 1 frontend.
/// Returns (Some(TypedAst), bag) if parsing succeeded (even with type errors),
/// or (None, bag) if the source couldn't be parsed at all.
///
/// The returned bag always contains all errors from all phases.
pub fn check(src: &str, filename: &str) -> (Option<TypedAst>, DiagnosticBag) {
    let mut bag = DiagnosticBag::new();

    // Phase 1: Pre-scan token stream for reserved keywords and emit E04xx errors.
    // This runs before parsing so reserved keywords get specific "not yet" errors
    // rather than generic E0100 parse errors.
    scan_reserved_keywords(src, &mut bag);

    // Phase 2: Parse (lex + parse happen together via the parser's public API)
    let tokens = lex(src);
    let (ast_opt, parse_bag) = parse(tokens, src);

    // Merge parse errors (filter out E0100 errors that were caused by reserved keywords
    // we already reported — but keep all other parse errors including E0101, E0102)
    for diag in parse_bag.diagnostics() {
        // Skip generic E0100 errors that overlap with reserved keyword spans we've already reported
        if diag.code == "E0100" && bag.diagnostics().iter().any(|d| {
            // Our reserved keyword diagnostic spans overlap with this parse error span
            d.span_start <= diag.span_start && diag.span_end <= d.span_end
        }) {
            continue;
        }
        bag.error(
            diag.code.clone(),
            diag.span_start,
            diag.span_end,
            diag.message.clone(),
            diag.hint.clone(),
            diag.phase.clone(),
        );
    }

    // Phase 3: Type check the AST if we got one
    let typed = ast_opt.and_then(|ast| {
        check_ast_inner(ast, src, filename, &mut bag)
    });

    (typed, bag)
}

/// Type-check an already-parsed AST.
///
/// Useful for testing the type checker independently of the lexer/parser.
/// The `src` is needed only for error span context.
pub fn check_ast(ast: Ast, src: &str, filename: &str) -> (Option<TypedAst>, DiagnosticBag) {
    let mut bag = DiagnosticBag::new();
    let typed = check_ast_inner(ast, src, filename, &mut bag);
    (typed, bag)
}

/// Internal type check implementation — validates and resolves a parsed AST.
///
/// Extracts exactly one PluginDecl from ast.items (error if zero or >1).
/// Passes TestDecl items through to TypedAst.tests without validation.
/// Extracts params and process blocks (at most one each) into TypedAst.
fn check_ast_inner(
    ast: Ast,
    _src: &str,
    _filename: &str,
    bag: &mut DiagnosticBag,
) -> Option<TypedAst> {
    // Extract plugins, tests, params, and process from the top-level items
    let mut plugins: Vec<PluginDecl> = Vec::new();
    let mut tests: Vec<TestDecl> = Vec::new();
    let mut params_blocks: Vec<sequins_parser::ParamsBlock> = Vec::new();
    let mut process_blocks: Vec<ProcessBlock> = Vec::new();

    for item in ast.items {
        match item {
            TopLevelItem::Plugin(p) => plugins.push(p),
            TopLevelItem::Test(t) => tests.push(t),
            TopLevelItem::Params(pb) => params_blocks.push(pb),
            TopLevelItem::Process(pb) => process_blocks.push(pb),
        }
    }

    // Validate at most one params block
    if params_blocks.len() > 1 {
        let second = &params_blocks[1];
        bag.error(
            "E0303",
            second.span.start,
            second.span.end,
            "Duplicate 'params' block — only one params block is allowed per file",
            "Remove the duplicate params block",
            Phase::TypeChecker,
        );
    }

    // Validate at most one process block
    if process_blocks.len() > 1 {
        let second = &process_blocks[1];
        bag.error(
            "E0304",
            second.span.start,
            second.span.end,
            "Duplicate 'process' block — only one process block is allowed per file",
            "Remove the duplicate process block",
            Phase::TypeChecker,
        );
    }

    // Extract the params from the first params block (if any)
    let params: Vec<ParamDecl> = params_blocks
        .into_iter()
        .next()
        .map(|pb| pb.params)
        .unwrap_or_default();

    // Validate all param declarations
    validate_param_decls(&params, bag);

    // Extract the process block (if any) — take first, ignore duplicates after error
    let process: Option<ProcessBlock> = process_blocks.into_iter().next();

    // Validate exactly one plugin
    match plugins.len() {
        0 => {
            bag.error(
                "E0300",
                0,
                0,
                "No plugin declaration found",
                "Add a plugin declaration: 'plugin PluginName { ... }'",
                Phase::TypeChecker,
            );
            return None;
        }
        1 => {} // exactly one — correct
        _ => {
            // Multiple plugins — report error at the second plugin
            let second = &plugins[1];
            bag.error(
                "E0300",
                second.span.start,
                second.span.end,
                "Only one plugin declaration is allowed per file",
                "Remove the duplicate plugin declaration",
                Phase::TypeChecker,
            );
            // Continue with first plugin
        }
    }

    let mut plugin = plugins.remove(0);

    // Validate the plugin declaration
    validate_plugin_name(&plugin, bag);
    validate_io_declarations(&plugin, bag);

    // Resolve AudioContext markers (even if there are errors — partial info is useful)
    resolve_audio_context(&mut plugin);

    Some(TypedAst { plugin, tests, params, process })
}

// ── Plugin name validation ─────────────────────────────────────────────────────

/// Validate the plugin name follows PascalCase convention.
///
/// Rules:
///   - Must start with uppercase letter → otherwise E0300
///   - Must be valid PascalCase (each word starts uppercase, no consecutive uppercase
///     except at word boundaries like "MyPlugin") → otherwise E0350
///
/// Hint includes the auto-corrected PascalCase form.
fn validate_plugin_name(plugin: &PluginDecl, bag: &mut DiagnosticBag) {
    let name = &plugin.name;
    let span = plugin.name_span;

    if name.is_empty() {
        return; // Parser would have already emitted an error
    }

    let first_char = name.chars().next().unwrap();

    if !first_char.is_uppercase() {
        // E0300: starts with lowercase — simplest correction: capitalize first letter
        let corrected = to_pascal_case(name);
        bag.error(
            "E0300",
            span.start,
            span.end,
            format!("Plugin name '{name}' must be PascalCase (start with an uppercase letter)"),
            format!("Did you mean '{corrected}'?"),
            Phase::TypeChecker,
        );
        return; // E0300 and E0350 are mutually exclusive
    }

    // First char is uppercase — check for valid PascalCase pattern
    if !is_valid_pascal_case(name) {
        let corrected = to_pascal_case(name);
        bag.error(
            "E0350",
            span.start,
            span.end,
            format!("Plugin name '{name}' is not valid PascalCase"),
            format!("Did you mean '{corrected}'?"),
            Phase::TypeChecker,
        );
    }
}

/// Check if a name follows valid PascalCase convention.
///
/// PascalCase rules:
///   - Starts with an uppercase letter ✓ (already checked by caller)
///   - No two consecutive uppercase letters (e.g., "GAIN", "MyGAIN" are invalid)
///   - Word boundaries indicated by single uppercase letter followed by lowercase(s)
///
/// Valid: "Gain", "MyGain", "LowPassFilter", "SampleDelay"
/// Invalid: "GAIN" (all caps), "GAIn" (consecutive caps), "gAIN" (starts lower)
/// Edge cases:
///   - Single char "G" → valid (single uppercase is fine)
///   - "MyGain" → valid
///   - "MyGAIN" → invalid (consecutive caps at end)
fn is_valid_pascal_case(name: &str) -> bool {
    let chars: Vec<char> = name.chars().collect();

    if chars.is_empty() {
        return false;
    }

    // Scan for consecutive uppercase letters (more than 1 in a row indicates all-caps or mixed-caps)
    let mut prev_upper = false;
    for &ch in &chars {
        if ch.is_uppercase() {
            if prev_upper {
                // Two consecutive uppercase letters — not valid PascalCase
                return false;
            }
            prev_upper = true;
        } else {
            prev_upper = false;
        }
    }

    true
}

/// Convert a name to PascalCase as the correction hint.
///
/// Handles common cases:
///   - "gain" → "Gain" (capitalize first letter)
///   - "GAIN" → "Gain" (treat all-caps as one word, capitalize only first)
///   - "myGain" → "MyGain" (capitalize first letter, preserve existing humps)
///   - "my_gain" → "MyGain" (split on underscores, capitalize each word)
///   - "GAIn" → "Gain" (treat all-caps prefix as one word)
fn to_pascal_case(name: &str) -> String {
    if name.is_empty() {
        return name.to_string();
    }

    // If all uppercase (e.g., "GAIN"), treat as one word: "Gain"
    if name.chars().all(|c| c.is_uppercase() || c.is_ascii_digit()) {
        let mut result = name.to_lowercase();
        if let Some(first) = result.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        return result;
    }

    // If contains underscores: split and capitalize each word
    if name.contains('_') {
        return name
            .split('_')
            .filter(|s| !s.is_empty())
            .map(|word| {
                let mut w = word.to_lowercase();
                if let Some(first) = w.get_mut(0..1) {
                    first.make_ascii_uppercase();
                }
                w
            })
            .collect();
    }

    // If starts with lowercase (camelCase like "myGain"): capitalize first letter, keep rest
    if name.chars().next().map(|c| c.is_lowercase()).unwrap_or(false) {
        let mut chars = name.chars();
        let first = chars.next().unwrap().to_uppercase().to_string();
        return first + chars.as_str();
    }

    // Mixed case starting with uppercase but invalid (e.g., "GAIn"):
    // Find transition from uppercase run to lowercase and treat the uppercase run as a word
    // e.g., "GAIn" → first uppercase run is "GA", but "n" follows → split as "GA" + "in" → "Gain"
    // Simplest heuristic: if starts upper, find the first lowercase run and make it properly cased
    let first_lower_pos = name.char_indices().find(|(_, c)| c.is_lowercase()).map(|(i, _)| i);

    if let Some(_pos) = first_lower_pos {
        // Uppercase prefix up to pos: treat as acronym or single word
        // "GAIn" → upper_prefix = "GA", rest = "in"
        // We want "Gain" — take first char uppercase, lowercase the rest
        let first_char = &name[..1];
        let rest = &name[1..];
        return format!("{}{}", first_char, rest.to_lowercase());
    }

    // Fallback: capitalize first char only
    let mut chars = name.chars();
    let first = chars.next().unwrap().to_uppercase().to_string();
    first + chars.as_str()
}

// ── I/O declaration validation ─────────────────────────────────────────────────

/// Validate that the plugin has exactly one input and one output declaration.
///
/// Error codes:
///   E0301: zero input declarations
///   E0302: zero output declarations
///   E0303: more than one input declaration
///   E0304: more than one output declaration
fn validate_io_declarations(plugin: &PluginDecl, bag: &mut DiagnosticBag) {
    let inputs: Vec<&IoDecl> = plugin
        .body
        .iter()
        .filter_map(|item| match item {
            PluginBody::Io(io) if io.kind == IoKind::Input => Some(io),
            _ => None,
        })
        .collect();

    let outputs: Vec<&IoDecl> = plugin
        .body
        .iter()
        .filter_map(|item| match item {
            PluginBody::Io(io) if io.kind == IoKind::Output => Some(io),
            _ => None,
        })
        .collect();

    match inputs.len() {
        0 => {
            // Use the plugin span for missing-declaration errors (no node to point at)
            bag.error(
                "E0301",
                plugin.span.start,
                plugin.span.end,
                "Plugin is missing an 'input' declaration",
                "Add 'input stereo' to the plugin body",
                Phase::TypeChecker,
            );
        }
        1 => {} // exactly one — correct
        _ => {
            // Point at the second (duplicate) input declaration
            let duplicate = inputs[1];
            bag.error(
                "E0303",
                duplicate.span.start,
                duplicate.span.end,
                "Duplicate 'input' declaration — only one input is allowed",
                "Remove the duplicate — only one input declaration is allowed",
                Phase::TypeChecker,
            );
        }
    }

    match outputs.len() {
        0 => {
            bag.error(
                "E0302",
                plugin.span.start,
                plugin.span.end,
                "Plugin is missing an 'output' declaration",
                "Add 'output stereo' to the plugin body",
                Phase::TypeChecker,
            );
        }
        1 => {} // exactly one — correct
        _ => {
            let duplicate = outputs[1];
            bag.error(
                "E0304",
                duplicate.span.start,
                duplicate.span.end,
                "Duplicate 'output' declaration — only one output is allowed",
                "Remove the duplicate — only one output declaration is allowed",
                Phase::TypeChecker,
            );
        }
    }
}

// ── Param validation ──────────────────────────────────────────────────────────

/// Validate all parameter declarations in a params block.
///
/// Checks performed:
///   E0311: range_min >= range_max (empty/inverted range) — checked first so we can
///          skip E0310 for inverted ranges (default-out-of-range is a misleading error
///          when the range itself is malformed)
///   E0310: default value outside [range_min..range_max]
///   E0312: duplicate param name within the same params block
fn validate_param_decls(params: &[ParamDecl], bag: &mut DiagnosticBag) {
    let mut seen_names: Vec<(String, usize, usize)> = Vec::new(); // (name, span_start, span_end)

    for param in params {
        // E0311: inverted or empty range — check before E0310
        if param.range_min >= param.range_max {
            bag.error(
                "E0311",
                param.span.start,
                param.span.end,
                format!(
                    "Param '{}' has an empty or inverted range [{} .. {}] — range_min must be less than range_max",
                    param.name, param.range_min, param.range_max
                ),
                format!(
                    "Fix the range so that the minimum ({}) is less than the maximum ({})",
                    param.range_min, param.range_max
                ),
                Phase::TypeChecker,
            );
            // Still check for duplicates even on invalid params
        } else {
            // E0310: default value outside valid range
            if param.default < param.range_min || param.default > param.range_max {
                bag.error(
                    "E0310",
                    param.span.start,
                    param.span.end,
                    format!(
                        "Param '{}' default value {} is outside the declared range [{} .. {}]",
                        param.name, param.default, param.range_min, param.range_max
                    ),
                    format!(
                        "Set the default to a value between {} and {}, or adjust the range",
                        param.range_min, param.range_max
                    ),
                    Phase::TypeChecker,
                );
            }
        }

        // E0312: duplicate param name
        if let Some((_, prev_start, prev_end)) = seen_names.iter().find(|(n, _, _)| n == &param.name) {
            bag.error(
                "E0312",
                param.name_span.start,
                param.name_span.end,
                format!(
                    "Duplicate param name '{}' — each parameter must have a unique name",
                    param.name
                ),
                format!(
                    "The name '{}' was first declared at span {}..{} — rename one of them",
                    param.name, prev_start, prev_end
                ),
                Phase::TypeChecker,
            );
        } else {
            seen_names.push((param.name.clone(), param.name_span.start, param.name_span.end));
        }
    }
}

// ── Reserved keyword scan ──────────────────────────────────────────────────────

/// Scan the source token-by-token for reserved keywords and emit E04xx errors.
///
/// This runs BEFORE parsing so reserved keywords get specific "Phase X" errors
/// rather than falling through to generic E0100 parse errors.
///
/// The scan uses lex_vec() to get (Token, SimpleSpan) pairs without consuming
/// the input for the parser.
///
/// Phase 4 note: param/filter/delay/osc/env/route are now ACTIVE keywords (not reserved).
/// Only Token::Import remains reserved (E0406).
fn scan_reserved_keywords(src: &str, bag: &mut DiagnosticBag) {
    let tokens = lex_vec(src);

    for (token, span) in &tokens {
        if let Some((code, keyword, phase_hint)) = reserved_keyword_info(token) {
            bag.error(
                code,
                span.start,
                span.end,
                format!("'{keyword}' is not supported yet"),
                format!("'{keyword}' is recognized Sequins syntax but not supported until {phase_hint}"),
                Phase::TypeChecker,
            );
        }
    }
}

/// Returns (error_code, keyword_name, phase_hint) for reserved tokens, or None for normal tokens.
///
/// Phase 4: Token::Param, Token::Filter, Token::Delay, Token::Osc, Token::Env, Token::Route
/// are now ACTIVE Phase 4 keywords — they are NOT reserved and must not produce E04xx errors.
///
/// Only Token::Import remains reserved (E0406 — future use).
fn reserved_keyword_info(token: &Token) -> Option<(&'static str, &'static str, &'static str)> {
    match token {
        Token::Import => Some(("E0406", "import", "a future release")),
        _ => None,
    }
}
