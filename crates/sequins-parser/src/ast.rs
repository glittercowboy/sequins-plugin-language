// AST node types for the Sequins compiler.
//
// Design principles:
//  1. Every node carries `span: SimpleSpan` — byte offsets into the source file.
//     The type checker and error renderer use these to point at the right source location.
//  2. Every node carries `audio_context: AudioContext` initialized to `Unknown`.
//     The parser is context-free — it cannot determine whether a signal path is
//     audio or not. The type checker (Plan 04) resolves Unknown → AudioPath or NonAudioPath.
//     Designing AudioContext in now (LANG-08) avoids restructuring the AST later.
//  3. All node types derive Debug, Clone, PartialEq for snapshot testing and equality checks.

use chumsky::prelude::SimpleSpan;

/// Indicates whether an AST node participates in an audio signal path.
///
/// The parser always produces Unknown — it cannot resolve signal flow.
/// The type checker (Plan 04) resolves each Unknown to AudioPath or NonAudioPath
/// based on whether the node connects to the plugin's audio output chain.
///
/// LANG-08: AudioContext markers must be present on every AST node from the start
/// to enable the type checker to annotate without restructuring the AST.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioContext {
    /// Node is on an audio signal path (resolved by type checker)
    AudioPath,
    /// Node is not on an audio signal path (resolved by type checker)
    NonAudioPath,
    /// Parser-produced initial value — type checker resolves this
    Unknown,
}

/// Whether an I/O declaration is an input or output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IoKind {
    Input,
    Output,
}

/// An I/O declaration inside a plugin block: `input stereo` or `output stereo`.
///
/// Currently "stereo" is the only supported channel format. Future phases
/// will extend this with other formats (mono, surround, etc.).
#[derive(Debug, Clone, PartialEq)]
pub struct IoDecl {
    /// Whether this is an input or output declaration
    pub kind: IoKind,
    /// Byte span of the entire declaration (from `input`/`output` to end of format keyword)
    pub span: SimpleSpan,
    /// Always Unknown from the parser — type checker resolves to AudioPath/NonAudioPath
    pub audio_context: AudioContext,
}

/// A `sample_rate` reference inside a plugin block.
///
/// Indicates the plugin needs access to the host's sample rate at runtime.
/// The type checker (Plan 04) will verify this is used correctly.
#[derive(Debug, Clone, PartialEq)]
pub struct SampleRateRef {
    /// Byte span of the `sample_rate` keyword
    pub span: SimpleSpan,
    /// Always Unknown from the parser — type checker resolves
    pub audio_context: AudioContext,
}

/// Items that can appear inside a plugin body block.
///
/// This is an extensible enum — future phases will add variants like
/// `Param(ParamDecl)`, `Body(BodyExpr)`, etc. without restructuring existing code.
#[derive(Debug, Clone, PartialEq)]
pub enum PluginBody {
    Io(IoDecl),
    SampleRate(SampleRateRef),
    /// `latency: 512` — static latency declaration for DAW delay compensation (TOOL-07).
    /// Value is in samples. Emits `context.set_latency_samples(N)` in generated initialize().
    Latency(u32),
}

/// A `plugin Name { ... }` declaration.
///
/// The top-level construct in a Sequins file. A file contains exactly one
/// PluginDecl in Phase 1 (multiple plugins are a future extension).
#[derive(Debug, Clone, PartialEq)]
pub struct PluginDecl {
    /// The plugin name (e.g. "Gain") extracted from source
    pub name: String,
    /// Byte span of the name token only (not the whole declaration)
    pub name_span: SimpleSpan,
    /// All items declared in the plugin body
    pub body: Vec<PluginBody>,
    /// Byte span of the entire plugin declaration
    pub span: SimpleSpan,
    /// Always Unknown from the parser — type checker resolves
    pub audio_context: AudioContext,
}

// ── Test block AST nodes ───────────────────────────────────────────────────────

/// The kind of test input signal — what gets fed into the plugin under test.
///
/// `impulse`  — single-sample spike at t=0, then silence. Standard for measuring
///              gain transfer functions (impulse response).
/// `silence`  — all-zero signal. Verifies no self-oscillation or DC offset.
#[derive(Debug, Clone, PartialEq)]
pub enum TestSignal {
    Impulse,
    Silence,
}

/// A single assertion inside a `test` block.
///
/// Three assertion types are supported in Phase 3:
///   - `signal_nonzero`              — output has at least one non-zero sample
///   - `signal_nonzero = false`      — output is all zeros
///   - `no_denormals`                — no subnormal samples in output
///   - `output_matches_reference [...]  tolerance N` — sample-by-sample comparison
#[derive(Debug, Clone, PartialEq)]
pub enum TestAssertion {
    /// `assert signal_nonzero` or `assert signal_nonzero = false`
    SignalNonzero {
        /// true = output should be nonzero; false = output should be all zeros
        expected: bool,
        span: SimpleSpan,
    },
    /// `assert no_denormals`
    NoDenormals {
        span: SimpleSpan,
    },
    /// `assert output_matches_reference [1.0, 0.5] tolerance 1e-6`
    OutputMatchesReference {
        reference: Vec<f32>,
        tolerance: f32,
        span: SimpleSpan,
    },
}

/// A `test Name { ... }` declaration.
///
/// Lives at the top level of a .sqns file alongside the plugin declaration.
/// The test block specifies:
///   - A test input signal (signal impulse / signal silence)
///   - One or more assertions against the simulation output
///
/// Test blocks are consumed by the `sequins test` command via sequins-sim.
/// They are invisible to the build pipeline (codegen ignores them).
#[derive(Debug, Clone, PartialEq)]
pub struct TestDecl {
    /// Human-readable test name (e.g. "gain_unity_pass")
    pub name: String,
    /// Byte span of the name token only
    pub name_span: SimpleSpan,
    /// The input signal to use for simulation
    pub signal: TestSignal,
    /// Assertions to check against simulation output (may be empty)
    pub assertions: Vec<TestAssertion>,
    /// Byte span of the entire test declaration
    pub span: SimpleSpan,
}

// ── Phase 4 DSP grammar AST nodes ─────────────────────────────────────────────

/// Unit type for parameter declarations.
///
/// `Hz`     — frequency in Hertz (e.g. cutoff frequency 20..20000 Hz)
/// `Db`     — decibels (e.g. gain -60..+12 dB)
/// `Ms`     — milliseconds (e.g. attack 0..500 ms)
/// `Linear` — dimensionless ratio (e.g. gain 0.0..1.0, no unit)
#[derive(Debug, Clone, PartialEq)]
pub enum ParamUnit {
    Hz,
    Db,
    Ms,
    Linear,
}

/// A parameter declaration: `param freq: Hz = 440 [20..20000]`
///
/// The parameter name is a snake_case identifier.
/// The unit is optional — omitting it defaults to ParamUnit::Linear.
/// The display_override is an optional quoted string for DAW UI labeling.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamDecl {
    /// Parameter name, e.g. "freq"
    pub name: String,
    /// Byte span of the name token
    pub name_span: SimpleSpan,
    /// Optional display name override for DAW UI, e.g. "Cutoff"
    pub display_override: Option<String>,
    /// Physical unit (defaults to Linear if not specified)
    pub unit: ParamUnit,
    /// Default value
    pub default: f32,
    /// Minimum value of the parameter range
    pub range_min: f32,
    /// Maximum value of the parameter range
    pub range_max: f32,
    /// Byte span of the entire param declaration
    pub span: SimpleSpan,
}

/// A `params { ... }` block containing parameter declarations.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamsBlock {
    pub params: Vec<ParamDecl>,
    pub span: SimpleSpan,
}

/// Filter mode for `filter` DSP nodes.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterMode {
    /// Low-pass filter
    Lp,
    /// High-pass filter
    Hp,
    /// Band-pass filter
    Bp,
    /// Notch (band-reject) filter
    Notch,
}

/// Oscillator waveform type for `osc` DSP nodes.
#[derive(Debug, Clone, PartialEq)]
pub enum Waveform {
    Sine,
    Saw,
    Square,
    Triangle,
}

/// A DSP node in a signal chain.
///
/// These are the building blocks of a `process { ... }` block.
/// Nodes are connected by `->` to form a ChainExpr.
///
/// Deviation: Added `LiteralFloat` variant (Rule 2 — missing critical functionality).
/// Named argument values like `q: 0.7` require a way to represent float literals
/// as DSP nodes within a ChainExpr. The plan's DspNode variants cover named
/// references and DSP calls but not literal numeric values in argument position.
///
/// Deviation: Added `GainParam` variant (Rule 2 — missing critical functionality).
/// `gain(mix)` where `mix` is a declared parameter requires a way to reference
/// a parameter by name as the gain source. `gain(0.5)` covers literal gain;
/// `gain(mix)` maps to `GainParam { name: "mix" }` — codegen emits
/// `self.params.mix.smoothed.next()` for real-time DAW automation.
///
/// Phase 7 additions: Signal math functions for parallel routing.
#[derive(Debug, Clone, PartialEq)]
pub enum DspNode {
    /// `gain(0.5)` — simple gain multiplier with literal value
    Gain {
        value: f32,
        span: SimpleSpan,
    },
    /// `gain(param_name)` — gain driven by a declared parameter
    ///
    /// Added in Phase 4 to support `gain(mix)` where `mix` is a declared param.
    /// The codegen emits `self.params.{name}.smoothed.next()` for DAW automation.
    GainParam {
        name: String,
        span: SimpleSpan,
    },
    /// `filter lp(freq: cutoff, q: 0.7)` — filter with mode and named args
    FilterCall {
        mode: FilterMode,
        args: Vec<(String, ChainExpr)>,
        span: SimpleSpan,
    },
    /// `delay(time: 0.5)` — delay line with named args
    DelayCall {
        args: Vec<(String, ChainExpr)>,
        span: SimpleSpan,
    },
    /// `osc sine(freq: 440)` — oscillator with waveform and named args
    OscCall {
        waveform: Waveform,
        args: Vec<(String, ChainExpr)>,
        span: SimpleSpan,
    },
    /// `adsr(attack: 0.01, decay: 0.1, sustain: 0.7, release: 0.5)` — envelope
    AdsrCall {
        args: Vec<(String, ChainExpr)>,
        span: SimpleSpan,
    },
    /// `input` or `input.left` or `input.right` — audio input reference
    InputRef {
        /// None = full stereo input; Some("left") or Some("right") = channel access
        channel: Option<String>,
        span: SimpleSpan,
    },
    /// `output` — audio output reference (final sink in chain)
    OutputRef {
        span: SimpleSpan,
    },
    /// A bare parameter name reference in a signal chain, e.g. `cutoff_freq`
    ParamRef {
        name: String,
        span: SimpleSpan,
    },
    /// A literal float value in argument position, e.g. `0.7` in `q: 0.7`
    LiteralFloat {
        value: f32,
        span: SimpleSpan,
    },
    // ── Phase 7: Signal math functions for parallel routing ──────────────────

    /// `mix(a, b, amount)` — crossfade two signals by a parameter amount.
    ///
    /// ROUTE-02: a*(1-amount) + b*amount. At amount=0 → fully a. At amount=1 → fully b.
    /// Positional args: first two are signal references (let binding names),
    /// third is a parameter name (declared in params block, range 0..1).
    MixCall {
        /// Name of the first signal (let binding name)
        a: String,
        /// Name of the second signal (let binding name)
        b: String,
        /// Name of the mix parameter controlling crossfade (0..1)
        amount: String,
        span: SimpleSpan,
    },

    /// `add(a, b)` — sum two signals: a_l + b_l, a_r + b_r.
    ///
    /// ROUTE-03: simple signal addition for parallel path merging.
    AddCall {
        /// Name of the first signal
        a: String,
        /// Name of the second signal
        b: String,
        span: SimpleSpan,
    },

    /// `multiply(signal, modulator)` — modulate amplitude: signal * modulator.
    ///
    /// ROUTE-03: modulator can be a param name or a let binding (signal bus).
    MultiplyCall {
        /// Name of the signal to scale
        signal: String,
        /// Name of the modulator param or signal bus
        modulator: String,
        span: SimpleSpan,
    },

    /// `split { let dry = ...; let wet = ...; }` — parallel path grouping.
    ///
    /// ROUTE-01: syntactic sugar for let bindings. During AST conversion,
    /// the contained bindings are hoisted into the enclosing process block.
    /// The SplitBlock itself is removed from the chain.
    SplitBlock {
        /// Let bindings inside the split block (hoisted to enclosing process block)
        bindings: Vec<LetBinding>,
        span: SimpleSpan,
    },

    // ── Phase 8: Feedback mechanism ──────────────────────────────────────────

    /// `feedback(source_binding)` — read from named bus from previous process() call.
    ///
    /// ROUTE-05: enables feedback routing with compiler-enforced 1-sample delay.
    /// The source_binding must be a declared let binding in the process block.
    /// Lowering creates an SfgNode::Feedback with an EdgeKind::Feedback back-edge.
    FeedbackRef {
        /// Name of the let binding to read from (previous process() call's value).
        source: String,
        span: SimpleSpan,
    },

    /// `dc_blocker` — explicit DC offset removal filter (chain syntax: signal -> dc_blocker).
    ///
    /// Phase 8: suppresses COMP-01 auto-insertion warning when present.
    /// Coefficient: 1.0 - (2.0 * PI * 5.0 / sample_rate) computed in initialize().
    DcBlockerCall {
        span: SimpleSpan,
    },

    // ── Phase 9: LFO primitive ──────────────────────────────────────────────

    /// `lfo sine(rate: lfo_rate, depth: lfo_depth)` — low-frequency oscillator.
    ///
    /// DSP-06: LFO with waveform selection and named rate/depth parameters.
    /// Rate is clamped to 100 Hz at codegen (locked decision: audio-rate LFO is not supported).
    /// Output is a control signal (SignalType::Control) — multiply with audio for AM modulation.
    LfoCall {
        waveform: Waveform,
        args: Vec<(String, ChainExpr)>,
        span: SimpleSpan,
    },

    // ── Phase 9: Envelope follower, Allpass, Waveshaper ────────────────────

    /// `env_follower(attack: attack_ms, release: release_ms)` — peak envelope follower.
    ///
    /// DSP-07: Tracks input amplitude using peak detection (not RMS — locked decision).
    /// Output is 0.0..1.0 control signal representing input envelope level.
    EnvFollowerCall {
        args: Vec<(String, ChainExpr)>,
        span: SimpleSpan,
    },

    /// `allpass(coeff: ap_coeff)` — Schroeder first-order allpass filter.
    ///
    /// DSP-08: Phase-shifting filter for phasers/reverb building blocks.
    /// Coefficient clamped to -0.99..0.99 at codegen.
    AllpassCall {
        args: Vec<(String, ChainExpr)>,
        span: SimpleSpan,
    },

    /// `waveshaper(drive: drive_param)` — tanh soft-clip waveshaper.
    ///
    /// DSP-09: Normalized tanh distortion: tanh(x*drive)/tanh(drive).
    /// Triggers COMP-01 auto-insertion of DcBlocker when no explicit dc_blocker present.
    WaveshaperCall {
        args: Vec<(String, ChainExpr)>,
        span: SimpleSpan,
    },

    // ── Phase 9: Noise generator ───────────────────────────────────────────

    /// `noise white` or `noise pink` — noise generator source node.
    ///
    /// DSP-11: White noise uses SmallRng per-instance. Pink noise uses Paul Kellett's
    /// 3-term approximation. No input signal, no params — pure source node.
    NoiseCall {
        noise_type: NoiseType,
        span: SimpleSpan,
    },

    // ── Phase 9: raw_dsp escape hatch ──────────────────────────────────────

    /// `raw_dsp { ... }` — verbatim Rust code injection (SAFE-01).
    ///
    /// Injection point variables (locked names per Roadmap v1.1):
    ///   - raw_in_l, raw_in_r: input from predecessor node
    ///   - raw_out_l, raw_out_r: output expected by successor node
    /// W0002 warning emitted for every raw_dsp block.
    RawDspBlock {
        /// Verbatim Rust code between the braces
        code: String,
        span: SimpleSpan,
    },
}

/// Noise generator type for `noise` DSP nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoiseType {
    /// White noise — uniform random samples
    White,
    /// Pink noise — Paul Kellett's 3-term approximation
    Pink,
}

/// A chain expression: DSP nodes connected by `->`.
///
/// Examples:
///   `input -> gain(0.5) -> output`   — 3 nodes
///   `cutoff`                          — 1 node (single ParamRef)
///   `0.7`                             — 1 node (single LiteralFloat)
#[derive(Debug, Clone, PartialEq)]
pub struct ChainExpr {
    pub nodes: Vec<DspNode>,
    pub span: SimpleSpan,
}

/// A `let name = expr` binding inside a `process` block.
///
/// Creates a named signal bus for reuse: `let dry = input`
#[derive(Debug, Clone, PartialEq)]
pub struct LetBinding {
    /// Bus name (snake_case)
    pub name: String,
    /// Byte span of the name token
    pub name_span: SimpleSpan,
    /// The signal chain assigned to this name
    pub expr: ChainExpr,
    /// Byte span of the entire let binding
    pub span: SimpleSpan,
}

/// Statements that can appear inside a `process { ... }` block.
#[derive(Debug, Clone, PartialEq)]
pub enum ProcessStatement {
    /// A named bus binding: `let dry = input`
    Let(LetBinding),
    /// A signal routing chain: `input -> gain(0.5) -> output`
    Chain(ChainExpr),
}

/// A `process { ... }` block containing signal routing statements.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessBlock {
    pub statements: Vec<ProcessStatement>,
    pub span: SimpleSpan,
}

// ── Top-level items ────────────────────────────────────────────────────────────

/// A top-level item in a .sqns file.
///
/// A Sequins file contains exactly one plugin declaration, zero or more test
/// declarations, and optionally one params block and one process block.
/// The type checker enforces the plugin cardinality constraint.
#[derive(Debug, Clone, PartialEq)]
pub enum TopLevelItem {
    Plugin(PluginDecl),
    Test(TestDecl),
    /// `params { ... }` block with parameter declarations
    Params(ParamsBlock),
    /// `process { ... }` block with signal routing
    Process(ProcessBlock),
}

/// The top-level AST produced by parsing a .sqns file.
///
/// Contains an ordered list of top-level items (plugins, test blocks, params, process).
/// The type checker validates that exactly one Plugin item exists.
///
/// Previously `enum Ast { Plugin(PluginDecl) }` — changed to a struct with
/// `items: Vec<TopLevelItem>` in Phase 3 to support test blocks alongside the
/// plugin declaration. All downstream consumers extract the plugin via
/// `items.iter().filter_map(TopLevelItem::as_plugin)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Ast {
    pub items: Vec<TopLevelItem>,
}
