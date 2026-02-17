// interpreter.rs — SfgInterpreter: maps SfgNode variants to fundsp AudioUnit instances.
//
// The interpreter drives tick()-based sample-by-sample DSP simulation using
// fundsp's AudioUnit trait. This is the reference implementation for verifying
// DSP math correctness before loading the plugin in a DAW.
//
// Architecture:
//   - SfgInterpreter::simulate(graph, input) is the primary entry point
//   - Each SfgNode::Gain is mapped to a fundsp mul() AudioUnit (from prelude32)
//   - SfgNode::Output is a pass-through (collects the final output)
//   - Processing follows schedule_nodes() topological order from sequins-ir
//   - Fixed sample rate: 44100.0 Hz
//
// Gain values:
//   Phase 3 GainNode has param_name but no runtime value (Phase 4 adds param syntax).
//   The default gain is 1.0 (unity). Use with_gain() to override for tests.
//
// fundsp note:
//   - Use `fundsp::prelude32::mul(gain: f32)` — prelude32 operates entirely in f32.
//   - An<X: AudioNode + Sync + Send> implements AudioUnit via blanket impl in audiounit.rs.
//   - Box::new(mul(gain_value)) gives Box<dyn AudioUnit> for runtime polymorphism.
//   - tick(&[f32], &mut [f32]) is the object-safe slice-based API used here.

use fundsp::prelude32::*;
use sequins_ir::graph::SfgGraph;
use sequins_ir::node::SfgNode;

/// Fixed simulation sample rate in Hz.
const SAMPLE_RATE: f64 = 44100.0;

/// Default number of output samples to produce per simulation run.
///
/// 64 samples captures the full impulse response of a gain node (1 sample)
/// with plenty of margin, while keeping simulation sub-millisecond.
pub const N_SAMPLES: usize = 64;

/// DSP interpreter for Signal Flow Graphs.
///
/// Simulates a SfgGraph by mapping each node to a fundsp AudioUnit and
/// driving tick() sample-by-sample. Used by TestRunner to generate
/// simulation output for assertion checking.
pub struct SfgInterpreter {
    /// Override gain value for simulation tests.
    /// In Phase 3, GainNode has no runtime value (defaults to 1.0).
    /// This field allows tests to simulate non-unity gain values (e.g. 0.5).
    gain_override: Option<f32>,
}

impl SfgInterpreter {
    /// Create a new interpreter with default settings (unity gain = 1.0).
    pub fn new() -> Self {
        SfgInterpreter {
            gain_override: None,
        }
    }

    /// Override the gain value for simulation.
    ///
    /// Since Phase 3 GainNode carries only param_name (no runtime value),
    /// this method allows tests to simulate non-unity gain values.
    /// Builder pattern: `SfgInterpreter::new().with_gain(0.5)`.
    pub fn with_gain(mut self, value: f32) -> Self {
        self.gain_override = Some(value);
        self
    }

    /// Simulate the SFG with the given input signal.
    ///
    /// Processes `input` sample-by-sample through the graph in
    /// topological order (schedule_nodes()). Returns output samples
    /// with the same length as the input.
    ///
    /// Processing model (Phase 3 — gain + output only):
    ///   Build a fundsp mul() unit for the Gain node.
    ///   Drive it with tick() for each sample in input.
    ///   Collect into output Vec<f32>.
    ///   Output node is a pass-through — its output IS the gain node's output.
    ///
    /// # Panics
    /// Panics if the graph contains a cycle (schedule_nodes → schedule panics).
    /// Panics if no Gain node is found in the schedule (invalid SfgGraph).
    pub fn simulate(&self, graph: &SfgGraph, input: &[f32]) -> Vec<f32> {
        // Get topological order node data from the IR — the single source of ordering.
        let nodes = graph.schedule_nodes();

        // Determine gain value: use override if set, otherwise default to 1.0 (unity).
        let gain_value: f32 = self.gain_override.unwrap_or(1.0);

        // Build a fundsp gain unit for the Gain node.
        // In Phase 3, the only Gain node in the graph gets the gain_value.
        // SfgNode::Output is a pass-through — no fundsp unit needed.
        let mut gain_unit: Option<Box<dyn AudioUnit>> = None;
        for node in &nodes {
            match node {
                SfgNode::Gain(_) => {
                    // mul(gain_value) takes f32 in prelude32.
                    // An<Binop<...>> implements AudioUnit via blanket impl.
                    let unit: Box<dyn AudioUnit> = Box::new(mul(gain_value));
                    gain_unit = Some(unit);
                }
                SfgNode::Output { .. } => {
                    // Output sink — the gain node's output IS the final output.
                    // No additional fundsp unit needed for pass-through.
                }
                SfgNode::Input { .. } => {
                    // Phase 4: Input source node — pass-through in simulation.
                    // Full implementation in Plan 04-03 (simulation backend extension).
                }
                SfgNode::Filter(_) => {
                    // Phase 4: Filter node — simulation implementation in Plan 04-03.
                    // For now, use identity pass-through to avoid blocking existing tests.
                }
                SfgNode::Delay(_) => {
                    // Phase 4: Delay node — simulation implementation in Plan 04-03.
                }
                SfgNode::Oscillator(_) => {
                    // Phase 4: Oscillator node — simulation implementation in Plan 04-03.
                }
                SfgNode::Envelope(_) => {
                    // Phase 4: Envelope node — simulation implementation in Plan 04-03.
                }
            }
        }

        // Initialize the gain unit for simulation.
        let mut unit = gain_unit.expect(
            "SfgGraph must contain a Gain node for simulation. \
             schedule_nodes() returned no Gain node — check graph construction in sequins-ir.",
        );
        unit.reset();
        unit.set_sample_rate(SAMPLE_RATE);

        // Drive tick() sample-by-sample.
        // tick(&[f32; 1], &mut [f32; 1]) — mono input and output.
        let mut output = Vec::with_capacity(input.len());
        for &sample in input {
            let mut out_buf = [0.0f32; 1];
            unit.tick(&[sample], &mut out_buf);
            output.push(out_buf[0]);
        }

        output
    }
}

impl Default for SfgInterpreter {
    fn default() -> Self {
        Self::new()
    }
}
