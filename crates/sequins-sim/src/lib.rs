// lib.rs — sequins-sim: DSP simulation backend for sequins test.
//
// This crate interprets a SfgGraph (from sequins-ir) via fundsp's AudioUnit trait,
// validates DSP assertions (signal_nonzero, no_denormals, output_matches_reference),
// and renders test results as text or JSON.
//
// Primary entry point: runner::run_tests()
// Output rendering: output::render_text(), output::render_json()

pub mod assertions;
pub mod interpreter;
pub mod output;
pub mod runner;
pub mod signals;
