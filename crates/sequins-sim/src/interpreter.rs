// interpreter.rs — SfgInterpreter: maps SfgNode variants to fundsp AudioUnit instances.
//
// The interpreter drives tick()-based sample-by-sample DSP simulation using
// fundsp's AudioUnit trait. This is the reference implementation for verifying
// DSP math correctness before loading the plugin in a DAW.
//
// Architecture (Phase 4 multi-node model):
//   - SfgInterpreter::simulate(graph, input) is the primary entry point
//   - Each SfgNode variant is mapped to a fundsp AudioUnit or custom DSP struct
//   - Processing follows schedule() topological order from sequins-ir
//   - Multi-node signal routing: signals: HashMap<NodeIndex, Vec<f32>>
//   - The Output node's signal is the final result
//
// Phase 4 DSP primitives:
//   - SfgNode::Input → pass-through from input buffer
//   - SfgNode::Gain  → fundsp mul(gain_value) — unchanged from Phase 3
//   - SfgNode::Filter → fundsp lowpass_hz/highpass_hz/bandpass_hz/notch_hz
//   - SfgNode::Delay  → custom DelayBuffer ring buffer struct
//   - SfgNode::Oscillator → fundsp sine_hz/saw_hz/square_hz/triangle_hz
//   - SfgNode::Envelope → fundsp adsr_live with gate signal
//
// Param value injection:
//   SfgInterpreter supports param_values: HashMap<String, f32> for overriding
//   named parameter values. Use with_param("freq", 1000.0) builder pattern.
//
// Multi-node signal routing:
//   For each node in topological order, gather input signals from predecessor nodes
//   (via graph.predecessors(idx)), process the node's DSP, and store output in
//   signals: HashMap<NodeIndex, Vec<f32>>.
//
// Backward compatibility:
//   The existing with_gain() method is preserved. For gain-only graphs (no process block),
//   the single Gain node uses gain_override (or 1.0) as before.
//
// Fixed sample rate: 44100.0 Hz
//
// fundsp note:
//   - Use `fundsp::prelude32::*` — prelude32 operates entirely in f32
//   - An<X: AudioNode + Sync + Send> implements AudioUnit via blanket impl
//   - Box::new(unit) gives Box<dyn AudioUnit> for runtime polymorphism
//   - tick(&[f32], &mut [f32]) is the object-safe slice-based API

use std::collections::HashMap;

use fundsp::prelude32::*;
use sequins_ir::graph::SfgGraph;
use sequins_ir::node::{FilterMode, NoiseType, SfgNode, Waveform};
use sequins_ir::NodeIndex;

/// Fixed simulation sample rate in Hz.
const SAMPLE_RATE: f64 = 44100.0;
const SAMPLE_RATE_F32: f32 = 44100.0;

/// Default number of output samples to produce per simulation run.
///
/// 64 samples captures the full impulse response of a gain node (1 sample)
/// with plenty of margin, while keeping simulation sub-millisecond.
pub const N_SAMPLES: usize = 64;

/// Ring buffer for delay node simulation.
///
/// Implements a fixed-size circular buffer with a single read/write pointer.
/// Used to simulate SfgNode::Delay with configurable delay time and feedback.
///
/// Per Phase 4 research Pattern 6: simple ring buffer, no external deps.
pub struct DelayBuffer {
    buf: Vec<f32>,
    write_pos: usize,
}

impl DelayBuffer {
    /// Create a new delay buffer with the given capacity.
    pub fn new(capacity: usize) -> Self {
        let cap = std::cmp::max(capacity, 1);
        DelayBuffer {
            buf: vec![0.0f32; cap],
            write_pos: 0,
        }
    }

    /// Read the sample at offset `delay_samples` behind the write position.
    pub fn read(&self, delay_samples: usize) -> f32 {
        let capacity = self.buf.len();
        let clamped = std::cmp::min(delay_samples, capacity - 1);
        let read_pos = (self.write_pos + capacity - clamped) % capacity;
        self.buf[read_pos]
    }

    /// Write a sample at the current write position and advance.
    pub fn write(&mut self, value: f32) {
        self.buf[self.write_pos] = value;
        self.write_pos = (self.write_pos + 1) % self.buf.len();
    }
}

/// DSP interpreter for Signal Flow Graphs.
///
/// Simulates a SfgGraph by mapping each node to a fundsp AudioUnit (or custom
/// DSP struct) and driving tick() sample-by-sample. Used by TestRunner to
/// generate simulation output for assertion checking.
///
/// # Multi-node signal routing (Phase 4)
/// simulate() walks nodes in topological order. For each node, it gathers input
/// signals from predecessor nodes (via graph.predecessors()), processes DSP, and
/// stores output in a per-node signal map. The final output is the signal at the
/// Output node.
pub struct SfgInterpreter {
    /// Override gain value for simulation tests.
    /// Preserved for backward compat: gain-only graphs (Phase 3/2) use this.
    gain_override: Option<f32>,

    /// Named parameter value overrides for simulation tests.
    /// Key: param name (e.g., "freq"). Value: f32 value to use.
    /// Populated via with_param() builder.
    param_values: HashMap<String, f32>,
}

impl SfgInterpreter {
    /// Create a new interpreter with default settings (unity gain = 1.0).
    pub fn new() -> Self {
        SfgInterpreter {
            gain_override: None,
            param_values: HashMap::new(),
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

    /// Override a named parameter value for simulation.
    ///
    /// Used to inject test values for SfgNode variants that reference params:
    /// Filter (freq, q), Delay (time, feedback), Oscillator (freq), Envelope (adsr).
    ///
    /// Builder pattern: `SfgInterpreter::new().with_param("freq", 1000.0)`.
    pub fn with_param(mut self, name: &str, value: f32) -> Self {
        self.param_values.insert(name.to_string(), value);
        self
    }

    /// Look up a named param value. Falls back to the provided default.
    fn param(&self, name: &str, default: f32) -> f32 {
        self.param_values.get(name).copied().unwrap_or(default)
    }

    /// Simulate the SFG with the given input signal.
    ///
    /// Processes `input` sample-by-sample through the graph in topological order
    /// (schedule()). Returns output samples with the same length as the input.
    ///
    /// Multi-node routing (Phase 4):
    ///   1. Build a per-node signals map: HashMap<NodeIndex, Vec<f32>>
    ///   2. Walk nodes in topological order
    ///   3. For each node, gather predecessor signals (summed if multiple)
    ///   4. Process DSP to produce this node's output signal
    ///   5. Return the Output node's signal
    ///
    /// Phase 8 feedback mode:
    ///   If ANY SfgNode::Feedback node exists in the schedule, switch to a
    ///   sample-major loop (outer=sample, inner=nodes). This allows feedback
    ///   state to be updated after each complete sample pass, implementing the
    ///   compiler-enforced 1-sample delay required by ROUTE-05.
    ///
    /// # Backward compatibility
    /// For gain-only graphs (Phase 2/3), works exactly as before:
    /// the single Gain node processes the input through a fundsp mul() unit.
    ///
    /// # Panics
    /// Panics if the graph contains a cycle (schedule() panics).
    /// Panics if no Output node is found in the graph.
    pub fn simulate(&self, graph: &SfgGraph, input: &[f32]) -> Vec<f32> {
        let schedule = graph.schedule();

        // Detect if any Feedback node is present — switches to sample-major loop.
        let has_feedback = schedule.iter().any(|&idx| {
            matches!(graph.node_data(idx), Some(SfgNode::Feedback(_)))
        });

        if has_feedback {
            self.simulate_with_feedback(graph, input, &schedule)
        } else {
            self.simulate_node_major(graph, input, &schedule)
        }
    }

    /// Node-major simulation loop (no feedback nodes).
    ///
    /// Outer loop = nodes in topological order.
    /// Inner loop = all samples for this node.
    /// This is efficient for acyclic graphs — each node processes its entire
    /// input buffer in one pass before the next node runs.
    fn simulate_node_major(&self, graph: &SfgGraph, input: &[f32], schedule: &[NodeIndex]) -> Vec<f32> {
        let n = input.len();

        // Per-node output signals: HashMap<NodeIndex, Vec<f32>>
        // Initialized to zeros for all nodes. Each node's process fills its entry.
        let mut signals: HashMap<NodeIndex, Vec<f32>> = HashMap::new();
        for &idx in schedule {
            signals.insert(idx, vec![0.0f32; n]);
        }

        // Track which NodeIndex is the Output node (to return its signal)
        let mut output_idx: Option<NodeIndex> = None;

        // ── Process each node in topological order ────────────────────────────
        for &idx in schedule {
            let node = match graph.node_data(idx) {
                Some(n) => n,
                None => continue,
            };

            // Gather input signal: sum of all predecessor signals.
            // For single-predecessor nodes (common case), this is just the predecessor's output.
            // For multiple predecessors (mixer scenario), signals are summed.
            let predecessors = graph.predecessors(idx);
            let input_signal: Vec<f32> = if predecessors.is_empty() {
                // Source node (Input or Oscillator): use the input buffer or zeros
                input.to_vec()
            } else {
                // Sum predecessor signals sample-by-sample
                let mut sum = vec![0.0f32; n];
                for pred_idx in &predecessors {
                    if let Some(pred_signal) = signals.get(pred_idx) {
                        for (s, &p) in sum.iter_mut().zip(pred_signal.iter()) {
                            *s += p;
                        }
                    }
                }
                sum
            };

            // Phase 7 signal math nodes need individual predecessor signals (not summed).
            // Handle signal math nodes before the generic process_node() path.
            let node_output = match node {
                SfgNode::Mix { amount_param, .. } => {
                    // Mix: crossfade between two predecessor signals.
                    // a*(1-amount) + b*amount where a=predecessors[0], b=predecessors[1].
                    let amount = self.param(amount_param, 0.5);
                    let (sig_a, sig_b) = if predecessors.len() >= 2 {
                        let a = signals.get(&predecessors[0]).cloned().unwrap_or_else(|| vec![0.0f32; n]);
                        let b = signals.get(&predecessors[1]).cloned().unwrap_or_else(|| vec![0.0f32; n]);
                        (a, b)
                    } else {
                        // Degenerate: only 1 predecessor — mix with itself
                        let a = signals.get(predecessors.first().unwrap_or(&idx)).cloned().unwrap_or_else(|| vec![0.0f32; n]);
                        (a.clone(), a)
                    };
                    sig_a.iter().zip(sig_b.iter()).map(|(&a, &b)| {
                        a * (1.0 - amount) + b * amount
                    }).collect()
                }
                SfgNode::Add { .. } => {
                    // Add: sample-by-sample sum of two predecessor signals.
                    let (sig_a, sig_b) = if predecessors.len() >= 2 {
                        let a = signals.get(&predecessors[0]).cloned().unwrap_or_else(|| vec![0.0f32; n]);
                        let b = signals.get(&predecessors[1]).cloned().unwrap_or_else(|| vec![0.0f32; n]);
                        (a, b)
                    } else {
                        let a = signals.get(predecessors.first().unwrap_or(&idx)).cloned().unwrap_or_else(|| vec![0.0f32; n]);
                        (a.clone(), a)
                    };
                    sig_a.iter().zip(sig_b.iter()).map(|(&a, &b)| a + b).collect()
                }
                SfgNode::Multiply { modulator_param, .. } => {
                    // Multiply: signal * param_value or signal * modulator_signal.
                    if let Some(param_name) = modulator_param {
                        // Parameter-driven: single predecessor signal * param value
                        let mod_val = self.param(param_name, 1.0);
                        let sig = signals.get(predecessors.first().unwrap_or(&idx)).cloned().unwrap_or_else(|| vec![0.0f32; n]);
                        sig.iter().map(|&s| s * mod_val).collect()
                    } else {
                        // Signal-bus modulator: two predecessors
                        let (sig, modsig) = if predecessors.len() >= 2 {
                            let s = signals.get(&predecessors[0]).cloned().unwrap_or_else(|| vec![0.0f32; n]);
                            let m = signals.get(&predecessors[1]).cloned().unwrap_or_else(|| vec![0.0f32; n]);
                            (s, m)
                        } else {
                            let s = signals.get(predecessors.first().unwrap_or(&idx)).cloned().unwrap_or_else(|| vec![0.0f32; n]);
                            (s.clone(), s)
                        };
                        sig.iter().zip(modsig.iter()).map(|(&s, &m)| s * m).collect()
                    }
                }
                _ => self.process_node(node, &input_signal, n),
            };

            if let SfgNode::Output { .. } = node {
                output_idx = Some(idx);
            }

            signals.insert(idx, node_output);
        }

        // Return the Output node's signal
        if let Some(idx) = output_idx {
            signals.remove(&idx).unwrap_or_else(|| vec![0.0f32; n])
        } else {
            // Fallback: no Output node found — return last node's signal (backward compat)
            // This shouldn't happen in validated graphs but provides a safe fallback.
            eprintln!(
                "SfgInterpreter::simulate: no Output node found in graph. \
                 Returning last scheduled node's signal."
            );
            schedule
                .last()
                .and_then(|idx| signals.remove(idx))
                .unwrap_or_else(|| vec![0.0f32; n])
        }
    }

    /// Sample-major simulation loop for graphs containing Feedback nodes.
    ///
    /// Outer loop = sample index i (0..n).
    /// Inner loop = nodes in topological order.
    ///
    /// After all nodes process sample i, feedback state is updated:
    /// for each Feedback node, its feedback predecessor's output at sample i
    /// is stored as the next sample's Feedback node input (1-sample delay).
    ///
    /// This satisfies ROUTE-05: feedback routing with compiler-enforced 1-sample delay.
    fn simulate_with_feedback(&self, graph: &SfgGraph, input: &[f32], schedule: &[NodeIndex]) -> Vec<f32> {
        let n = input.len();

        // Per-node per-sample output: HashMap<NodeIndex, f32> — only current sample.
        // We accumulate the output node's samples into a Vec<f32>.
        let mut current_sample: HashMap<NodeIndex, f32> = HashMap::new();
        for &idx in schedule {
            current_sample.insert(idx, 0.0f32);
        }

        // Feedback state: HashMap<NodeIndex, f32> for the Feedback node's stored prev value.
        // Key = Feedback NodeIndex, value = the stored previous sample.
        // Initialized to 0.0 (silence before first sample — no history).
        let mut fb_state: HashMap<NodeIndex, f32> = HashMap::new();
        for &idx in schedule {
            if matches!(graph.node_data(idx), Some(SfgNode::Feedback(_))) {
                fb_state.insert(idx, 0.0f32);
            }
        }

        // DC blocker state: HashMap<NodeIndex, (x1, y1)> for each DcBlocker node.
        // Initialized to (0.0, 0.0) — no history before first sample.
        let dc_coeff = 1.0 - (2.0 * std::f32::consts::PI * 5.0 / SAMPLE_RATE_F32);
        let mut dc_state: HashMap<NodeIndex, (f32, f32)> = HashMap::new();
        for &idx in schedule {
            if matches!(graph.node_data(idx), Some(SfgNode::DcBlocker { .. })) {
                dc_state.insert(idx, (0.0f32, 0.0f32));
            }
        }

        // Stateful DSP units (filter, oscillator, envelope, delay) need persistent state
        // across samples. Build them once here before the sample loop.
        let mut dsp_units: HashMap<NodeIndex, Box<dyn AudioUnit>> = HashMap::new();
        let mut delay_bufs: HashMap<NodeIndex, (DelayBuffer, f32)> = HashMap::new(); // (buf, feedback_amount)

        for &idx in schedule {
            let node = match graph.node_data(idx) {
                Some(n) => n,
                None => continue,
            };
            match node {
                SfgNode::Filter(f) => {
                    let freq = self.param(&f.freq_param, 1000.0);
                    let q = f.q_literal.unwrap_or_else(|| {
                        f.q_param.as_deref().map(|qp| self.param(qp, 0.7)).unwrap_or(0.7)
                    });
                    let mut unit: Box<dyn AudioUnit> = match f.mode {
                        FilterMode::Lp => Box::new(lowpass_hz(freq, q)),
                        FilterMode::Hp => Box::new(highpass_hz(freq, q)),
                        FilterMode::Bp => Box::new(bandpass_hz(freq, q)),
                        FilterMode::Notch => Box::new(notch_hz(freq, q)),
                    };
                    unit.reset();
                    unit.set_sample_rate(SAMPLE_RATE);
                    dsp_units.insert(idx, unit);
                }
                SfgNode::Oscillator(o) => {
                    let freq = self.param(&o.freq_param, 440.0);
                    let mut unit: Box<dyn AudioUnit> = match o.waveform {
                        Waveform::Sine => Box::new(sine_hz(freq)),
                        Waveform::Saw => Box::new(saw_hz(freq)),
                        Waveform::Square => Box::new(square_hz(freq)),
                        Waveform::Triangle => Box::new(triangle_hz(freq)),
                    };
                    unit.reset();
                    unit.set_sample_rate(SAMPLE_RATE);
                    dsp_units.insert(idx, unit);
                }
                SfgNode::Envelope(e) => {
                    let attack_ms = self.param(&e.attack_param, 10.0);
                    let decay_ms = self.param(&e.decay_param, 100.0);
                    let sustain = self.param(&e.sustain_param, 0.7);
                    let release_ms = self.param(&e.release_param, 200.0);
                    let mut unit: Box<dyn AudioUnit> = Box::new(adsr_live(
                        attack_ms / 1000.0,
                        decay_ms / 1000.0,
                        sustain,
                        release_ms / 1000.0,
                    ));
                    unit.reset();
                    unit.set_sample_rate(SAMPLE_RATE);
                    dsp_units.insert(idx, unit);
                }
                SfgNode::Delay(d) => {
                    let time_ms = self.param(&d.time_param, 100.0);
                    let feedback_val = self.param(&d.feedback_param, 0.5).min(0.99);
                    let delay_samples = (time_ms / 1000.0 * SAMPLE_RATE_F32).round() as usize;
                    let buf_size = std::cmp::max(delay_samples, 1) + 1;
                    delay_bufs.insert(idx, (DelayBuffer::new(buf_size), feedback_val));
                }
                SfgNode::Lfo(lfo) => {
                    let rate = self.param(&lfo.rate_param, 5.0).min(100.0);
                    let mut unit: Box<dyn AudioUnit> = match lfo.waveform {
                        Waveform::Sine => Box::new(sine_hz(rate)),
                        Waveform::Saw => Box::new(saw_hz(rate)),
                        Waveform::Square => Box::new(square_hz(rate)),
                        Waveform::Triangle => Box::new(triangle_hz(rate)),
                    };
                    unit.reset();
                    unit.set_sample_rate(SAMPLE_RATE);
                    dsp_units.insert(idx, unit);
                }
                SfgNode::Noise(noise) => {
                    let mut unit: Box<dyn AudioUnit> = match noise.noise_type {
                        NoiseType::White => Box::new(white()),
                        NoiseType::Pink => Box::new(pink()),
                    };
                    unit.reset();
                    unit.set_sample_rate(SAMPLE_RATE);
                    dsp_units.insert(idx, unit);
                }
                _ => {}
            }
        }

        let mut output_idx: Option<NodeIndex> = None;
        let mut output_signal = vec![0.0f32; n];

        // Sample-major loop: for each sample i, process all nodes in topological order.
        for i in 0..n {
            let input_sample = input[i];

            for &idx in schedule {
                let node = match graph.node_data(idx) {
                    Some(nd) => nd,
                    None => continue,
                };

                // Gather input: for feedback-aware routing, we use current_sample.
                // Signal predecessors provide their current-sample output.
                // Feedback nodes use fb_state (prev-cycle value).
                let predecessors = graph.predecessors(idx);

                let sample_in = if predecessors.is_empty() {
                    input_sample
                } else {
                    // Sum Signal-edge predecessor outputs for this sample
                    predecessors.iter()
                        .filter_map(|pred_idx| current_sample.get(pred_idx).copied())
                        .sum::<f32>()
                };

                let out_sample = match node {
                    SfgNode::Input { .. } => input_sample,

                    SfgNode::Output { .. } => {
                        output_idx = Some(idx);
                        sample_in
                    }

                    SfgNode::Gain(g) => {
                        let gain_val = self.gain_override.unwrap_or_else(|| self.param(&g.param_name, 1.0));
                        sample_in * gain_val
                    }

                    SfgNode::Filter(_) => {
                        if let Some(unit) = dsp_units.get_mut(&idx) {
                            let mut out_buf = [0.0f32; 1];
                            unit.tick(&[sample_in], &mut out_buf);
                            out_buf[0]
                        } else { sample_in }
                    }

                    SfgNode::Delay(_) => {
                        if let Some((buf, feedback_val)) = delay_bufs.get_mut(&idx) {
                            // Get delay_samples from param — compute from current param setting
                            let delay_param = match node {
                                SfgNode::Delay(d) => {
                                    let t = self.param(&d.time_param, 100.0);
                                    (t / 1000.0 * SAMPLE_RATE_F32).round() as usize
                                }
                                _ => 1,
                            };
                            let delayed = buf.read(delay_param);
                            buf.write(sample_in + delayed * *feedback_val);
                            delayed
                        } else { 0.0 }
                    }

                    SfgNode::Oscillator(_) => {
                        if let Some(unit) = dsp_units.get_mut(&idx) {
                            let mut out_buf = [0.0f32; 1];
                            unit.tick(&[], &mut out_buf);
                            out_buf[0]
                        } else { 0.0 }
                    }

                    SfgNode::Envelope(_) => {
                        if let Some(unit) = dsp_units.get_mut(&idx) {
                            let gate_on_at = 1usize;
                            let gate_off_at = n / 2;
                            let gate = if i >= gate_on_at && i < gate_off_at { 1.0f32 } else { 0.0f32 };
                            let mut out_buf = [0.0f32; 1];
                            unit.tick(&[gate], &mut out_buf);
                            out_buf[0] * sample_in
                        } else { sample_in }
                    }

                    // LFO node: low-frequency oscillator control signal (DSP-06)
                    SfgNode::Lfo(lfo) => {
                        let depth = self.param(&lfo.depth_param, 1.0);
                        if let Some(unit) = dsp_units.get_mut(&idx) {
                            let mut out_buf = [0.0f32; 1];
                            unit.tick(&[], &mut out_buf);
                            let raw = out_buf[0];
                            1.0 - depth + depth * (raw * 0.5 + 0.5)
                        } else { 1.0 }
                    }

                    // Phase 9: Noise generator — source node in sample-major loop.
                    SfgNode::Noise(_) => {
                        if let Some(unit) = dsp_units.get_mut(&idx) {
                            let mut out_buf = [0.0f32; 1];
                            unit.tick(&[], &mut out_buf);
                            out_buf[0]
                        } else { 0.0 }
                    }

                    // Phase 9: Envelope follower — peak detection in sample-major loop.
                    SfgNode::EnvFollower(ef) => {
                        let attack_ms = self.param(&ef.attack_param, 10.0);
                        let release_ms = self.param(&ef.release_param, 100.0);
                        let attack_coeff = (-1.0_f32 / (attack_ms / 1000.0 * SAMPLE_RATE_F32)).exp();
                        let release_coeff = (-1.0_f32 / (release_ms / 1000.0 * SAMPLE_RATE_F32)).exp();
                        // Use fb_state as persistent level storage (repurpose for ef)
                        let level = fb_state.entry(idx).or_insert(0.0f32);
                        let input_abs = sample_in.abs();
                        let coeff = if input_abs > *level { attack_coeff } else { release_coeff };
                        *level = coeff * *level + (1.0 - coeff) * input_abs;
                        *level
                    }

                    // Phase 9: Allpass filter — Schroeder first-order in sample-major loop.
                    SfgNode::Allpass(ap) => {
                        let g = self.param(&ap.coeff_param, 0.5).clamp(-0.99, 0.99);
                        // State: (x1, y1) stored in dc_state (repurpose)
                        let (x1, y1) = dc_state.entry(idx).or_insert((0.0f32, 0.0f32));
                        let y = -g * sample_in + *x1 + g * *y1;
                        *x1 = sample_in;
                        *y1 = y;
                        y
                    }

                    // Phase 9: Waveshaper — normalized tanh (stateless).
                    SfgNode::Waveshaper(ws) => {
                        let drive = self.param(&ws.drive_param, 1.0).max(0.001);
                        let tanh_drive = drive.tanh().max(1e-6);
                        (sample_in * drive).tanh() / tanh_drive
                    }

                    // Feedback node: read prev-cycle state (1-sample delay)
                    SfgNode::Feedback(_) => {
                        fb_state.get(&idx).copied().unwrap_or(0.0f32)
                    }

                    // DC blocker: y[n] = x[n] - x[n-1] + coeff * y[n-1]
                    SfgNode::DcBlocker { .. } => {
                        if let Some((x1, y1)) = dc_state.get_mut(&idx) {
                            let y = sample_in - *x1 + dc_coeff * *y1;
                            *x1 = sample_in;
                            *y1 = y;
                            y
                        } else { sample_in }
                    }

                    SfgNode::Mix { amount_param, .. } => {
                        let amount = self.param(amount_param, 0.5);
                        let (sig_a, sig_b) = if predecessors.len() >= 2 {
                            let a = current_sample.get(&predecessors[0]).copied().unwrap_or(0.0);
                            let b = current_sample.get(&predecessors[1]).copied().unwrap_or(0.0);
                            (a, b)
                        } else {
                            let a = current_sample.get(predecessors.first().unwrap_or(&idx)).copied().unwrap_or(0.0);
                            (a, a)
                        };
                        sig_a * (1.0 - amount) + sig_b * amount
                    }

                    SfgNode::Add { .. } => {
                        let (sig_a, sig_b) = if predecessors.len() >= 2 {
                            let a = current_sample.get(&predecessors[0]).copied().unwrap_or(0.0);
                            let b = current_sample.get(&predecessors[1]).copied().unwrap_or(0.0);
                            (a, b)
                        } else {
                            let a = current_sample.get(predecessors.first().unwrap_or(&idx)).copied().unwrap_or(0.0);
                            (a, a)
                        };
                        sig_a + sig_b
                    }

                    SfgNode::Multiply { modulator_param, .. } => {
                        if let Some(param_name) = modulator_param {
                            let mod_val = self.param(param_name, 1.0);
                            let sig = current_sample.get(predecessors.first().unwrap_or(&idx)).copied().unwrap_or(0.0);
                            sig * mod_val
                        } else {
                            let (sig, modsig) = if predecessors.len() >= 2 {
                                let s = current_sample.get(&predecessors[0]).copied().unwrap_or(0.0);
                                let m = current_sample.get(&predecessors[1]).copied().unwrap_or(0.0);
                                (s, m)
                            } else {
                                let s = current_sample.get(predecessors.first().unwrap_or(&idx)).copied().unwrap_or(0.0);
                                (s, s)
                            };
                            sig * modsig
                        }
                    }

                    // Phase 9: raw_dsp — pass-through in simulation (can't execute arbitrary Rust).
                    SfgNode::RawDsp { .. } => {
                        sample_in // pass-through: output = input
                    }
                };

                current_sample.insert(idx, out_sample);
            }

            // Record output node's sample for this iteration
            if let Some(out_idx) = output_idx {
                output_signal[i] = current_sample.get(&out_idx).copied().unwrap_or(0.0);
            }

            // Feedback write-back: after all nodes processed for sample i,
            // update each Feedback node's state from its feedback predecessor's output.
            // This is the 1-sample-delay mechanism — next iteration reads this value.
            for &idx in schedule {
                if matches!(graph.node_data(idx), Some(SfgNode::Feedback(_))) {
                    let fb_preds = graph.feedback_predecessors(idx);
                    let new_fb_val = if fb_preds.is_empty() {
                        0.0f32
                    } else {
                        current_sample.get(&fb_preds[0]).copied().unwrap_or(0.0)
                    };
                    fb_state.insert(idx, new_fb_val);
                }
            }
        }

        // If we never found an Output node during the loop, return silence
        if output_idx.is_none() {
            eprintln!(
                "SfgInterpreter::simulate_with_feedback: no Output node found. Returning silence."
            );
        }

        output_signal
    }

    /// Process a single SfgNode on the input signal, returning its output signal.
    ///
    /// Each node variant maps to a fundsp AudioUnit or custom struct:
    /// - Input: pass-through (returns input unchanged)
    /// - Gain: fundsp mul(gain_value)
    /// - Filter: fundsp lowpass_hz / highpass_hz / bandpass_hz / notch_hz
    /// - Delay: custom DelayBuffer ring buffer
    /// - Oscillator: fundsp sine_hz / saw_hz / square_hz / triangle_hz
    /// - Envelope: fundsp adsr_live with gate signal
    /// - Output: pass-through (signal flows to caller)
    fn process_node(&self, node: &SfgNode, input_signal: &[f32], n: usize) -> Vec<f32> {
        match node {
            SfgNode::Input { .. } => {
                // Pass-through: the input sample becomes the signal for downstream nodes
                input_signal.to_vec()
            }

            SfgNode::Gain(g) => {
                // Gain: multiply input by gain_value from param override or 1.0 (unity)
                let gain_value = self.gain_override
                    .unwrap_or_else(|| self.param(&g.param_name, 1.0));
                let mut unit: Box<dyn AudioUnit> = Box::new(mul(gain_value));
                unit.reset();
                unit.set_sample_rate(SAMPLE_RATE);
                let mut output = Vec::with_capacity(n);
                for &sample in input_signal {
                    let mut out_buf = [0.0f32; 1];
                    unit.tick(&[sample], &mut out_buf);
                    output.push(out_buf[0]);
                }
                output
            }

            SfgNode::Filter(f) => {
                let freq = self.param(&f.freq_param, 1000.0);
                let q = f.q_literal
                    .unwrap_or_else(|| {
                        f.q_param.as_deref()
                            .map(|qp| self.param(qp, 0.7))
                            .unwrap_or(0.7)
                    });

                // Build fundsp filter unit based on mode
                let mut unit: Box<dyn AudioUnit> = match f.mode {
                    FilterMode::Lp => Box::new(lowpass_hz(freq, q)),
                    FilterMode::Hp => Box::new(highpass_hz(freq, q)),
                    FilterMode::Bp => Box::new(bandpass_hz(freq, q)),
                    FilterMode::Notch => Box::new(notch_hz(freq, q)),
                };
                unit.reset();
                unit.set_sample_rate(SAMPLE_RATE);

                let mut output = Vec::with_capacity(n);
                for &sample in input_signal {
                    let mut out_buf = [0.0f32; 1];
                    unit.tick(&[sample], &mut out_buf);
                    output.push(out_buf[0]);
                }
                output
            }

            SfgNode::Delay(d) => {
                // Delay: ring buffer with feedback capped at 0.99
                let time_ms = self.param(&d.time_param, 100.0);
                let feedback = self.param(&d.feedback_param, 0.5).min(0.99);
                // delay_samples: time_ms → samples at 44100Hz
                let delay_samples = (time_ms / 1000.0 * SAMPLE_RATE_F32).round() as usize;
                let buf_size = std::cmp::max(delay_samples, 1) + 1;

                let mut delay_buf = DelayBuffer::new(buf_size);

                let mut output = Vec::with_capacity(n);
                for &sample in input_signal {
                    let delayed = delay_buf.read(delay_samples);
                    delay_buf.write(sample + delayed * feedback);
                    output.push(delayed);
                }
                output
            }

            SfgNode::Oscillator(o) => {
                // Oscillator: fundsp oscillator unit, zero-input, one-output
                // The input_signal is ignored — oscillator is a source node
                let freq = self.param(&o.freq_param, 440.0);

                let mut unit: Box<dyn AudioUnit> = match o.waveform {
                    Waveform::Sine => Box::new(sine_hz(freq)),
                    Waveform::Saw => Box::new(saw_hz(freq)),
                    Waveform::Square => Box::new(square_hz(freq)),
                    Waveform::Triangle => Box::new(triangle_hz(freq)),
                };
                unit.reset();
                unit.set_sample_rate(SAMPLE_RATE);

                let mut output = Vec::with_capacity(n);
                for _ in 0..n {
                    let mut out_buf = [0.0f32; 1];
                    // Oscillator is zero-input (constant freq drives it internally)
                    unit.tick(&[], &mut out_buf);
                    output.push(out_buf[0]);
                }
                output
            }

            SfgNode::Envelope(e) => {
                // ADSR envelope: adsr_live(attack_s, decay_s, sustain, release_s)
                // Gate: 1.0 for first half of samples, 0.0 for second half
                let attack_ms = self.param(&e.attack_param, 10.0);
                let decay_ms = self.param(&e.decay_param, 100.0);
                let sustain = self.param(&e.sustain_param, 0.7);
                let release_ms = self.param(&e.release_param, 200.0);

                let attack_s = attack_ms / 1000.0;
                let decay_s = decay_ms / 1000.0;
                let release_s = release_ms / 1000.0;

                // Box as AudioUnit to use the slice-based tick(&[f32], &mut [f32]) API
                let mut unit: Box<dyn AudioUnit> = Box::new(adsr_live(attack_s, decay_s, sustain, release_s));
                unit.reset();
                unit.set_sample_rate(SAMPLE_RATE);

                // adsr_live gate protocol:
                //   - Send gate=0 for the first sample to initialize release_start to time=0
                //   - Send gate=1 for the attack phase (first half of remaining samples)
                //   - Send gate=0 for the release phase (second half)
                //
                // Without the initial gate=0, adsr_live never begins (attack condition requires
                // release_start >= 0, which only gets set when gate=0 is received).
                let gate_on_at = 1; // start attack after first gate=0 sample
                let gate_off_at = n / 2;
                let mut output = Vec::with_capacity(n);
                for i in 0..n {
                    let gate = if i >= gate_on_at && i < gate_off_at { 1.0f32 } else { 0.0f32 };
                    let mut out_buf = [0.0f32; 1];
                    unit.tick(&[gate], &mut out_buf);
                    output.push(out_buf[0]);
                }
                output
            }

            // Phase 9: LFO — low-frequency oscillator, control signal output.
            // Rate clamped to 100 Hz. Output is unipolar: 1-depth..1+depth*(raw*0.5+0.5)
            // matching codegen output scaling for tremolo-style modulation.
            SfgNode::Lfo(lfo) => {
                let rate = self.param(&lfo.rate_param, 5.0).min(100.0);
                let depth = self.param(&lfo.depth_param, 1.0);

                let mut unit: Box<dyn AudioUnit> = match lfo.waveform {
                    Waveform::Sine => Box::new(sine_hz(rate)),
                    Waveform::Saw => Box::new(saw_hz(rate)),
                    Waveform::Square => Box::new(square_hz(rate)),
                    Waveform::Triangle => Box::new(triangle_hz(rate)),
                };
                unit.reset();
                unit.set_sample_rate(SAMPLE_RATE);

                let mut output = Vec::with_capacity(n);
                for _ in 0..n {
                    let mut out_buf = [0.0f32; 1];
                    unit.tick(&[], &mut out_buf);
                    // Scale bipolar (-1..1) to unipolar modulation signal matching codegen
                    let raw = out_buf[0];
                    let scaled = 1.0 - depth + depth * (raw * 0.5 + 0.5);
                    output.push(scaled);
                }
                output
            }

            // Phase 9: Noise generator — source node (DSP-11).
            // Uses fundsp white() or pink() AudioUnit.
            SfgNode::Noise(noise) => {
                let mut unit: Box<dyn AudioUnit> = match noise.noise_type {
                    NoiseType::White => Box::new(white()),
                    NoiseType::Pink => Box::new(pink()),
                };
                unit.reset();
                unit.set_sample_rate(SAMPLE_RATE);

                let mut output = Vec::with_capacity(n);
                for _ in 0..n {
                    let mut out_buf = [0.0f32; 1];
                    unit.tick(&[], &mut out_buf);
                    output.push(out_buf[0]);
                }
                output
            }

            // Phase 9: Envelope follower — peak detection (DSP-07).
            // Hand-rolled peak detector matching codegen: attack/release coefficients.
            SfgNode::EnvFollower(ef) => {
                let attack_ms = self.param(&ef.attack_param, 10.0);
                let release_ms = self.param(&ef.release_param, 100.0);
                let attack_coeff = (-1.0_f32 / (attack_ms / 1000.0 * SAMPLE_RATE_F32)).exp();
                let release_coeff = (-1.0_f32 / (release_ms / 1000.0 * SAMPLE_RATE_F32)).exp();
                let mut level = 0.0f32;
                input_signal.iter().map(|&x| {
                    let input_abs = x.abs();
                    let coeff = if input_abs > level { attack_coeff } else { release_coeff };
                    level = coeff * level + (1.0 - coeff) * input_abs;
                    level
                }).collect()
            }

            // Phase 9: Allpass filter — Schroeder first-order (DSP-08).
            SfgNode::Allpass(ap) => {
                let g = self.param(&ap.coeff_param, 0.5).clamp(-0.99, 0.99);
                let mut x1 = 0.0f32;
                let mut y1 = 0.0f32;
                input_signal.iter().map(|&x| {
                    let y = -g * x + x1 + g * y1;
                    x1 = x;
                    y1 = y;
                    y
                }).collect()
            }

            // Phase 9: Waveshaper — normalized tanh soft-clip (DSP-09).
            SfgNode::Waveshaper(ws) => {
                let drive = self.param(&ws.drive_param, 1.0).max(0.001);
                let tanh_drive = drive.tanh().max(1e-6);
                input_signal.iter().map(|&x| {
                    (x * drive).tanh() / tanh_drive
                }).collect()
            }

            SfgNode::Output { .. } => {
                // Pass-through: signal flows from the predecessor node to caller
                input_signal.to_vec()
            }

            // Phase 7 signal math nodes (Mix, Add, Multiply) are handled in simulate()
            // before process_node() is called — they need access to individual predecessor
            // signals from the signals map, which is not available here.
            // This arm is unreachable in normal execution.
            SfgNode::Mix { .. } | SfgNode::Add { .. } | SfgNode::Multiply { .. } => {
                // Fallback: should not be reached — simulate() handles these directly.
                // Return pass-through to avoid panicking on unexpected call.
                input_signal.to_vec()
            }

            // Phase 8: Feedback and DcBlocker — handled in simulate_with_feedback() sample loop.
            // process_node() is only called from simulate_node_major() which only runs on
            // graphs WITHOUT Feedback nodes. These arms are unreachable in normal execution.
            SfgNode::Feedback(_) => {
                // Fallback: return zeros. Should not be reached — feedback graphs use sample-major loop.
                vec![0.0f32; n]
            }
            SfgNode::DcBlocker { .. } => {
                // DcBlocker in non-feedback graph: apply IIR inline.
                // y[n] = x[n] - x[n-1] + coeff * y[n-1]
                let dc_coeff = 1.0 - (2.0 * std::f32::consts::PI * 5.0 / SAMPLE_RATE_F32);
                let mut x1 = 0.0f32;
                let mut y1 = 0.0f32;
                input_signal.iter().map(|&x| {
                    let y = x - x1 + dc_coeff * y1;
                    x1 = x;
                    y1 = y;
                    y
                }).collect()
            }

            // Phase 9: raw_dsp — pass-through in simulation (SAFE-01).
            // Can't execute arbitrary Rust code in the simulator.
            SfgNode::RawDsp { .. } => {
                input_signal.to_vec()
            }
        }
    }
}

impl Default for SfgInterpreter {
    fn default() -> Self {
        Self::new()
    }
}
