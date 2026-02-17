// SfgGraph — Phase 2 flat stub for the signal flow graph.
//
// Represents the minimal gain→output path needed for codegen in Phase 2.
// Intentionally a flat struct (no petgraph). Phase 3 replaces the internals
// with a petgraph-backed DAG while keeping the public API surface stable.
//
// Public API contract (stable across Phase 2 → Phase 3):
//   - plugin_name()  → the original PascalCase plugin name (e.g., "GainPlugin")
//   - crate_name()   → the Cargo package name (e.g., "gainplugin")
//   - source_file    → path to the .sqns source
//   - gain_node      → the implicit gain parameter

use serde::Serialize;

use crate::node::GainNode;

/// Phase 2 stub: flat representation of the gain→output signal flow path.
///
/// Created by `lower(TypedAst, source_file)`. Consumed by `sequins-codegen`
/// to emit nih-plug Rust source. Phase 3 replaces the implementation with a
/// petgraph DAG without changing the fields or methods used by codegen.
#[derive(Debug, Clone, Serialize)]
pub struct SfgGraph {
    /// PascalCase plugin name as declared in the .sqns source (e.g., "GainPlugin").
    /// Used directly as the Rust struct name in generated code.
    pub plugin_name: String,

    /// Path to the .sqns source file that produced this graph.
    /// Used in `// GENERATED: from {source_file}` comments.
    pub source_file: String,

    /// The implicit gain node for Phase 2's gain→output signal path.
    pub gain_node: GainNode,
}

impl SfgGraph {
    /// Returns the Cargo package name for the generated crate.
    ///
    /// Converts the PascalCase plugin name to all-lowercase (no separators).
    /// Example: "GainPlugin" → "gainplugin"
    ///
    /// This matches the Cargo.toml package name convention used by sequins-codegen
    /// when generating the intermediate Rust project.
    pub fn crate_name(&self) -> String {
        self.plugin_name.to_lowercase()
    }

    /// Returns the PascalCase plugin name for use in generated Rust identifiers.
    ///
    /// This is the same as `self.plugin_name` but accessed via a method to
    /// keep the codegen side's dependency on the field transparent.
    pub fn plugin_name(&self) -> &str {
        &self.plugin_name
    }
}
