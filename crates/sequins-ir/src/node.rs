// node.rs — SFG node types for the petgraph DAG.
//
// GainNode is the stable public API surface that sequins-codegen depends on
// (param_name, source_line). SfgNode wraps node variants for the petgraph
// DAG — each vertex in the StableDiGraph is an SfgNode.
//
// Phase 3 adds SfgNode enum while keeping GainNode fields unchanged so
// that sequins-codegen can still access graph.gain_node.param_name and
// graph.gain_node.source_line without modification.
//
// Phase 4 adds:
//   - SfgNode::Input  — audio input source node
//   - SfgNode::Filter — biquad filter (mode fixed per instance)
//   - SfgNode::Delay  — delay line with feedback
//   - SfgNode::Oscillator — oscillator (waveform fixed per instance)
//   - SfgNode::Envelope — ADSR envelope
//   - IrParamDecl — parameter metadata for codegen
//   - FilterMode, Waveform — mode enums matching the AST types

use serde::Serialize;
use chumsky::span::SimpleSpan;

/// Captures the gain primitive in the SFG.
///
/// In Phase 2, every plugin has an implicit gain parameter (the .sqns language
/// does not yet have `param` syntax — that is Phase 4). The GainNode is
/// synthesized by the lowering step from the plugin declaration itself.
///
/// Public fields are stable API — sequins-codegen accesses param_name and
/// source_line directly via graph.gain_node.
#[derive(Debug, Clone, Serialize)]
pub struct GainNode {
    /// Name of the gain parameter for codegen identifier generation.
    /// Always "gain" in Phase 2/3 — will be driven by .sqns `param` syntax in Phase 4.
    pub param_name: String,

    /// Source line in the .sqns file where the plugin is declared.
    /// Used by codegen to emit `// GENERATED: from {file} line {N}` comments.
    pub source_line: u32,
}

/// Filter mode for biquad filter nodes.
///
/// Mode is fixed at declaration time (locked decision: mode per instance, not runtime-switchable).
/// This prevents mode-switching artifacts and makes the intent clear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterMode {
    /// Low-pass filter — passes frequencies below cutoff
    Lp,
    /// High-pass filter — passes frequencies above cutoff
    Hp,
    /// Band-pass filter — passes frequencies near center
    Bp,
    /// Notch (band-reject) filter — attenuates frequencies near center
    Notch,
}

/// Oscillator waveform type.
///
/// Waveform is fixed at declaration time (locked decision: no runtime waveform switching).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Waveform {
    Sine,
    Saw,
    Square,
    Triangle,
}

/// A biquad filter node in the SFG.
///
/// Mode is fixed per instance — no runtime switching.
/// freq_param and q_param refer to declared param names (for codegen/sim lookup).
/// q_literal is an alternative when Q is a literal value (e.g., `q: 0.7`).
#[derive(Debug, Clone)]
pub struct FilterNode {
    /// Filter mode (fixed at declaration time)
    pub mode: FilterMode,
    /// Name of the parameter controlling cutoff frequency
    pub freq_param: String,
    /// Name of the parameter controlling Q factor (None if using q_literal)
    pub q_param: Option<String>,
    /// Literal Q value when not a param reference (e.g., `q: 0.7`)
    pub q_literal: Option<f32>,
    /// Source byte span for error reporting
    pub span: SimpleSpan,
}

/// A delay line node in the SFG.
///
/// Feedback is capped at 0.99 at construction time (locked decision: safety cap).
/// Both time and feedback are driven by declared params.
#[derive(Debug, Clone)]
pub struct DelayNode {
    /// Name of the parameter controlling delay time (in ms — converts to seconds at playback)
    pub time_param: String,
    /// Name of the parameter controlling feedback amount (0.0..0.99 safety cap)
    pub feedback_param: String,
    /// Source byte span for error reporting
    pub span: SimpleSpan,
}

/// An oscillator node in the SFG.
///
/// Waveform is fixed per instance (locked decision).
/// freq_param refers to a declared param name.
#[derive(Debug, Clone)]
pub struct OscillatorNode {
    /// Oscillator waveform (fixed at declaration time)
    pub waveform: Waveform,
    /// Name of the parameter controlling oscillator frequency (in Hz)
    pub freq_param: String,
    /// Source byte span for error reporting
    pub span: SimpleSpan,
}

/// An ADSR envelope node in the SFG.
///
/// All four ADSR parameters are driven by declared params.
/// Times are stored in ms (the unit of the param declaration) — convert at playback.
#[derive(Debug, Clone)]
pub struct EnvelopeNode {
    /// Name of the parameter controlling attack time (ms)
    pub attack_param: String,
    /// Name of the parameter controlling decay time (ms)
    pub decay_param: String,
    /// Name of the parameter controlling sustain level (0.0..1.0)
    pub sustain_param: String,
    /// Name of the parameter controlling release time (ms)
    pub release_param: String,
    /// Source byte span for error reporting
    pub span: SimpleSpan,
}

/// Parameter metadata for codegen and sim.
///
/// Lowered from ParamDecl in the AST. The display_name is derived from the
/// snake_case ident (e.g., "cutoff_freq" → "Cutoff Freq") or overridden by
/// the optional display_override in the .sqns source.
#[derive(Debug, Clone, PartialEq)]
pub struct IrParamDecl {
    /// Snake_case parameter name (e.g., "cutoff_freq")
    pub name: String,
    /// Display name for DAW UI (e.g., "Cutoff Freq")
    pub display_name: String,
    /// Physical unit of the parameter
    pub unit: sequins_parser::ParamUnit,
    /// Default value (in declared unit)
    pub default: f32,
    /// Minimum value of the allowed range
    pub range_min: f32,
    /// Maximum value of the allowed range
    pub range_max: f32,
}

/// An LFO (low-frequency oscillator) node in the SFG.
///
/// Waveform is fixed per instance (locked decision).
/// Rate is clamped to 100 Hz at codegen (audio-rate LFO not supported).
/// Output is a control signal — multiply with audio for AM modulation.
///
/// Phase 9 (DSP-06).
#[derive(Debug, Clone)]
pub struct LfoNode {
    /// LFO waveform (fixed at declaration time)
    pub waveform: Waveform,
    /// Name of the parameter controlling LFO rate (in Hz, clamped to 100 Hz)
    pub rate_param: String,
    /// Name of the parameter controlling LFO depth (0.0..1.0 modulation depth)
    pub depth_param: String,
    /// Source byte span for error reporting
    pub span: SimpleSpan,
}

/// An envelope follower node in the SFG.
///
/// Peak detection (not RMS — locked decision). Tracks input amplitude
/// and outputs 0.0..1.0 control signal.
///
/// Phase 9 (DSP-07).
#[derive(Debug, Clone)]
pub struct EnvFollowerNode {
    /// Name of the parameter controlling attack time (ms)
    pub attack_param: String,
    /// Name of the parameter controlling release time (ms)
    pub release_param: String,
    /// Source byte span for error reporting
    pub span: SimpleSpan,
}

/// An allpass filter node in the SFG.
///
/// Schroeder first-order formula: y[n] = -g*x[n] + x[n-1] + g*y[n-1]
/// Coefficient clamped to -0.99..0.99 at codegen.
///
/// Phase 9 (DSP-08).
#[derive(Debug, Clone)]
pub struct AllpassNode {
    /// Name of the parameter controlling allpass coefficient
    pub coeff_param: String,
    /// Source byte span for error reporting
    pub span: SimpleSpan,
}

/// A waveshaper node in the SFG.
///
/// Normalized tanh soft-clip: tanh(x*drive)/tanh(drive).max(1e-6)
/// Stateless — no persistent state fields needed.
/// Triggers COMP-01 auto-insertion of DcBlocker.
///
/// Phase 9 (DSP-09).
#[derive(Debug, Clone)]
pub struct WaveshaperNode {
    /// Name of the parameter controlling drive amount
    pub drive_param: String,
    /// Source byte span for error reporting
    pub span: SimpleSpan,
}

/// Noise generator type for `noise` DSP nodes.
///
/// Phase 9 (DSP-11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoiseType {
    /// White noise — uniform random samples via SmallRng
    White,
    /// Pink noise — Paul Kellett's 3-term approximation
    Pink,
}

/// A noise generator node in the SFG.
///
/// Source node (no input signal, no params). White noise uses SmallRng
/// (stack-allocated, not thread_rng). Pink noise uses Paul Kellett's 3-term
/// approximation on top of white noise.
///
/// Phase 9 (DSP-11).
#[derive(Debug, Clone)]
pub struct NoiseNode {
    /// Noise type (fixed at declaration time)
    pub noise_type: NoiseType,
    /// Source byte span for error reporting
    pub span: SimpleSpan,
}

/// A feedback source node reading from the previous process() call's output.
///
/// The Feedback node has zero Signal-edge predecessors in the DAG.
/// The back-edge from the feedback source to this node is stored as
/// EdgeKind::Feedback (excluded from toposort so the DAG remains acyclic for scheduling).
///
/// Produces the 1-sample-delayed output of `source_binding`.
/// Compile error E0321 is emitted if the feedback cycle has no Delay node.
///
/// Phase 8 (ROUTE-05).
#[derive(Debug, Clone)]
pub struct FeedbackNode {
    /// Name of the let binding to read from (previous process() call's value).
    pub source_binding: String,
    /// Source byte span for error reporting.
    pub span: SimpleSpan,
}

/// A node in the Signal Flow Graph DAG.
///
/// Each vertex in the StableDiGraph<SfgNode, EdgeKind> is one of these variants.
/// The label() method provides a display name for cycle error messages.
///
/// Span data is carried for source-mapping when emitting graph diagnostics.
///
/// Phase 3: Gain + Output
/// Phase 4: + Input, Filter, Delay, Oscillator, Envelope
/// Phase 7: + Mix, Add, Multiply (signal math for parallel routing)
/// Phase 8: + Feedback, DcBlocker (feedback mechanism, ROUTE-05)
#[derive(Debug, Clone)]
pub enum SfgNode {
    /// A gain processing node. Wraps the gain-specific metadata for codegen.
    Gain(GainNode),
    /// The audio output sink. All signal paths must terminate here.
    Output {
        /// Source span of the `output` declaration in the .sqns source.
        span: SimpleSpan,
    },
    /// The audio input source node (Phase 4).
    /// Represents `input` in a process block chain expression.
    Input {
        /// Source span of the `input` reference in the .sqns source.
        span: SimpleSpan,
    },
    /// A biquad filter node (Phase 4).
    Filter(FilterNode),
    /// A delay line node with feedback (Phase 4).
    Delay(DelayNode),
    /// An oscillator node (Phase 4).
    Oscillator(OscillatorNode),
    /// An ADSR envelope node (Phase 4).
    Envelope(EnvelopeNode),

    // ── Phase 7: Signal math nodes for parallel routing ──────────────────────

    /// A mix (crossfade) node merging two signal paths.
    ///
    /// Computes: a*(1-amount) + b*amount. Two predecessor edges (a signal and b signal).
    /// `amount_param` is a declared parameter name with range 0..1.
    /// At amount=0 → fully a. At amount=1 → fully b.
    Mix {
        /// Name of the parameter controlling the crossfade amount (0..1)
        amount_param: String,
        /// Source byte span for error reporting
        span: SimpleSpan,
    },

    /// An add node summing two signal paths.
    ///
    /// Computes: out_l = a_l + b_l, out_r = a_r + b_r. Two predecessor edges.
    /// Used for parallel path merging (ROUTE-03).
    Add {
        /// Source byte span for error reporting
        span: SimpleSpan,
    },

    /// A multiply node modulating one signal by another or by a parameter.
    ///
    /// Computes: out = signal * modulator.
    /// Two predecessor edges if modulator is a signal bus, one if it's a parameter.
    Multiply {
        /// If modulator is a declared param (not a signal bus), its name is stored here.
        /// If modulator is a signal bus (let binding), this is None (two predecessor edges).
        modulator_param: Option<String>,
        /// Source byte span for error reporting
        span: SimpleSpan,
    },

    // ── Phase 9: LFO primitive ────────────────────────────────────────────────

    /// An LFO node — low-frequency oscillator for modulation.
    ///
    /// Rate clamped to 100 Hz. Output is a control signal (not audio).
    /// Multiply with audio for AM modulation (e.g., tremolo).
    ///
    /// Phase 9 (DSP-06).
    Lfo(LfoNode),

    // ── Phase 9: Envelope follower, Allpass, Waveshaper ─────────────────────

    /// An envelope follower node (DSP-07). Peak detection, output 0.0..1.0.
    EnvFollower(EnvFollowerNode),

    /// An allpass filter node (DSP-08). Schroeder first-order.
    Allpass(AllpassNode),

    /// A waveshaper node (DSP-09). Normalized tanh soft-clip.
    /// Triggers COMP-01 auto-insertion of DcBlocker.
    Waveshaper(WaveshaperNode),

    /// A noise generator node (DSP-11). White or pink noise source.
    /// SmallRng per-instance (stack-allocated, not thread_rng).
    Noise(NoiseNode),

    /// A raw_dsp escape hatch node (SAFE-01). Verbatim Rust code injection.
    /// Injection point variables: raw_in_l, raw_in_r, raw_out_l, raw_out_r.
    /// W0002 warning emitted for every raw_dsp block.
    RawDsp {
        /// Verbatim Rust code between the braces
        code: String,
        /// Source byte span for error reporting
        span: SimpleSpan,
    },

    // ── Phase 8: Feedback mechanism ──────────────────────────────────────────

    /// A feedback source node — reads the previous process() call's output of a named bus.
    ///
    /// The 1-sample delay is enforced at compile time (E0321 if no Delay in feedback cycle).
    /// Zero Signal-edge predecessors in the DAG (it's a DAG source).
    /// The back-edge from the feedback source to this node uses EdgeKind::Feedback
    /// (excluded from toposort).
    ///
    /// Codegen emits:
    ///   let n{pos}_out_l = self.n{pos}_fb_prev_l;  // read prev cycle
    ///   // (at end of sample loop:)
    ///   self.n{pos}_fb_prev_l = n{fb_source_pos}_out_l;  // write for next cycle
    ///
    /// Phase 8 (ROUTE-05).
    Feedback(FeedbackNode),

    /// A DC offset removal filter — first-order high-pass IIR.
    ///
    /// Coefficient: 1.0 - (2.0 * PI * 5.0 / sample_rate) — computed in initialize().
    /// Auto-inserted by COMP-01 after feedback and waveshaper paths when not explicitly present.
    ///
    /// Phase 8 (COMP-01). Placeholder match arms in codegen/sim emit panic — real
    /// implementation lands in Plan 08-03.
    DcBlocker {
        /// Source byte span for error reporting (synthesized span for auto-inserted nodes).
        span: SimpleSpan,
        /// True if auto-inserted by COMP-01 (false if explicit in .sqns source).
        auto_inserted: bool,
    },
}

impl SfgNode {
    /// Display name for this node, used in cycle error messages.
    ///
    /// Example: "cycle detected in signal flow: input -> filter -> output"
    pub fn label(&self) -> &str {
        match self {
            SfgNode::Gain(_) => "gain",
            SfgNode::Output { .. } => "output",
            SfgNode::Input { .. } => "input",
            SfgNode::Filter(_) => "filter",
            SfgNode::Delay(_) => "delay",
            SfgNode::Oscillator(_) => "oscillator",
            SfgNode::Envelope(_) => "envelope",
            SfgNode::Mix { .. } => "mix",
            SfgNode::Add { .. } => "add",
            SfgNode::Multiply { .. } => "multiply",
            SfgNode::Lfo(_) => "lfo",
            SfgNode::EnvFollower(_) => "env_follower",
            SfgNode::Allpass(_) => "allpass",
            SfgNode::Waveshaper(_) => "waveshaper",
            SfgNode::Noise(_) => "noise",
            SfgNode::RawDsp { .. } => "raw_dsp",
            SfgNode::Feedback(_) => "feedback",
            SfgNode::DcBlocker { .. } => "dc_blocker",
        }
    }

    /// The byte span of this node's declaration in the .sqns source.
    ///
    /// Used by graph_validate() to point the diagnostic at the right source location.
    pub fn span(&self) -> SimpleSpan {
        match self {
            // GainNode does not carry a SimpleSpan yet (Phase 2 used source_line u32).
            // Use a zero-length span at position 0 as a placeholder until Phase 4
            // threads the raw source byte offsets through lower().
            SfgNode::Gain(_) => SimpleSpan::from(0..0),
            SfgNode::Output { span } => *span,
            SfgNode::Input { span } => *span,
            SfgNode::Filter(n) => n.span,
            SfgNode::Delay(n) => n.span,
            SfgNode::Oscillator(n) => n.span,
            SfgNode::Envelope(n) => n.span,
            SfgNode::Mix { span, .. } => *span,
            SfgNode::Add { span } => *span,
            SfgNode::Multiply { span, .. } => *span,
            SfgNode::Lfo(n) => n.span,
            SfgNode::EnvFollower(n) => n.span,
            SfgNode::Allpass(n) => n.span,
            SfgNode::Waveshaper(n) => n.span,
            SfgNode::Noise(n) => n.span,
            SfgNode::RawDsp { span, .. } => *span,
            SfgNode::Feedback(n) => n.span,
            SfgNode::DcBlocker { span, .. } => *span,
        }
    }
}
