// sequins-cli: User-facing binary for the Sequins compiler toolchain.
//
// Provides three subcommands:
//   sequins build <file.sqns>   — compile .sqns → .vst3 bundle in ./build/
//   sequins install <file.sqns> — copy built .vst3 to ~/Library/Audio/Plug-Ins/VST3/
//   sequins test <file.sqns>    — run DSP simulation against inline test blocks
//
// Design decisions (from CONTEXT.md):
//   - Minimal output on success: `✓ Built GainPlugin.vst3 (1.2s)` — silence = success
//   - Verbose mode (-v) for stage-by-stage details
//   - Sequins-level errors only — cargo/rustc failures are wrapped as "Internal compiler
//     error — this is a Sequins bug, not yours"
//   - --debug exposes raw cargo output for advanced diagnostics
//   - No auto-actions post-build — just report the output path

mod build;
mod install;
mod test_cmd;

use std::path::PathBuf;
use std::process;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "sequins",
    about = "Sequins compiler — build audio plugins from .sqns source files",
    version
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Compile a .sqns plugin source file into a .vst3 bundle in ./build/
    Build {
        /// Path to the .sqns source file
        file: PathBuf,
        /// Show stage-by-stage progress
        #[arg(short, long)]
        verbose: bool,
        /// Show raw cargo/rustc output (for debugging Sequins bugs)
        #[arg(long)]
        debug: bool,
        /// Also build an AUv2 .component bundle (macOS only — for Logic Pro)
        #[arg(long)]
        au: bool,
    },
    /// Copy a built .vst3 to ~/Library/Audio/Plug-Ins/VST3/
    Install {
        /// Path to the .sqns source file (used to derive plugin name)
        file: PathBuf,
    },
    /// Run DSP simulation against inline test blocks in a .sqns file
    Test {
        /// Path to the .sqns source file
        file: PathBuf,
        /// Output results as JSON
        #[arg(long)]
        json: bool,
    },
}

fn main() {
    let cli = Cli::parse();

    let result = match cli.command {
        Commands::Build {
            file,
            verbose,
            debug,
            au,
        } => build::run_build(&file, verbose, debug, au),
        Commands::Install { file } => install::run_install(&file),
        Commands::Test { file, json } => test_cmd::run_test(&file, json),
    };

    if let Err(e) = result {
        eprintln!("error: {e}");
        process::exit(1);
    }
}
