// Sequins parser: converts a token stream into an AST.
//
// Uses chumsky 0.12 parser combinators with error recovery.
// Key design decisions:
//  - parse() returns (Option<Ast>, DiagnosticBag) — always returns all errors
//  - Error recovery: recover_with() inside plugin blocks; parser never panics
//  - Newlines are statement terminators — Token::Newline separates declarations
//  - AudioContext::Unknown on all produced nodes — type checker resolves in Plan 04
//  - Error codes E0100-E0299 (parser range per error scheme from Plan 01)
//
// Two-stage parse strategy:
//  1. parser_raw() builds a chumsky parser that returns raw span-based data,
//     without requiring access to `src` inside parser closures.
//  2. parse() calls parser_raw(), then extracts strings from `src` using spans.
//  This avoids the closure lifetime/capture issue of threading `src` into map_with.
//
// Test block syntax (Phase 3):
//  - `test Name { signal impulse|silence; assert ... }`
//  - Assertion keywords (signal_nonzero, no_denormals, output_matches_reference,
//    signal, assert, impulse, silence, tolerance) are SnakeIdent tokens at the
//    lexer level. The parser matches them by position/structure, then parse()
//    validates the string content via span lookups.
//  - Float literals ([1.0, 0.5] and tolerance 1e-6) use Token::Float or Token::Integer.
//
// Phase 4 DSP grammar:
//  - `params { param name: Unit = default [min..max] }`
//  - `process { input -> dsp_node -> ... -> output }`
//  - DSP nodes: gain(N), filter mode(args), delay(args), osc waveform(args), adsr(args)
//  - Chain expressions: nodes connected by `->` (Token::Arrow)
//  - Named args: `(key: value_chain, ...)` where value_chain is a simple value
//  - Let bindings: `let name = chain_expr`

use chumsky::error::RichPattern;
use chumsky::prelude::*;
use chumsky::input::ValueInput;

use sequins_diagnostics::{DiagnosticBag, Phase};
use sequins_lexer::Token;

use crate::ast::{
    Ast, AudioContext, ChainExpr, DspNode, FilterMode, IoDecl, IoKind, LetBinding,
    NoiseType, ParamDecl, ParamUnit, ParamsBlock, PluginBody, PluginDecl, ProcessBlock,
    ProcessStatement, SampleRateRef, TestAssertion, TestDecl, TestSignal, TopLevelItem,
    Waveform,
};

// Phase 8: feedback() and dc_blocker are parsed as first-class DSP nodes.
// Token::Feedback and Token::DcBlocker are new lexer tokens (not SnakeIdent).
// The parsers are inserted into the dsp_node choice() before param_ref.

// ── Raw intermediate types (span-only, no &str) ────────────────────────────────

/// Raw plugin body item — wraps PluginBody for items that don't need span resolution,
/// and raw span-based variants for items that need parse()-time string/number extraction.
enum RawPluginBody {
    /// Already-typed plugin body item (IoDecl, SampleRateRef — no src lookup needed)
    Typed(PluginBody),
    /// `latency: N` — value span needs parse()-time integer extraction (TOOL-07)
    Latency(SimpleSpan),
}

/// Raw plugin data before name string extraction.
struct RawPlugin {
    name_span: SimpleSpan,
    body: Vec<RawPluginBody>,
    span: SimpleSpan,
}

/// A float value from either Token::Float or Token::Integer, stored as a span.
/// The caller uses src[span] to parse the actual f32 value.
type FloatSpan = SimpleSpan;

/// Raw assertion variant — structural data only, strings resolved by parse().
///
/// Two structurally distinct assertion forms:
///   Bare   — `NAME (Eq NAME)?`  covers signal_nonzero [= false] and no_denormals
///   Output — `NAME LBracket FloatSpan* RBracket NAME FloatSpan`
///
/// `Bare` covers both signal_nonzero and no_denormals — the distinction is made
/// by parse() which checks the name span content against "signal_nonzero".
/// The `negated` field is only meaningful when name=="signal_nonzero".
///
/// The name span for each is used by parse() to verify the assertion name.
/// If the name span content is unrecognized, parse() emits E0100.
enum RawAssertion {
    /// signal_nonzero [= false] OR no_denormals — distinguished by name content
    Bare {
        name_span: SimpleSpan,
        /// Whether `= false` was present (only relevant for signal_nonzero)
        negated: bool,
        span: SimpleSpan,
    },
    /// output_matches_reference [...] tolerance N
    Output {
        name_span: SimpleSpan,
        ref_spans: Vec<FloatSpan>,
        tolerance_span: FloatSpan,
        span: SimpleSpan,
    },
}

/// Raw test data before string extraction.
struct RawTest {
    name_span: SimpleSpan,
    signal_span: SimpleSpan,       // "impulse" or "silence" span
    assertions: Vec<RawAssertion>,
    span: SimpleSpan,
}

// ── Phase 4 raw intermediate types ─────────────────────────────────────────────

/// Raw DSP node with span references instead of extracted strings.
///
/// All string content (filter mode names, waveform names, param names, etc.) is
/// stored as spans into `src`. parse() converts these to typed DspNode values.
#[derive(Clone)]
enum RawDspNode {
    /// `gain(float_span)` — literal gain value
    Gain { value_span: FloatSpan, span: SimpleSpan },
    /// `gain(name_span)` — parameter-driven gain (e.g. `gain(mix)`)
    GainParam { name_span: SimpleSpan, span: SimpleSpan },
    /// `filter mode_span(args)` — filter with mode keyword span
    FilterCall { mode_span: SimpleSpan, args: Vec<RawNamedArg>, span: SimpleSpan },
    /// `delay(args)`
    DelayCall { args: Vec<RawNamedArg>, span: SimpleSpan },
    /// `osc waveform_span(args)`
    OscCall { waveform_span: SimpleSpan, args: Vec<RawNamedArg>, span: SimpleSpan },
    /// `adsr(args)` or `env_follower(args)` / `allpass(args)` / `waveshaper(args)`
    /// fn_span disambiguates the function name in convert_raw_dsp_node.
    AdsrCall { fn_span: SimpleSpan, args: Vec<RawNamedArg>, span: SimpleSpan },
    /// `input` or `input.left` / `input.right`
    InputRef { channel_span: Option<SimpleSpan>, span: SimpleSpan },
    /// `output`
    OutputRef { span: SimpleSpan },
    /// A bare snake_case identifier in chain position — param reference
    ParamRef { name_span: SimpleSpan, span: SimpleSpan },
    /// A literal float/integer value
    LiteralFloat { value_span: FloatSpan, span: SimpleSpan },
    // ── Phase 7: Signal math function calls ─────────────────────────────────

    /// Generic `fn_name(ident, ident, ident)` — 3-arg positional call.
    /// Disambiguated by fn_name span content in convert_raw_dsp_node():
    ///   "mix" → MixCall { a, b, amount }
    FnCall3 {
        fn_span: SimpleSpan,
        a_span: SimpleSpan,
        b_span: SimpleSpan,
        c_span: SimpleSpan,
        span: SimpleSpan,
    },
    /// Generic `fn_name(ident, ident)` — 2-arg positional call.
    /// Disambiguated by fn_name span content in convert_raw_dsp_node():
    ///   "add"      → AddCall { a, b }
    ///   "multiply" → MultiplyCall { signal, modulator }
    FnCall2 {
        fn_span: SimpleSpan,
        a_span: SimpleSpan,
        b_span: SimpleSpan,
        span: SimpleSpan,
    },
    /// `split { let bindings... }` — syntactic sugar for let binding grouping.
    /// Desugars to let bindings in the enclosing process block.
    SplitBlock {
        bindings: Vec<RawLetBinding>,
        span: SimpleSpan,
    },
    /// `feedback(source_name)` — reads prev-cycle output of a named let binding.
    /// ROUTE-05: feedback routing with compiler-enforced 1-sample delay.
    FeedbackRef {
        source_span: SimpleSpan,
        span: SimpleSpan,
    },
    /// `dc_blocker` — standalone keyword in chain position; no parentheses.
    DcBlockerCall {
        span: SimpleSpan,
    },
    /// `lfo waveform(named_args)` — LFO with waveform and rate/depth params.
    /// Phase 9 (DSP-06). `lfo` is a SnakeIdent, not a keyword token.
    LfoCall {
        waveform_span: SimpleSpan,
        args: Vec<RawNamedArg>,
        span: SimpleSpan,
    },
    /// `noise white` or `noise pink` — noise generator source node.
    /// Phase 9 (DSP-11). Both "noise" and "white"/"pink" are SnakeIdent tokens.
    NoiseCall {
        noise_type_span: SimpleSpan,
        span: SimpleSpan,
    },
    /// `raw_dsp { ... }` — verbatim Rust code escape hatch (SAFE-01).
    /// code_span covers the content between the braces (exclusive of braces).
    /// span covers the entire raw_dsp block including "raw_dsp" keyword and braces.
    RawDspBlock {
        code_span: SimpleSpan,
        span: SimpleSpan,
    },
}

/// A named argument in a DSP call: `key: value`
#[derive(Clone)]
struct RawNamedArg {
    key_span: SimpleSpan,
    value: RawArgValue,
    #[allow(dead_code)] // span retained for future diagnostic use
    span: SimpleSpan,
}

/// Simplified arg value — only simple atoms in argument position.
/// Full chain expressions in args are not supported in Phase 4.
#[derive(Clone)]
enum RawArgValue {
    /// A bare identifier (param reference) in arg value position
    Ident(SimpleSpan),
    /// A numeric literal in arg value position
    Float(FloatSpan),
}

/// A raw chain expression: a sequence of RawDspNode connected by `->`.
#[derive(Clone)]
struct RawChainExpr {
    nodes: Vec<RawDspNode>,
    span: SimpleSpan,
}

/// A raw let binding.
#[derive(Clone)]
struct RawLetBinding {
    name_span: SimpleSpan,
    expr: RawChainExpr,
    span: SimpleSpan,
}

/// A raw process statement.
enum RawProcessStatement {
    Let(RawLetBinding),
    Chain(RawChainExpr),
}

/// A raw process block.
struct RawProcessBlock {
    statements: Vec<RawProcessStatement>,
    span: SimpleSpan,
}

/// A raw param declaration.
struct RawParamDecl {
    name_span: SimpleSpan,
    display_span: Option<SimpleSpan>,    // optional quoted string
    unit_span: Option<SimpleSpan>,       // optional unit ident (Hz, db, ms)
    default_span: FloatSpan,
    range_min_span: FloatSpan,
    range_max_span: FloatSpan,
    span: SimpleSpan,
}

/// A raw params block.
struct RawParamsBlock {
    params: Vec<RawParamDecl>,
    span: SimpleSpan,
}

/// Raw top-level item.
enum RawItem {
    Plugin(RawPlugin),
    Test(RawTest),
    Params(RawParamsBlock),
    Process(RawProcessBlock),
}

// ── Public entry point ─────────────────────────────────────────────────────────

/// Parse a token stream into an AST with error recovery.
///
/// Returns the AST (if the source was parseable despite errors) and all
/// diagnostics collected during parsing. Both are always returned — the
/// caller decides what to do with partial results.
pub fn parse<'src, I>(tokens: I, src: &'src str) -> (Option<Ast>, DiagnosticBag)
where
    I: ValueInput<'src, Token = Token, Span = SimpleSpan>,
{
    let mut bag = DiagnosticBag::new();

    let (output, errors) = parser_raw().parse(tokens).into_output_errors();

    convert_errors(errors, src, &mut bag);

    let ast = output.map(|raw_items| {
        let items = raw_items
            .into_iter()
            .map(|raw| match raw {
                RawItem::Plugin(p) => {
                    let name = src[p.name_span.start..p.name_span.end].to_string();
                    // Resolve RawPluginBody items to typed PluginBody values
                    let body: Vec<PluginBody> = p.body.into_iter().map(|raw| match raw {
                        RawPluginBody::Typed(pb) => pb,
                        RawPluginBody::Latency(value_span) => {
                            let val_str = &src[value_span.start..value_span.end];
                            let n = val_str.parse::<u32>().unwrap_or(0);
                            PluginBody::Latency(n)
                        }
                    }).collect();
                    TopLevelItem::Plugin(PluginDecl {
                        name,
                        name_span: p.name_span,
                        body,
                        span: p.span,
                        audio_context: AudioContext::Unknown,
                    })
                }
                RawItem::Test(t) => {
                    let name = src[t.name_span.start..t.name_span.end].to_string();

                    // Convert signal span → TestSignal
                    let signal_str = &src[t.signal_span.start..t.signal_span.end];
                    let signal = match signal_str {
                        "silence" => TestSignal::Silence,
                        // default to Impulse for anything else (including "impulse")
                        _ => TestSignal::Impulse,
                    };

                    // Convert raw assertions → typed TestAssertion
                    let assertions: Vec<TestAssertion> = t
                        .assertions
                        .into_iter()
                        .filter_map(|raw| convert_raw_assertion(raw, src, &mut bag))
                        .collect();

                    TopLevelItem::Test(TestDecl {
                        name,
                        name_span: t.name_span,
                        signal,
                        assertions,
                        span: t.span,
                    })
                }
                RawItem::Params(pb) => {
                    let params = pb.params
                        .into_iter()
                        .filter_map(|rp| convert_raw_param(rp, src, &mut bag))
                        .collect();
                    TopLevelItem::Params(ParamsBlock { params, span: pb.span })
                }
                RawItem::Process(rp) => {
                    // Process statements with SplitBlock desugaring.
                    // SplitBlock nodes in a chain are hoisted into the enclosing
                    // process block as individual LetBinding statements.
                    let statements = convert_raw_process_block(rp.statements, src);
                    TopLevelItem::Process(ProcessBlock { statements, span: rp.span })
                }
            })
            .collect();

        Ast { items }
    });

    (ast, bag)
}

// ── Conversion helpers (raw → typed) ──────────────────────────────────────────

/// Convert a RawParamDecl to a typed ParamDecl using src for string extraction.
fn convert_raw_param(raw: RawParamDecl, src: &str, _bag: &mut DiagnosticBag) -> Option<ParamDecl> {
    let name = src[raw.name_span.start..raw.name_span.end].to_string();

    let display_override = raw.display_span.map(|s| {
        // Strip surrounding quotes from the string literal
        let raw_str = &src[s.start..s.end];
        raw_str.trim_matches('"').to_string()
    });

    // Resolve unit from span: "Hz" → Hz, "db" → Db, "ms" → Ms, else Linear
    let unit = match raw.unit_span {
        Some(s) => {
            let unit_str = &src[s.start..s.end];
            match unit_str {
                "Hz" => ParamUnit::Hz,
                "db" => ParamUnit::Db,
                "ms" => ParamUnit::Ms,
                _ => ParamUnit::Linear,
            }
        }
        None => ParamUnit::Linear,
    };

    let default = parse_float_span(raw.default_span, src);
    let range_min = parse_float_span(raw.range_min_span, src);
    let range_max = parse_float_span(raw.range_max_span, src);

    Some(ParamDecl {
        name,
        name_span: raw.name_span,
        display_override,
        unit,
        default,
        range_min,
        range_max,
        span: raw.span,
    })
}

/// Parse a float value from a span in src (handles both Float and Integer tokens).
fn parse_float_span(span: SimpleSpan, src: &str) -> f32 {
    src[span.start..span.end].parse::<f32>().unwrap_or(0.0)
}

/// Convert a list of raw process statements, desugaring SplitBlock into let bindings.
///
/// SplitBlock nodes (`split { let dry = ...; let wet = ...; }`) are syntactic
/// sugar for let bindings. When encountered in a chain position, their bindings
/// are hoisted into the enclosing process block as individual Let statements.
///
/// This desugaring runs at the process block level (not inside the chain), because
/// SplitBlock hoist semantics requires emitting multiple ProcessStatement::Let items
/// from a single position in the statement list.
fn convert_raw_process_block(
    stmts: Vec<RawProcessStatement>,
    src: &str,
) -> Vec<ProcessStatement> {
    let mut result: Vec<ProcessStatement> = Vec::new();

    for stmt in stmts {
        match stmt {
            RawProcessStatement::Let(lb) => {
                result.push(convert_raw_process_statement(RawProcessStatement::Let(lb), src));
            }
            RawProcessStatement::Chain(chain) => {
                // Walk chain nodes looking for SplitBlock. Hoist its bindings as
                // individual Let statements, then emit the remaining chain nodes.
                let mut non_split_nodes: Vec<RawDspNode> = Vec::new();
                let chain_span = chain.span;

                for node in chain.nodes {
                    if let RawDspNode::SplitBlock { bindings, .. } = node {
                        // First, flush any preceding chain nodes as a Chain statement
                        if !non_split_nodes.is_empty() {
                            let nodes = std::mem::take(&mut non_split_nodes);
                            let typed_nodes = nodes.into_iter()
                                .map(|n| convert_raw_dsp_node(n, src))
                                .collect::<Vec<_>>();
                            result.push(ProcessStatement::Chain(ChainExpr {
                                nodes: typed_nodes,
                                span: chain_span,
                            }));
                        }

                        // Hoist each let binding from the split block
                        for lb in bindings {
                            let name = src[lb.name_span.start..lb.name_span.end].to_string();
                            let expr = convert_raw_chain(lb.expr, src);
                            result.push(ProcessStatement::Let(LetBinding {
                                name,
                                name_span: lb.name_span,
                                expr,
                                span: lb.span,
                            }));
                        }
                    } else {
                        non_split_nodes.push(node);
                    }
                }

                // Emit any remaining chain nodes after split blocks
                if !non_split_nodes.is_empty() {
                    let typed_nodes = non_split_nodes.into_iter()
                        .map(|n| convert_raw_dsp_node(n, src))
                        .collect::<Vec<_>>();
                    result.push(ProcessStatement::Chain(ChainExpr {
                        nodes: typed_nodes,
                        span: chain_span,
                    }));
                }
            }
        }
    }

    result
}

/// Convert a RawProcessStatement to a typed ProcessStatement.
fn convert_raw_process_statement(stmt: RawProcessStatement, src: &str) -> ProcessStatement {
    match stmt {
        RawProcessStatement::Let(lb) => {
            let name = src[lb.name_span.start..lb.name_span.end].to_string();
            let expr = convert_raw_chain(lb.expr, src);
            ProcessStatement::Let(LetBinding {
                name,
                name_span: lb.name_span,
                expr,
                span: lb.span,
            })
        }
        RawProcessStatement::Chain(chain) => {
            ProcessStatement::Chain(convert_raw_chain(chain, src))
        }
    }
}

/// Convert a RawChainExpr to a typed ChainExpr.
fn convert_raw_chain(raw: RawChainExpr, src: &str) -> ChainExpr {
    let nodes = raw.nodes.into_iter()
        .map(|n| convert_raw_dsp_node(n, src))
        .collect();
    ChainExpr { nodes, span: raw.span }
}

/// Convert a RawDspNode to a typed DspNode.
///
/// For Phase 7 FnCall2/FnCall3/SplitBlock variants, the function name span is
/// read from src to determine the specific call type. Unknown function names
/// fall back to ParamRef (the bare ident will be picked up by the chain context).
fn convert_raw_dsp_node(raw: RawDspNode, src: &str) -> DspNode {
    match raw {
        RawDspNode::Gain { value_span, span } => DspNode::Gain {
            value: parse_float_span(value_span, src),
            span,
        },
        RawDspNode::GainParam { name_span, span } => DspNode::GainParam {
            name: src[name_span.start..name_span.end].to_string(),
            span,
        },
        RawDspNode::FilterCall { mode_span, args, span } => {
            let mode_str = &src[mode_span.start..mode_span.end];
            let mode = match mode_str {
                "lp" => FilterMode::Lp,
                "hp" => FilterMode::Hp,
                "bp" => FilterMode::Bp,
                "notch" => FilterMode::Notch,
                _ => FilterMode::Lp, // default; type checker may warn
            };
            let typed_args = convert_named_args(args, src);
            DspNode::FilterCall { mode, args: typed_args, span }
        }
        RawDspNode::DelayCall { args, span } => {
            DspNode::DelayCall { args: convert_named_args(args, src), span }
        }
        RawDspNode::OscCall { waveform_span, args, span } => {
            let wf_str = &src[waveform_span.start..waveform_span.end];
            let waveform = match wf_str {
                "sine" => Waveform::Sine,
                "saw" => Waveform::Saw,
                "square" => Waveform::Square,
                "triangle" => Waveform::Triangle,
                _ => Waveform::Sine, // default
            };
            DspNode::OscCall { waveform, args: convert_named_args(args, src), span }
        }
        RawDspNode::AdsrCall { fn_span, args, span } => {
            let fn_name = &src[fn_span.start..fn_span.end];
            let typed_args = convert_named_args(args, src);
            match fn_name {
                "adsr" => DspNode::AdsrCall { args: typed_args, span },
                "env_follower" => DspNode::EnvFollowerCall { args: typed_args, span },
                "allpass" => DspNode::AllpassCall { args: typed_args, span },
                "waveshaper" => DspNode::WaveshaperCall { args: typed_args, span },
                // Unknown function with named args — treat as adsr for backward compat
                _ => DspNode::AdsrCall { args: typed_args, span },
            }
        }
        RawDspNode::InputRef { channel_span, span } => {
            let channel = channel_span.map(|s| src[s.start..s.end].to_string());
            DspNode::InputRef { channel, span }
        }
        RawDspNode::OutputRef { span } => DspNode::OutputRef { span },
        RawDspNode::ParamRef { name_span, span } => DspNode::ParamRef {
            name: src[name_span.start..name_span.end].to_string(),
            span,
        },
        RawDspNode::LiteralFloat { value_span, span } => DspNode::LiteralFloat {
            value: parse_float_span(value_span, src),
            span,
        },

        // ── Phase 7: Signal math calls ───────────────────────────────────────

        RawDspNode::FnCall3 { fn_span, a_span, b_span, c_span, span } => {
            let fn_name = &src[fn_span.start..fn_span.end];
            let a = src[a_span.start..a_span.end].to_string();
            let b = src[b_span.start..b_span.end].to_string();
            let c = src[c_span.start..c_span.end].to_string();
            match fn_name {
                "mix" => DspNode::MixCall { a, b, amount: c, span },
                // Unknown 3-arg function: fall back to ParamRef for the fn name
                // (unusual but won't panic — type checker can warn)
                _ => DspNode::ParamRef {
                    name: fn_name.to_string(),
                    span: fn_span,
                },
            }
        }

        RawDspNode::FnCall2 { fn_span, a_span, b_span, span } => {
            let fn_name = &src[fn_span.start..fn_span.end];
            let a = src[a_span.start..a_span.end].to_string();
            let b = src[b_span.start..b_span.end].to_string();
            match fn_name {
                "add" => DspNode::AddCall { a, b, span },
                "multiply" => DspNode::MultiplyCall { signal: a, modulator: b, span },
                // Unknown 2-arg function: fall back to ParamRef for the fn name
                _ => DspNode::ParamRef {
                    name: fn_name.to_string(),
                    span: fn_span,
                },
            }
        }

        RawDspNode::SplitBlock { bindings, span } => {
            // Convert raw let bindings to typed LetBinding values
            let typed_bindings = bindings.into_iter().map(|lb| {
                let name = src[lb.name_span.start..lb.name_span.end].to_string();
                let expr = convert_raw_chain(lb.expr, src);
                LetBinding {
                    name,
                    name_span: lb.name_span,
                    expr,
                    span: lb.span,
                }
            }).collect();
            DspNode::SplitBlock { bindings: typed_bindings, span }
        }

        // ── Phase 8: Feedback and DcBlocker ─────────────────────────────────

        RawDspNode::FeedbackRef { source_span, span } => DspNode::FeedbackRef {
            source: src[source_span.start..source_span.end].to_string(),
            span,
        },

        RawDspNode::DcBlockerCall { span } => DspNode::DcBlockerCall { span },

        // ── Phase 9: LFO ────────────────────────────────────────────────────

        RawDspNode::LfoCall { waveform_span, args, span } => {
            let wf_str = &src[waveform_span.start..waveform_span.end];
            let waveform = match wf_str {
                "sine" => Waveform::Sine,
                "saw" => Waveform::Saw,
                "square" => Waveform::Square,
                "triangle" => Waveform::Triangle,
                _ => Waveform::Sine, // default
            };
            DspNode::LfoCall { waveform, args: convert_named_args(args, src), span }
        }

        // ── Phase 9: Noise generator ────────────────────────────────────────

        RawDspNode::NoiseCall { noise_type_span, span } => {
            let nt_str = &src[noise_type_span.start..noise_type_span.end];
            let noise_type = match nt_str {
                "pink" => NoiseType::Pink,
                _ => NoiseType::White, // default to white
            };
            DspNode::NoiseCall { noise_type, span }
        }

        // ── Phase 9: raw_dsp escape hatch ───────────────────────────────────

        RawDspNode::RawDspBlock { code_span, span } => {
            let code = src[code_span.start..code_span.end].to_string();
            DspNode::RawDspBlock { code, span }
        }

    }
}

/// Convert named argument list from raw to typed.
/// Each arg value is a simple ChainExpr wrapping a single DspNode.
fn convert_named_args(args: Vec<RawNamedArg>, src: &str) -> Vec<(String, ChainExpr)> {
    args.into_iter().map(|arg| {
        let key = src[arg.key_span.start..arg.key_span.end].to_string();
        let node = match arg.value {
            RawArgValue::Ident(s) => DspNode::ParamRef {
                name: src[s.start..s.end].to_string(),
                span: s,
            },
            RawArgValue::Float(s) => DspNode::LiteralFloat {
                value: parse_float_span(s, src),
                span: s,
            },
        };
        let span = node_span(&node);
        let chain = ChainExpr { nodes: vec![node], span };
        (key, chain)
    }).collect()
}

/// Extract the span from a DspNode (for wrapping single nodes in ChainExpr).
fn node_span(node: &DspNode) -> SimpleSpan {
    match node {
        DspNode::Gain { span, .. }
        | DspNode::GainParam { span, .. }
        | DspNode::FilterCall { span, .. }
        | DspNode::DelayCall { span, .. }
        | DspNode::OscCall { span, .. }
        | DspNode::AdsrCall { span, .. }
        | DspNode::InputRef { span, .. }
        | DspNode::OutputRef { span }
        | DspNode::ParamRef { span, .. }
        | DspNode::LiteralFloat { span, .. }
        | DspNode::MixCall { span, .. }
        | DspNode::AddCall { span, .. }
        | DspNode::MultiplyCall { span, .. }
        | DspNode::SplitBlock { span, .. }
        | DspNode::FeedbackRef { span, .. }
        | DspNode::DcBlockerCall { span }
        | DspNode::LfoCall { span, .. }
        | DspNode::EnvFollowerCall { span, .. }
        | DspNode::AllpassCall { span, .. }
        | DspNode::WaveshaperCall { span, .. }
        | DspNode::NoiseCall { span, .. }
        | DspNode::RawDspBlock { span, .. } => *span,
    }
}

/// Convert a RawAssertion to a typed TestAssertion using src for string validation.
///
/// Returns None and emits a diagnostic if the assertion name is unrecognized.
fn convert_raw_assertion(
    raw: RawAssertion,
    src: &str,
    bag: &mut DiagnosticBag,
) -> Option<TestAssertion> {
    match raw {
        RawAssertion::Bare { name_span, negated, span } => {
            let name = &src[name_span.start..name_span.end];
            match name {
                "signal_nonzero" => Some(TestAssertion::SignalNonzero {
                    expected: !negated,
                    span,
                }),
                "no_denormals" => Some(TestAssertion::NoDenormals { span }),
                _ => {
                    bag.error(
                        "E0100",
                        name_span.start,
                        name_span.end,
                        format!("Unknown assertion '{name}'"),
                        "Supported assertions: signal_nonzero, no_denormals, output_matches_reference".to_string(),
                        Phase::Parser,
                    );
                    None
                }
            }
        }
        RawAssertion::Output { name_span, ref_spans, tolerance_span, span } => {
            let name = &src[name_span.start..name_span.end];
            if name != "output_matches_reference" {
                bag.error(
                    "E0100",
                    name_span.start,
                    name_span.end,
                    format!("Unknown assertion '{name}'"),
                    "Supported assertions: signal_nonzero, no_denormals, output_matches_reference".to_string(),
                    Phase::Parser,
                );
                return None;
            }

            // Parse reference floats from spans
            let reference: Vec<f32> = ref_spans
                .iter()
                .filter_map(|s| {
                    let val_str = &src[s.start..s.end];
                    val_str.parse::<f32>().ok()
                })
                .collect();

            // Parse tolerance from span
            let tol_str = &src[tolerance_span.start..tolerance_span.end];
            let tolerance = tol_str.parse::<f32>().unwrap_or(1e-6);

            Some(TestAssertion::OutputMatchesReference {
                reference,
                tolerance,
                span,
            })
        }
    }
}

// ── Error conversion ───────────────────────────────────────────────────────────

/// Convert chumsky Rich errors into Diagnostic structs in the bag.
///
/// Error codes:
///   E0100  Unexpected token / generic parser error
///   E0101  Missing plugin name (expected PascalCase ident)
///   E0102  Unclosed brace (expected '}')
fn convert_errors<'src>(
    errors: Vec<Rich<'src, Token, SimpleSpan>>,
    src: &'src str,
    bag: &mut DiagnosticBag,
) {
    for error in errors {
        let span = error.span();
        let span_start = span.start;
        let span_end = span.end;

        let found_desc = match error.found() {
            Some(tok) => format!("'{}'", token_display(tok)),
            None => "end of file".to_string(),
        };

        // Collect expected token descriptions by matching on RichPattern variants
        let expected: Vec<String> = error
            .expected()
            .filter_map(|pat| match pat {
                RichPattern::Token(maybe_ref) => Some(token_display(maybe_ref)),
                RichPattern::Label(label) => Some(label.to_string()),
                RichPattern::EndOfInput => Some("end of input".to_string()),
                _ => None,
            })
            .collect();

        let (code, message, hint) = if expected.iter().any(|e| e.contains("PascalCase") || e.contains("snake_case")) {
            (
                "E0101",
                format!("Expected a plugin name, found {found_desc}"),
                "Plugin declarations require a PascalCase name (e.g., 'plugin Gain {{ ... }}')".to_string(),
            )
        } else if expected.iter().any(|e| e.contains("'}'")) {
            let line = src[..span_start.min(src.len())].lines().count();
            (
                "E0102",
                format!("Expected '}}' to close plugin block, found {found_desc}"),
                format!("Add '}}' to close the plugin block (error near line {line})"),
            )
        } else if expected.is_empty() {
            (
                "E0100",
                format!("Unexpected {found_desc}"),
                "Remove or replace this token".to_string(),
            )
        } else {
            let exp_list = expected.join(", ");
            (
                "E0100",
                format!("Expected {exp_list}, found {found_desc}"),
                format!("Provide one of: {exp_list}"),
            )
        };

        bag.error(code, span_start, span_end, message, hint, Phase::Parser);
    }
}

/// Human-readable display name for a token (used in error messages).
fn token_display(tok: &Token) -> String {
    match tok {
        Token::Plugin => "'plugin'".to_string(),
        Token::Test => "'test'".to_string(),
        Token::Input => "'input'".to_string(),
        Token::Output => "'output'".to_string(),
        Token::Stereo => "'stereo'".to_string(),
        Token::SampleRate => "'sample_rate'".to_string(),
        // Phase 4 block keywords
        Token::Process => "'process'".to_string(),
        Token::Params => "'params'".to_string(),
        Token::Let => "'let'".to_string(),
        // Phase 4 active keywords (no longer reserved)
        Token::Param => "'param'".to_string(),
        Token::Filter => "'filter'".to_string(),
        Token::Delay => "'delay'".to_string(),
        Token::Osc => "'osc'".to_string(),
        Token::Env => "'env'".to_string(),
        // Phase 8 active keywords
        Token::Feedback => "'feedback'".to_string(),
        Token::DcBlocker => "'dc_blocker'".to_string(),
        // Phase 9 active keywords
        Token::Latency => "'latency'".to_string(),
        // Still reserved
        Token::Route => "'route' (reserved)".to_string(),
        Token::Import => "'import' (reserved)".to_string(),
        // Phase 4 operators and punctuation
        Token::Arrow => "'->'".to_string(),
        Token::DotDot => "'..'".to_string(),
        Token::Dot => "'.'".to_string(),
        Token::LParen => "'('".to_string(),
        Token::RParen => "')'".to_string(),
        // Existing delimiters
        Token::LBrace => "'{'".to_string(),
        Token::RBrace => "'}'".to_string(),
        Token::LBracket => "'['".to_string(),
        Token::RBracket => "']'".to_string(),
        Token::Comma => "','".to_string(),
        Token::Eq => "'='".to_string(),
        Token::Colon => "':'".to_string(),
        Token::Newline => "newline".to_string(),
        Token::PascalIdent => "PascalCase name".to_string(),
        Token::SnakeIdent => "snake_case identifier".to_string(),
        Token::Integer => "integer literal".to_string(),
        Token::Float => "float literal".to_string(),
        Token::StringLit => "string literal".to_string(),
        Token::Error => "unrecognized character".to_string(),
    }
}

// ── Main grammar builder ───────────────────────────────────────────────────────

/// Build the chumsky parser for the Sequins grammar.
///
/// Returns Vec<RawItem> — name strings and float values extracted by parse()
/// from src using the spans stored in RawItem variants.
///
/// Grammar (Phase 4 additions):
///   file              := newlines? top_level_item+ newlines?
///   top_level_item    := plugin_decl | test_decl | params_block | process_block
///   plugin_decl       := 'plugin' NAME '{' body_items '}'
///   test_decl         := 'test' SNAKE NAME '{' test_body '}'
///   params_block      := 'params' '{' (param_decl newline)+ '}'
///   process_block     := 'process' '{' process_stmt+ '}'
///   param_decl        := 'param' SNAKE STRINGLIT? ':' IDENT? '=' float '[' float '..' float ']'
///   process_stmt      := (let_binding | chain_expr) newline
///   let_binding       := 'let' SNAKE '=' chain_expr
///   chain_expr        := dsp_node ('->' dsp_node)*
///   dsp_node          := gain_call | filter_call | delay_call | osc_call | adsr_call
///                      | input_ref | output_ref | param_ref | literal_float
///   gain_call         := 'gain' '(' float ')'
///   filter_call       := 'filter' SNAKE '(' named_args ')'
///   delay_call        := 'delay' '(' named_args ')'
///   osc_call          := 'osc' SNAKE '(' named_args ')'
///   adsr_call         := 'adsr' '(' named_args ')'
///   input_ref         := 'input' ('.' SNAKE)?
///   output_ref        := 'output'
///   param_ref         := SNAKE  (any snake_case ident in chain position)
///   named_args        := '(' (SNAKE ':' arg_value (',' SNAKE ':' arg_value)*)? ')'
///   arg_value         := SNAKE | float
///
/// SNAKE = Token::SnakeIdent. String content validated by parse() via spans.
fn parser_raw<'src, I>() -> impl Parser<'src, I, Vec<RawItem>, extra::Err<Rich<'src, Token, SimpleSpan>>>
where
    I: ValueInput<'src, Token = Token, Span = SimpleSpan>,
{
    // ── Shared helpers ─────────────────────────────────────────────────────────
    let newlines = just(Token::Newline).repeated().at_least(1).ignored();
    let optional_newlines = just(Token::Newline).repeated().ignored();

    // ── Float value: Float or Integer token ────────────────────────────────────
    let float_val = choice((
        just(Token::Float).map_with(|_, e| e.span()),
        just(Token::Integer).map_with(|_, e| e.span()),
    ));

    // ── Float list: [ float (, float)* ] ──────────────────────────────────────
    let float_list = float_val.clone()
        .separated_by(just(Token::Comma))
        .allow_trailing()
        .collect::<Vec<SimpleSpan>>()
        .delimited_by(just(Token::LBracket), just(Token::RBracket));

    // ── Plugin body items ──────────────────────────────────────────────────────
    let io_decl = choice((
        just(Token::Input).map(|_| IoKind::Input),
        just(Token::Output).map(|_| IoKind::Output),
    ))
    .then(just(Token::Stereo))
    .map_with(|(kind, _), e| {
        PluginBody::Io(IoDecl {
            kind,
            span: e.span(),
            audio_context: AudioContext::Unknown,
        })
    });

    let sample_rate_ref = just(Token::SampleRate).map_with(|_, e| {
        PluginBody::SampleRate(SampleRateRef {
            span: e.span(),
            audio_context: AudioContext::Unknown,
        })
    });

    // `latency: 512` — static latency declaration for DAW delay compensation (TOOL-07).
    // Token::Latency is a dedicated keyword token. Parse Latency + Colon + Integer,
    // then resolve the integer value via span lookup in parse().
    let latency_decl = just(Token::Latency)
        .ignore_then(just(Token::Colon))
        .ignore_then(just(Token::Integer).map_with(|_, e| e.span()))
        .map(RawPluginBody::Latency);

    let body_item = choice((
        io_decl.map(RawPluginBody::Typed),
        sample_rate_ref.map(RawPluginBody::Typed),
        latency_decl,
    ));

    let body_items = optional_newlines.clone()
        .ignore_then(
            body_item
                .recover_with(skip_then_retry_until(
                    any().ignored(),
                    choice((
                        just(Token::Input).ignored(),
                        just(Token::Output).ignored(),
                        just(Token::SampleRate).ignored(),
                        just(Token::Latency).ignored(),
                        just(Token::RBrace).ignored(),
                    )),
                ))
                .then_ignore(newlines.clone())
                .repeated()
                .collect::<Vec<_>>()
        )
        .then_ignore(optional_newlines.clone());

    // ── Plugin declaration ─────────────────────────────────────────────────────
    let plugin_name = choice((
        just(Token::PascalIdent).map_with(|_, e| e.span()),
        just(Token::SnakeIdent).map_with(|_, e| e.span()),
    ));

    let plugin_decl = just(Token::Plugin)
        .ignore_then(plugin_name)
        .then(
            body_items.delimited_by(just(Token::LBrace), just(Token::RBrace))
        )
        .map_with(|(name_span, body), e| {
            RawItem::Plugin(RawPlugin {
                name_span,
                body,
                span: e.span(),
            })
        });

    // ── Test block: assertion parsers ──────────────────────────────────────────
    //
    // All three assertion kinds start with SnakeIdent (the assertion name).
    // They are structurally distinguished by what follows:
    //   output_matches_reference — followed by '[' (LBracket)
    //   signal_nonzero           — followed by '=' or newline
    //   no_denormals             — followed by newline only
    //
    // Chumsky's choice() tries in order with backtracking, so:
    //   1. Try OutputRef first (has '[' after name) — fails if no '[' follows
    //   2. Try SignalNonzero (has optional '= false') — succeeds for both
    //      "signal_nonzero" and "signal_nonzero = false"
    //   3. NoDenormals — bare SnakeIdent, matches anything remaining

    // output_matches_reference [...] tolerance N
    // Structurally distinct: has LBracket after the name.
    // Try this FIRST in choice() so chumsky backtracks if no '[' follows.
    let assert_output = just(Token::SnakeIdent)
        .map_with(|_, e| e.span()) // name_span
        .then(float_list.clone())   // ref array
        .then(just(Token::SnakeIdent).map_with(|_, e| e.span())) // "tolerance" keyword
        .then(float_val.clone())    // tolerance value
        .map_with(|(((name_span, ref_spans), _tol_kw), tolerance_span), e| {
            RawAssertion::Output {
                name_span,
                ref_spans,
                tolerance_span,
                span: e.span(),
            }
        });

    // signal_nonzero [= false] OR no_denormals — both are bare SnakeIdent assertions.
    // The `= false` suffix is optional (present only for signal_nonzero negation).
    // convert_raw_assertion() distinguishes signal_nonzero vs no_denormals by string content.
    let assert_bare = just(Token::SnakeIdent)
        .map_with(|_, e| e.span()) // name_span
        .then(
            // Optional `= false` — Eq followed by SnakeIdent ("false")
            just(Token::Eq)
                .then(just(Token::SnakeIdent))
                .or_not()
        )
        .map_with(|(name_span, eq_opt), e| {
            RawAssertion::Bare {
                name_span,
                negated: eq_opt.is_some(),
                span: e.span(),
            }
        });

    // Assertion parser: try output_matches_reference first (has '[' after name),
    // then bare form (signal_nonzero / no_denormals).
    let raw_assertion = choice((
        assert_output,
        assert_bare,
    ));

    // ── Test block body ────────────────────────────────────────────────────────

    // `signal impulse` or `signal silence`
    // The first SnakeIdent is "signal" (discarded), the second is "impulse"/"silence" (kept as span).
    let signal_decl = just(Token::SnakeIdent) // "signal" keyword
        .ignore_then(just(Token::SnakeIdent).map_with(|_, e| e.span())); // "impulse" or "silence"

    // `assert assertion_kind ...`
    // The first SnakeIdent is "assert" (discarded), then the assertion kind follows.
    let assert_line = just(Token::SnakeIdent) // "assert" keyword
        .ignore_then(raw_assertion.clone());

    // Test body: required signal line, then zero or more assert lines.
    // signal_decl returns the signal kind span.
    let test_body = optional_newlines.clone()
        .ignore_then(
            signal_decl.then_ignore(newlines.clone())
        )
        .then(
            assert_line
                .then_ignore(newlines.clone())
                .repeated()
                .collect::<Vec<_>>()
        )
        .then_ignore(optional_newlines.clone());

    // ── Test declaration ────────────────────────────────────────────────────────
    let test_name = just(Token::SnakeIdent).map_with(|_, e| e.span());

    let test_decl = just(Token::Test)
        .ignore_then(test_name)
        .then(
            test_body.delimited_by(just(Token::LBrace), just(Token::RBrace))
        )
        .map_with(|(name_span, (signal_span, assertions)), e| {
            RawItem::Test(RawTest {
                name_span,
                signal_span,
                assertions,
                span: e.span(),
            })
        });

    // ── Phase 4: Named argument value ──────────────────────────────────────────
    // arg value in DSP call: either a snake_case ident (param ref) or a float literal.
    let arg_value = choice((
        just(Token::SnakeIdent).map_with(|_, e| RawArgValue::Ident(e.span())),
        just(Token::Float).map_with(|_, e| RawArgValue::Float(e.span())),
        just(Token::Integer).map_with(|_, e| RawArgValue::Float(e.span())),
    ));

    // Named argument: `key: value`
    //
    // The key is typically a SnakeIdent, but in Phase 8, `delay(feedback: param)` uses
    // `feedback` as a named arg key. Since `feedback` is now Token::Feedback (a keyword),
    // we must also accept it in the key position. Similarly for any other active keywords
    // that happen to be used as named arg keys in existing DSL grammar.
    //
    // We use choice() to try SnakeIdent first (most common), then fall back to keyword tokens
    // that are valid arg key names.
    let named_arg_key = choice((
        just(Token::SnakeIdent).map_with(|_, e| e.span()),
        // Phase 8: "feedback" is used as a named arg key in delay(feedback: param_name)
        just(Token::Feedback).map_with(|_, e| e.span()),
    ));

    let named_arg = named_arg_key
        .then_ignore(just(Token::Colon))
        .then(arg_value)
        .map_with(|(key_span, value), e| RawNamedArg {
            key_span,
            value,
            span: e.span(),
        });

    // Named argument list: `( named_arg (, named_arg)* )?`
    let named_args = named_arg
        .separated_by(just(Token::Comma))
        .allow_trailing()
        .collect::<Vec<RawNamedArg>>()
        .delimited_by(just(Token::LParen), just(Token::RParen));

    // ── Phase 4: DSP node parsers ──────────────────────────────────────────────

    // `gain(float)` — literal gain multiplier
    // `gain(param)` — parameter-driven gain (e.g. `gain(mix)`)
    //
    // Two separate parsers: gain_call_literal tries float first (gain(0.5)),
    // gain_call_param handles SnakeIdent (gain(mix)). Both start with "gain" SnakeIdent.
    // gain_call_literal is tried first in choice() to avoid ambiguity.
    let gain_call_literal = just(Token::SnakeIdent) // "gain"
        .ignore_then(
            just(Token::Float).map_with(|_, e| e.span())
                .or(just(Token::Integer).map_with(|_, e| e.span()))
                .delimited_by(just(Token::LParen), just(Token::RParen))
        )
        .map_with(|value_span, e| RawDspNode::Gain { value_span, span: e.span() });

    // `gain(param_name)` — parameter-driven gain: SnakeIdent in parens
    let gain_call_param = just(Token::SnakeIdent) // "gain"
        .ignore_then(
            just(Token::SnakeIdent)
                .map_with(|_, e| e.span())
                .delimited_by(just(Token::LParen), just(Token::RParen))
        )
        .map_with(|name_span, e| RawDspNode::GainParam { name_span, span: e.span() });

    // Combined gain_call: try literal first, then param ref
    let gain_call = choice((gain_call_literal, gain_call_param));

    // `filter mode(named_args)` — filter node with mode keyword
    let filter_call = just(Token::Filter)
        .ignore_then(just(Token::SnakeIdent).map_with(|_, e| e.span())) // mode: lp/hp/bp/notch
        .then(named_args.clone())
        .map_with(|(mode_span, args), e| RawDspNode::FilterCall {
            mode_span,
            args,
            span: e.span(),
        });

    // `delay(named_args)` — delay node
    let delay_call = just(Token::Delay)
        .ignore_then(named_args.clone())
        .map_with(|args, e| RawDspNode::DelayCall { args, span: e.span() });

    // `osc waveform(named_args)` — oscillator node
    let osc_call = just(Token::Osc)
        .ignore_then(just(Token::SnakeIdent).map_with(|_, e| e.span())) // waveform: sine/saw/square/triangle
        .then(named_args.clone())
        .map_with(|(waveform_span, args), e| RawDspNode::OscCall {
            waveform_span,
            args,
            span: e.span(),
        });

    // `adsr(named_args)` / `env_follower(named_args)` / `allpass(named_args)` / `waveshaper(named_args)`
    // All are SnakeIdent at the lexer level (not keyword tokens).
    // fn_span captured for disambiguation in convert_raw_dsp_node.
    let adsr_call = just(Token::SnakeIdent).map_with(|_, e| e.span()) // fn name
        .then(named_args.clone())
        .map_with(|(fn_span, args), e| RawDspNode::AdsrCall { fn_span, args, span: e.span() });

    // `lfo waveform(named_args)` — LFO node (Phase 9 DSP-06)
    // "lfo" is a SnakeIdent at the lexer level (not a keyword).
    // Structurally: SnakeIdent + SnakeIdent + '(' named_args ')' — unique among all parsers.
    // Must be tried before adsr_call/gain_call (which match SnakeIdent + '(' ...).
    let lfo_call = just(Token::SnakeIdent) // "lfo"
        .ignore_then(just(Token::SnakeIdent).map_with(|_, e| e.span())) // waveform: sine/saw/square/triangle
        .then(named_args.clone())
        .map_with(|(waveform_span, args), e| RawDspNode::LfoCall {
            waveform_span,
            args,
            span: e.span(),
        });

    // `noise white` or `noise pink` — noise generator (Phase 9 DSP-11)
    // "noise" and "white"/"pink" are both SnakeIdent tokens.
    // Structurally: SnakeIdent + SnakeIdent (NO parens) — unique because lfo_call
    // requires parens after the second SnakeIdent. Must be tried AFTER lfo_call
    // (which has higher specificity: SnakeIdent + SnakeIdent + '(' ... ) but BEFORE
    // gain_call/adsr_call (which start with SnakeIdent + '(' ...).
    let noise_call = just(Token::SnakeIdent) // "noise"
        .ignore_then(just(Token::SnakeIdent).map_with(|_, e| e.span())) // "white" or "pink"
        .map_with(|noise_type_span, e| RawDspNode::NoiseCall {
            noise_type_span,
            span: e.span(),
        });

    // `raw_dsp { ... }` — verbatim Rust code escape hatch (SAFE-01)
    // "raw_dsp" is a SnakeIdent, followed by a brace-balanced block.
    // Structurally: SnakeIdent + LBrace + ... + RBrace.
    //
    // Simplified approach: consumes all non-brace tokens between { and }.
    // Nested braces in raw_dsp code are not supported in this parser phase —
    // only flat Rust statements without nested {} are allowed.
    //
    // Note: placed AFTER split_block in choice() order. split_block has stricter
    // inner syntax (requires `let` bindings), so it's tried first. When split
    // fails (inner content isn't `let` bindings), chumsky backtracks and tries
    // raw_dsp_call which accepts any brace content.
    //
    // Span strategy: capture the opening brace span and closing brace span separately,
    // then derive code_span as (open.end .. close.start). This gives exact byte offsets
    // for the raw code content between the braces.
    // Token filter: match any token except LBrace and RBrace.
    // Used to consume the flat content inside raw_dsp { ... } blocks.
    let not_brace = any().filter(|tok: &Token| !matches!(tok, Token::LBrace | Token::RBrace));

    let raw_dsp_call = just(Token::SnakeIdent) // "raw_dsp"
        .ignore_then(just(Token::LBrace).map_with(|_, e| e.span()))
        .then_ignore(not_brace.repeated())
        .then(just(Token::RBrace).map_with(|_, e| e.span()))
        .map_with(|(open_span, close_span): (SimpleSpan, SimpleSpan), e| RawDspNode::RawDspBlock {
            code_span: SimpleSpan::from(open_span.end..close_span.start),
            span: e.span(),
        });

    // `input` or `input.left` / `input.right`
    let input_ref = just(Token::Input)
        .ignore_then(
            just(Token::Dot)
                .ignore_then(just(Token::SnakeIdent).map_with(|_, e| e.span()))
                .or_not()
        )
        .map_with(|channel_span, e| RawDspNode::InputRef { channel_span, span: e.span() });

    // `output`
    let output_ref = just(Token::Output)
        .map_with(|_, e| RawDspNode::OutputRef { span: e.span() });

    // A bare snake_case ident in chain position is a param reference.
    // Note: must come AFTER specific keyword parsers in the choice() order.
    let param_ref = just(Token::SnakeIdent)
        .map_with(|_, e| {
            let span = e.span();
            RawDspNode::ParamRef { name_span: span, span }
        });

    // A literal float/integer in chain position
    let literal_float = choice((
        just(Token::Float).map_with(|_, e| {
            let span = e.span();
            RawDspNode::LiteralFloat { value_span: span, span }
        }),
        just(Token::Integer).map_with(|_, e| {
            let span = e.span();
            RawDspNode::LiteralFloat { value_span: span, span }
        }),
    ));

    // ── Phase 8: feedback(source_name) — read prev-cycle value of a named binding ──
    //
    // Syntax: `feedback(binding_name)` where binding_name is a snake_case identifier.
    // Token::Feedback is a dedicated keyword token (not SnakeIdent) so this parser
    // starts with just(Token::Feedback) — no ambiguity with adsr/gain.
    let feedback_call = just(Token::Feedback)
        .ignore_then(
            just(Token::SnakeIdent)
                .map_with(|_, e| e.span())
                .delimited_by(just(Token::LParen), just(Token::RParen))
        )
        .map_with(|source_span, e| RawDspNode::FeedbackRef { source_span, span: e.span() });

    // ── Phase 8: dc_blocker — standalone DC removal filter in chain position ──
    //
    // Syntax: `signal -> dc_blocker -> output` (no parentheses).
    // Token::DcBlocker is a dedicated keyword token for the dc_blocker identifier.
    let dc_blocker_call = just(Token::DcBlocker)
        .map_with(|_, e| RawDspNode::DcBlockerCall { span: e.span() });

    // ── Phase 7: Signal math function calls ────────────────────────────────────
    //
    // mix(a, b, amount), add(a, b), multiply(a, b) — all use positional ident args.
    // Structural disambiguation:
    //   - 3 SnakeIdents separated by commas → FnCall3 (only mix uses this)
    //   - 2 SnakeIdents separated by a comma → FnCall2 (add or multiply)
    //
    // Ordered: FnCall3 tried before FnCall2 (3-arg is more specific).
    // Both tried BEFORE gain_call / adsr_call (which also start with SnakeIdent).
    //
    // Disambiguation from gain_call:
    //   gain_call expects float or single SnakeIdent (no comma) in parens.
    //   fn_call_2_args requires a COMMA between the two idents — no overlap.
    //
    // Disambiguation from adsr_call:
    //   adsr_call expects `key: value` format in parens (Colon after first ident).
    //   fn_call parsers expect comma-separated bare idents — no overlap.

    // `fn_name(ident, ident, ident)` — 3-arg positional call (mix)
    let fn_call_3_args = just(Token::SnakeIdent).map_with(|_, e| e.span()) // fn name
        .then(
            just(Token::SnakeIdent).map_with(|_, e| e.span())          // a
                .then_ignore(just(Token::Comma))
                .then(just(Token::SnakeIdent).map_with(|_, e| e.span())) // b
                .then_ignore(just(Token::Comma))
                .then(just(Token::SnakeIdent).map_with(|_, e| e.span())) // c (amount)
                .delimited_by(just(Token::LParen), just(Token::RParen))
        )
        .map_with(|(fn_span, ((a_span, b_span), c_span)), e| RawDspNode::FnCall3 {
            fn_span,
            a_span,
            b_span,
            c_span,
            span: e.span(),
        });

    // `fn_name(ident, ident)` — 2-arg positional call (add, multiply)
    let fn_call_2_args = just(Token::SnakeIdent).map_with(|_, e| e.span()) // fn name
        .then(
            just(Token::SnakeIdent).map_with(|_, e| e.span())          // a
                .then_ignore(just(Token::Comma))
                .then(just(Token::SnakeIdent).map_with(|_, e| e.span())) // b
                .delimited_by(just(Token::LParen), just(Token::RParen))
        )
        .map_with(|(fn_span, (a_span, b_span)), e| RawDspNode::FnCall2 {
            fn_span,
            a_span,
            b_span,
            span: e.span(),
        });

    // `split { let bindings... }` — syntactic sugar for grouped let bindings.
    // "split" is a SnakeIdent at lexer level — parsed structurally (not as a keyword).
    // The split block contains one or more `let name = chain_expr` bindings.
    //
    // This must be tried BEFORE fn_call parsers in the choice() since "split" is also
    // a SnakeIdent. Placement after filter/delay/osc (keyword tokens) avoids conflicts.
    //
    // The let_binding_inner parser mirrors the process block's let_binding but is
    // defined inline here to avoid forward-reference complexity.
    let split_block = just(Token::SnakeIdent) // "split"
        .ignore_then({
            // Inner: zero or more `let name = chain_expr` separated by newlines
            // We need a forward reference for chain_expr here — use recursive() or
            // re-define the let binding inline with the same chain_expr structure.
            // Since chain_expr is not yet defined here, we define a simplified version
            // of the inner let binding parser using a partial chain expression.
            //
            // Note: chain_expr is defined AFTER dsp_node which is defined AFTER split_block.
            // To break the circular dependency, we use chumsky's recursive() combinator.
            //
            // Actually: the split_block appears INSIDE the dsp_node choice, and dsp_node
            // is used inside chain_expr. This creates a recursive dependency.
            // Use recursive() to define chain_expr forward-referentially.
            //
            // IMPLEMENTATION: We define a forward-reference chain_expr here using
            // recursive() and use it for the split block's inner let bindings.
            // The outer chain_expr is defined identically after.

            let inner_chain_expr = recursive::<_, RawChainExpr, _, _, _>(|_inner_chain| {
                // We need all DSP node parsers inside the recursive chain.
                // To avoid duplicating all parsers, we define a simplified inner parser
                // that handles the common cases expected inside split blocks:
                //   - input, filter lp(...), output, param_ref, gain_call
                //
                // The inner chain is: one or more DSP nodes connected by `->`.
                // We reuse the existing parsers by cloning them.

                // Inner gain parsers
                let inner_gain_literal = just(Token::SnakeIdent)
                    .ignore_then(
                        just(Token::Float).map_with(|_, e| e.span())
                            .or(just(Token::Integer).map_with(|_, e| e.span()))
                            .delimited_by(just(Token::LParen), just(Token::RParen))
                    )
                    .map_with(|value_span, e| RawDspNode::Gain { value_span, span: e.span() });

                let inner_gain_param = just(Token::SnakeIdent)
                    .ignore_then(
                        just(Token::SnakeIdent).map_with(|_, e| e.span())
                            .delimited_by(just(Token::LParen), just(Token::RParen))
                    )
                    .map_with(|name_span, e| RawDspNode::GainParam { name_span, span: e.span() });

                let inner_gain = choice((inner_gain_literal, inner_gain_param));

                let inner_filter = just(Token::Filter)
                    .ignore_then(just(Token::SnakeIdent).map_with(|_, e| e.span()))
                    .then(named_args.clone())
                    .map_with(|(mode_span, args), e| RawDspNode::FilterCall {
                        mode_span, args, span: e.span(),
                    });

                let inner_delay = just(Token::Delay)
                    .ignore_then(named_args.clone())
                    .map_with(|args, e| RawDspNode::DelayCall { args, span: e.span() });

                let inner_osc = just(Token::Osc)
                    .ignore_then(just(Token::SnakeIdent).map_with(|_, e| e.span()))
                    .then(named_args.clone())
                    .map_with(|(waveform_span, args), e| RawDspNode::OscCall {
                        waveform_span, args, span: e.span(),
                    });

                let inner_adsr = just(Token::SnakeIdent).map_with(|_, e| e.span())
                    .then(named_args.clone())
                    .map_with(|(fn_span, args), e| RawDspNode::AdsrCall { fn_span, args, span: e.span() });

                let inner_lfo = just(Token::SnakeIdent) // "lfo"
                    .ignore_then(just(Token::SnakeIdent).map_with(|_, e| e.span()))
                    .then(named_args.clone())
                    .map_with(|(waveform_span, args), e| RawDspNode::LfoCall {
                        waveform_span, args, span: e.span(),
                    });

                let inner_input = just(Token::Input)
                    .ignore_then(
                        just(Token::Dot)
                            .ignore_then(just(Token::SnakeIdent).map_with(|_, e| e.span()))
                            .or_not()
                    )
                    .map_with(|channel_span, e| RawDspNode::InputRef { channel_span, span: e.span() });

                let inner_output = just(Token::Output)
                    .map_with(|_, e| RawDspNode::OutputRef { span: e.span() });

                let inner_literal = choice((
                    just(Token::Float).map_with(|_, e| {
                        let span = e.span();
                        RawDspNode::LiteralFloat { value_span: span, span }
                    }),
                    just(Token::Integer).map_with(|_, e| {
                        let span = e.span();
                        RawDspNode::LiteralFloat { value_span: span, span }
                    }),
                ));

                let inner_param_ref = just(Token::SnakeIdent)
                    .map_with(|_, e| {
                        let span = e.span();
                        RawDspNode::ParamRef { name_span: span, span }
                    });

                // `noise white` or `noise pink` inside split block
                let inner_noise = just(Token::SnakeIdent) // "noise"
                    .ignore_then(just(Token::SnakeIdent).map_with(|_, e| e.span()))
                    .map_with(|noise_type_span, e| RawDspNode::NoiseCall {
                        noise_type_span,
                        span: e.span(),
                    });

                let inner_dsp_node = choice((
                    inner_filter,
                    inner_delay,
                    inner_osc,
                    inner_lfo,        // lfo sine(...) — Phase 9, before noise/gain/adsr
                    inner_noise,      // noise white/pink — Phase 9, after lfo (which has parens)
                    inner_gain,
                    inner_adsr,
                    inner_input,
                    inner_output,
                    inner_literal,
                    inner_param_ref,
                ));

                inner_dsp_node.clone()
                    .then(
                        just(Token::Arrow)
                            .ignore_then(inner_dsp_node)
                            .repeated()
                            .collect::<Vec<_>>()
                    )
                    .map_with(|(first, rest), e| {
                        let mut nodes = vec![first];
                        nodes.extend(rest);
                        RawChainExpr { nodes, span: e.span() }
                    })
            });

            let inner_let_binding = just(Token::Let)
                .ignore_then(just(Token::SnakeIdent).map_with(|_, e| e.span()))
                .then_ignore(just(Token::Eq))
                .then(inner_chain_expr)
                .map_with(|(name_span, expr), e| RawLetBinding {
                    name_span,
                    expr,
                    span: e.span(),
                });

            let split_body = optional_newlines.clone()
                .ignore_then(
                    inner_let_binding
                        .then_ignore(newlines.clone())
                        .repeated()
                        .collect::<Vec<_>>()
                )
                .then_ignore(optional_newlines.clone());

            split_body.delimited_by(just(Token::LBrace), just(Token::RBrace))
        })
        .map_with(|bindings, e| RawDspNode::SplitBlock {
            bindings,
            span: e.span(),
        });

    // DSP node: try specific nodes first, then fall through to generic param_ref.
    // Order matters: gain_call and adsr_call both start with SnakeIdent, so gain_call
    // must be tried before param_ref. adsr_call is tried before param_ref too.
    // filter_call, delay_call, osc_call start with reserved keyword tokens so they
    // won't conflict with param_ref.
    //
    // gain_call vs adsr_call disambiguation: gain uses a plain float in parens,
    // adsr uses named_args (key: value format). The parsers are structurally distinct.
    // gain_call is tried first; if parens contain `key:` it fails and adsr_call succeeds.
    //
    // Phase 7 ordering:
    //   split_block must be tried before fn_call parsers (both start with SnakeIdent).
    //   fn_call_3_args must be tried before fn_call_2_args (3 args is more specific).
    //   fn_call parsers must be tried before gain_call/adsr_call (all start with SnakeIdent)
    //   but fn_call parsers require a COMMA inside parens, so they won't match gain(0.5)
    //   or adsr(key: value). The ordering still matters for clarity and efficiency.
    //
    // Phase 8: feedback_call and dc_blocker_call use dedicated Token variants, so they
    // have no ambiguity with SnakeIdent-based parsers. They can be placed anywhere before
    // param_ref, but we put them early for clarity.
    //
    // param_ref catches any remaining SnakeIdent (non-keyword identifier).
    let dsp_node = choice((
        filter_call,
        delay_call,
        osc_call,
        feedback_call,    // feedback(binding) — Phase 8, uses Token::Feedback
        dc_blocker_call,  // dc_blocker — Phase 8, uses Token::DcBlocker
        split_block,      // split { let ... } — must try before raw_dsp (both SnakeIdent+LBrace, but split has stricter inner syntax)
        raw_dsp_call,     // raw_dsp { ... } — Phase 9, SnakeIdent+LBrace, catches arbitrary brace content after split fails
        fn_call_3_args,   // mix(a, b, c) — must try 3-arg before 2-arg
        fn_call_2_args,   // add(a, b) / multiply(a, b)
        lfo_call,         // lfo sine(...) — Phase 9, SnakeIdent+SnakeIdent+(named_args), must try before noise/gain/adsr
        noise_call,       // noise white/pink — Phase 9, SnakeIdent+SnakeIdent (no parens), must try after lfo (which has parens) but before gain/adsr
        gain_call,
        adsr_call,
        input_ref,
        output_ref,
        literal_float,
        param_ref,
    ));

    // Chain expression: one or more DSP nodes connected by `->`.
    let chain_expr = dsp_node.clone()
        .then(
            just(Token::Arrow)
                .ignore_then(dsp_node.clone())
                .repeated()
                .collect::<Vec<RawDspNode>>()
        )
        .map_with(|(first, rest), e| {
            let mut nodes = vec![first];
            nodes.extend(rest);
            RawChainExpr { nodes, span: e.span() }
        });

    // ── Phase 4: Process block ─────────────────────────────────────────────────

    // `let name = chain_expr` binding
    let let_binding = just(Token::Let)
        .ignore_then(just(Token::SnakeIdent).map_with(|_, e| e.span()))
        .then_ignore(just(Token::Eq))
        .then(chain_expr.clone())
        .map_with(|(name_span, expr), e| RawLetBinding {
            name_span,
            expr,
            span: e.span(),
        });

    // A process statement is either a let binding or a chain expression.
    // Try let_binding first (it starts with `let` keyword, structurally distinct).
    let process_stmt = choice((
        let_binding.map(RawProcessStatement::Let),
        chain_expr.clone().map(RawProcessStatement::Chain),
    ));

    // Process block body: zero or more statements, each terminated by newlines.
    let process_body = optional_newlines.clone()
        .ignore_then(
            process_stmt
                .then_ignore(newlines.clone())
                .repeated()
                .collect::<Vec<_>>()
        )
        .then_ignore(optional_newlines.clone());

    let process_block = just(Token::Process)
        .ignore_then(
            process_body.delimited_by(just(Token::LBrace), just(Token::RBrace))
        )
        .map_with(|statements, e| {
            RawItem::Process(RawProcessBlock { statements, span: e.span() })
        });

    // ── Phase 4: Params block ──────────────────────────────────────────────────

    // `param name ["Display"]? : Unit? = default [min..max]`
    // The unit is optional — "Hz" is a PascalIdent, "db"/"ms" are SnakeIdents.
    // When unit is missing, the syntax is `param name : = default [min..max]`
    // (colon still required, no unit before `=`).
    //
    // Unit token: PascalIdent (Hz) or SnakeIdent (db, ms, linear).
    // Optional display override: a StringLit before the colon.
    let unit_ident = choice((
        just(Token::PascalIdent).map_with(|_, e| e.span()),
        just(Token::SnakeIdent).map_with(|_, e| e.span()),
    ));

    let param_decl = just(Token::Param)
        .ignore_then(just(Token::SnakeIdent).map_with(|_, e| e.span())) // name
        .then(
            // Optional display override: StringLit before the colon
            just(Token::StringLit).map_with(|_, e| e.span()).or_not()
        )
        .then_ignore(just(Token::Colon))
        .then(unit_ident.or_not()) // optional unit
        .then_ignore(just(Token::Eq))
        .then(float_val.clone()) // default value
        .then(
            // Range: [ min .. max ]
            float_val.clone()
                .then_ignore(just(Token::DotDot))
                .then(float_val.clone())
                .delimited_by(just(Token::LBracket), just(Token::RBracket))
        )
        .map_with(|((((name_span, display_span), unit_span), default_span), (range_min_span, range_max_span)), e| {
            RawParamDecl {
                name_span,
                display_span,
                unit_span,
                default_span,
                range_min_span,
                range_max_span,
                span: e.span(),
            }
        });

    // Params block body: zero or more param decls, each terminated by newlines.
    let params_body = optional_newlines.clone()
        .ignore_then(
            param_decl
                .then_ignore(newlines.clone())
                .repeated()
                .collect::<Vec<_>>()
        )
        .then_ignore(optional_newlines.clone());

    let params_block = just(Token::Params)
        .ignore_then(
            params_body.delimited_by(just(Token::LBrace), just(Token::RBrace))
        )
        .map_with(|params, e| {
            RawItem::Params(RawParamsBlock { params, span: e.span() })
        });

    // ── Top-level: one or more plugin/test/params/process items ────────────────
    let top_level_item = choice((
        plugin_decl,
        test_decl,
        params_block,
        process_block,
    ));

    optional_newlines.clone()
        .ignore_then(
            top_level_item
                .then_ignore(just(Token::Newline).repeated())
                .repeated()
                .at_least(1)
                .collect::<Vec<_>>()
        )
        .then_ignore(optional_newlines)
        .then_ignore(end())
}
