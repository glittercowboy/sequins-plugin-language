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

/// Top-level AST variant. A Sequins file is currently always a single plugin.
///
/// Defined as an enum to allow future extension (e.g., Ast::Import, Ast::TypeAlias)
/// without breaking the match arms that already exist.
#[derive(Debug, Clone, PartialEq)]
pub enum Ast {
    Plugin(PluginDecl),
}
