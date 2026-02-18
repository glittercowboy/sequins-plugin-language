// AudioContext resolution for the Sequins type checker.
//
// The parser initializes every AST node's audio_context field to AudioContext::Unknown.
// This module resolves those Unknown markers to concrete values:
//
//   IoDecl (input/output)  → AudioPath   (signal path nodes, LANG-08)
//   SampleRateRef          → AudioPath   (accessible in signal processing context per LANG-05)
//   PluginDecl             → NonAudioPath (metadata context, not a signal path node)
//
// LANG-08: Reserving the RT-safety zone architecture without enforcing rules.
// The type checker resolves context now so future phases can enforce RT boundaries
// without restructuring the AST.
//
// Resolution is in-place on a mutable PluginDecl reference — no AST cloning.

use sequins_parser::{AudioContext, IoDecl, PluginBody, PluginDecl, SampleRateRef};

/// Resolve AudioContext::Unknown markers on all nodes in the plugin declaration.
///
/// After this call:
///   - `plugin.audio_context` == `NonAudioPath`
///   - Every `IoDecl` in the body has `audio_context == AudioPath`
///   - Every `SampleRateRef` in the body has `audio_context == AudioPath`
///
/// This is idempotent — calling twice is safe (all Unknown values will be
/// resolved on the first call; subsequent calls are no-ops for already-resolved nodes).
pub fn resolve_audio_context(plugin: &mut PluginDecl) {
    // The plugin declaration itself is metadata context (not an audio signal path node)
    plugin.audio_context = AudioContext::NonAudioPath;

    for item in plugin.body.iter_mut() {
        match item {
            PluginBody::Io(io_decl) => resolve_io_decl(io_decl),
            PluginBody::SampleRate(sr_ref) => resolve_sample_rate_ref(sr_ref),
            PluginBody::Latency(_) => {} // Latency is metadata — no audio context resolution needed
        }
    }
}

/// Resolve an I/O declaration's AudioContext.
///
/// I/O declarations (input/output stereo) are always on the audio signal path —
/// they define the plugin's audio channel connections.
fn resolve_io_decl(io_decl: &mut IoDecl) {
    io_decl.audio_context = AudioContext::AudioPath;
}

/// Resolve a sample_rate reference's AudioContext.
///
/// sample_rate is accessible in signal processing context per LANG-05.
/// It's an AudioPath node because it's typically used in DSP calculations.
fn resolve_sample_rate_ref(sr_ref: &mut SampleRateRef) {
    sr_ref.audio_context = AudioContext::AudioPath;
}
