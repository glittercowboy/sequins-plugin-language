// Type system for Sequins Phase 1.
//
// Phase 1 types are simple and deterministic — no inference required.
// Each AST node gets exactly one type based on its syntactic role.
//
// Type assignment:
//   IoDecl (input/output stereo)  → Type::Stereo
//   SampleRateRef                 → Type::SampleRate
//   PluginDecl                    → Type::PluginMeta

/// Types assignable to Sequins AST nodes in Phase 1.
///
/// Not a full type inference system — Phase 1 types are simple and deterministic.
/// Each node kind maps to exactly one type based on its syntactic form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    /// The stereo audio channel format type.
    /// Assigned to: IoDecl (input/output stereo declarations).
    Stereo,

    /// The sample rate value type.
    /// Assigned to: SampleRateRef nodes.
    SampleRate,

    /// The plugin metadata type.
    /// Assigned to: PluginDecl nodes (the top-level plugin block).
    PluginMeta,

    /// Type could not be determined (placeholder for future inference).
    /// Should not appear after a successful type check.
    Unknown,
}
