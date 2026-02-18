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

pub use emit::{emit_params_from_decls, emit_plugin, emit_plugin_au, emit_process_from_sfg};

use sequins_ir::node::SfgNode;
use sequins_ir::SfgGraph;
use std::fs;
use std::path::Path;

/// Write a complete generated Cargo project to the output directory.
///
/// Creates the following structure:
/// ```text
/// {output_dir}/
///   .cargo/
///     config.toml       — registers `cargo xtask` alias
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
/// `{output_dir}/src/lib.rs` after this function returns. This function
/// does NOT run rustfmt — that is the CLI layer's concern (Plan 02-03).
///
/// # Errors
/// Returns `Err` if any file or directory creation fails. Partial output
/// may be written on failure — callers should clean up the output directory
/// on error if idempotency is required.
pub fn write_project(graph: &SfgGraph, output_dir: &Path) -> std::io::Result<()> {
    write_project_with_options(graph, output_dir, false)
}

/// Write a generated Cargo project with optional AUv2 support.
///
/// When `au` is true:
///   - Cargo.toml includes `clap-wrapper` dependency with `auv2` feature
///   - lib.rs includes `clap_wrapper::export_auv2!()` after CLAP export
pub fn write_project_au(graph: &SfgGraph, output_dir: &Path, au: bool) -> std::io::Result<()> {
    write_project_with_options(graph, output_dir, au)
}

fn write_project_with_options(graph: &SfgGraph, output_dir: &Path, au: bool) -> std::io::Result<()> {
    let crate_name = graph.crate_name();
    // Display name is the PascalCase plugin name (e.g., "GainPlugin").
    // The bundler.toml maps this to the .vst3 bundle display name.
    let display_name = graph.plugin_name();

    // Create directory structure.
    let src_dir = output_dir.join("src");
    let xtask_src_dir = output_dir.join("xtask").join("src");
    let cargo_config_dir = output_dir.join(".cargo");
    fs::create_dir_all(&src_dir)?;
    fs::create_dir_all(&xtask_src_dir)?;
    fs::create_dir_all(&cargo_config_dir)?;

    // Write .cargo/config.toml — registers `cargo xtask` alias.
    // Without this, `cargo xtask bundle` fails: "no such command: xtask".
    fs::write(
        cargo_config_dir.join("config.toml"),
        template::cargo_config_toml(),
    )?;

    // Detect SFG features for conditional Cargo.toml dependencies.
    let indexed_nodes = graph.schedule_connected_nodes_indexed();
    let has_noise = indexed_nodes.iter().any(|(_, n)| matches!(n, SfgNode::Noise(_)));
    let has_raw_dsp = indexed_nodes.iter().any(|(_, n)| matches!(n, SfgNode::RawDsp { .. }));

    // Write Cargo.toml (top-level workspace + plugin crate config).
    // When au=true, includes clap-wrapper dependency for AUv2 format output.
    // When has_noise=true, includes rand dependency for SmallRng noise generation.
    fs::write(
        output_dir.join("Cargo.toml"),
        template::cargo_toml_with_features(&crate_name, au, has_noise, has_raw_dsp),
    )?;

    // Write bundler.toml (maps crate name to .vst3 display name).
    fs::write(
        output_dir.join("bundler.toml"),
        template::bundler_toml(&crate_name, display_name),
    )?;

    // Write the generated plugin source.
    // When au=true, includes clap_wrapper::export_auv2!() for AUv2 format output.
    fs::write(src_dir.join("lib.rs"), emit_plugin_au(graph, au))?;

    // Write xtask Cargo.toml.
    fs::write(
        output_dir.join("xtask").join("Cargo.toml"),
        template::xtask_cargo_toml(&crate_name),
    )?;

    // Write xtask entry point.
    fs::write(xtask_src_dir.join("main.rs"), template::xtask_main_rs())?;

    Ok(())
}
