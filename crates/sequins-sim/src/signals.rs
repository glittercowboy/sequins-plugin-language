// signals.rs — Test signal generators for DSP simulation.
//
// Provides impulse() and silence() as the two fundamental test signals
// used by sequins test. Both are fixed-length buffers of f32 samples.
//
// impulse(n): [1.0, 0.0, 0.0, ...] — single-sample spike, then silence.
//             Used to measure gain transfer function.
// silence(n): [0.0, 0.0, 0.0, ...] — all zeros.
//             Used to verify DSP nodes produce no output from silence.

/// Generate an impulse signal of length `n_samples`.
///
/// The impulse is a single sample of 1.0 followed by zeros.
/// This is the fundamental test signal for measuring a system's
/// gain transfer function: output[0] for unity gain should be 1.0.
pub fn impulse(n_samples: usize) -> Vec<f32> {
    let mut signal = vec![0.0f32; n_samples];
    if n_samples > 0 {
        signal[0] = 1.0;
    }
    signal
}

/// Generate a silence signal of length `n_samples`.
///
/// All samples are 0.0. Used to verify that a DSP node produces
/// no output when given silence as input (no self-oscillation).
pub fn silence(n_samples: usize) -> Vec<f32> {
    vec![0.0f32; n_samples]
}
