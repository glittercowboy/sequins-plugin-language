// interpreter.rs — SfgInterpreter: maps SfgNode variants to fundsp AudioUnit instances.
//
// The interpreter drives tick()-based sample-by-sample DSP simulation using
// fundsp's AudioUnit trait. This is the reference implementation for verifying
// DSP math correctness before loading the plugin in a DAW.
//
// Architecture:
//   - SfgInterpreter::simulate(graph, input) is the primary entry point
//   - Each SfgNode::Gain is mapped to a fundsp mul() AudioUnit
//   - SfgNode::Output is a pass-through (collects the final output)
//   - Processing follows schedule() topological order from sequins-ir
//   - Fixed sample rate: 44100 Hz
//
// Gain values:
//   Phase 3 GainNode has param_name but no runtime value (Phase 4 adds param syntax).
//   The default gain is 1.0 (unity). Use with_gain() to override for tests.

use sequins_ir::graph::SfgGraph;

/// DSP interpreter for Signal Flow Graphs.
///
/// Simulates a SfgGraph by mapping each node to a fundsp AudioUnit and
/// driving tick() sample-by-sample. Used by TestRunner to generate
/// simulation output for assertion checking.
pub struct SfgInterpreter {
    /// Override gain value for simulation tests.
    /// In Phase 3, GainNode has no runtime value (defaults to 1.0).
    /// This field allows tests to override for half-gain tests etc.
    gain_override: Option<f32>,
}

impl SfgInterpreter {
    /// Create a new interpreter with default settings (unity gain).
    pub fn new() -> Self {
        SfgInterpreter {
            gain_override: None,
        }
    }

    /// Override the gain value for simulation.
    ///
    /// Since Phase 3 GainNode carries only param_name (no runtime value),
    /// this method allows tests to simulate non-unity gain values.
    pub fn with_gain(mut self, value: f32) -> Self {
        self.gain_override = Some(value);
        self
    }

    /// Simulate the SFG with the given input signal.
    ///
    /// Processes `input` sample-by-sample through the graph in
    /// topological order (schedule()). Returns the output samples.
    ///
    /// # Panics
    /// Panics if the graph contains a cycle (schedule() panics on cycles).
    pub fn simulate(&self, _graph: &SfgGraph, _input: &[f32]) -> Vec<f32> {
        todo!("implement SfgInterpreter::simulate using fundsp AudioUnit")
    }
}

impl Default for SfgInterpreter {
    fn default() -> Self {
        Self::new()
    }
}
