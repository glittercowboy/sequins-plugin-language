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

/// A top-level item in a .sqns file.
///
/// A Sequins file contains exactly one plugin declaration and zero or more test
/// declarations. The type checker enforces the plugin cardinality constraint.
#[derive(Debug, Clone, PartialEq)]
pub enum TopLevelItem {
    Plugin(PluginDecl),
    Test(TestDecl),
}

/// The top-level AST produced by parsing a .sqns file.
///
/// Contains an ordered list of top-level items (plugins and test blocks).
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
