# Plan 09-01 Summary

## Requirements Satisfied

- **TOOL-07**: Static latency declaration — `latency: N` in plugin block emits `_context.set_latency_samples(N)` in initialize(). Already implemented in prior work; verified working.
- **DSP-06**: LFO primitive — `lfo sine(rate: param, depth: param)` as a control signal source with rate clamped to 100 Hz.

## Changes Made

### Bug Fix
- `crates/sequins-ir/src/lower.rs`: Added missing `LfoNode` import to the `use crate::node::{...}` statement (compilation error from incomplete prior work).

### LFO Codegen (`crates/sequins-codegen/src/emit.rs`)
- **State fields**: Added `n{pos}_lfo_phase: f32` phase accumulator for LFO nodes (0.0..1.0 range).
- **Process body**: Phase accumulator pattern with waveform expression (Sine/Saw/Square/Triangle), rate clamped to 100 Hz via `.min(100.0f32)`, unipolar output scaling: `1.0 - depth + depth * (raw * 0.5 + 0.5)`.

### LFO Validation (`crates/sequins-ir/src/validate.rs`)
- Added `SfgNode::Lfo(_) => SignalType::Control` to `node_signal_type()` — LFO correctly classified as a control signal (TYPE-01). Direct routing to output produces E0420.

### LFO Simulation (`crates/sequins-sim/src/interpreter.rs`)
- **process_node()**: Added LFO arm using fundsp oscillator with rate clamp and unipolar scaling matching codegen output.
- **simulate_with_feedback()**: Added LFO DSP unit initialization and per-sample processing arm for feedback-mode graphs.

### Test Fixture
- `tests/fixtures/lfo_tremolo.sqns`: LFO tremolo plugin using `let lfo_signal = lfo sine(rate: rate, depth: depth)` with `multiply(dry, lfo_signal)` pattern.

### Snapshot Test
- `crates/sequins-codegen/tests/snapshots.rs`: Added `test_lfo_tremolo_fixture_codegen()` — verifies LFO phase accumulator, rate clamp, depth scaling, and no Mutex in generated code.
- `crates/sequins-codegen/tests/snapshots/snapshots__lfo_tremolo_codegen.snap`: Accepted snapshot of full LFO tremolo plugin codegen output.

## Test Results

197 tests pass (196 existing + 1 new LFO codegen test). No regressions.

## Duration

~15 minutes
