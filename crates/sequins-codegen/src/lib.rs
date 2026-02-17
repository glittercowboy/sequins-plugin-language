// sequins-codegen: compiler backend for the Sequins DSL.
//
// Translates a Phase 2 SFG IR (SfgGraph) into a complete, compilable
// nih-plug Rust project. The generated project produces a VST3 plugin
// that can be bundled and loaded in a DAW.
//
// Public API:
//   emit_plugin(graph)              → String of formatted nih-plug Rust source
//   write_project(graph, output_dir) → writes a complete Cargo project to disk
//
// Module layout:
//   emit.rs      — core codegen: SfgGraph → Rust source string
//   template.rs  — file templates: Cargo.toml, bundler.toml, xtask scaffolding
//   class_id.rs  — deterministic VST3 class ID from plugin name

pub mod class_id;
pub mod emit;
pub mod template;

pub use emit::emit_plugin;

use sequins_ir::SfgGraph;
use std::path::Path;

/// Write a complete generated Cargo project to the output directory.
///
/// Creates the following structure:
/// ```text
/// {output_dir}/
///   Cargo.toml          — workspace with xtask member, cdylib, nih_plug dep
///   bundler.toml        — maps crate name to VST3 display name
///   src/
///     lib.rs            — generated nih-plug plugin source
///   xtask/
///     Cargo.toml        — xtask crate depending on nih_plug_xtask
///     src/
///       main.rs         — xtask entry point: nih_plug_xtask::main()
/// ```
///
/// The caller is responsible for running `rustfmt --edition 2021` on
/// `src/lib.rs` after this function returns.
pub fn write_project(_graph: &SfgGraph, _output_dir: &Path) -> std::io::Result<()> {
    todo!()
}
