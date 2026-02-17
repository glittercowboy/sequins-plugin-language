# Requirements: Sequins v1.1

**Defined:** 2026-02-17
**Core Value:** A music producer with no coding knowledge can direct Claude to build a professional, sellable audio plugin using Sequins — and the result is correct, performant, and production-ready on the first try.

## v1.1 Requirements

Requirements for Ship-Ready Language milestone. Each maps to roadmap phases.

### Routing

- [ ] **ROUTE-01**: Plugin can split a signal into parallel paths and merge them back (`split`/`merge` syntax)
- [ ] **ROUTE-02**: Plugin can mix two signals with a crossfade parameter (`mix(dry, wet, amount)`)
- [ ] **ROUTE-03**: Plugin can add and multiply signals (`add(a, b)`, `multiply(signal, mod)`)
- [ ] **ROUTE-04**: Dry/wet mix parameter at 0% produces fully dry signal (no processing), at 100% produces fully wet signal
- [ ] **ROUTE-05**: Plugin can route signal through a feedback path with compiler-enforced 1-sample delay
- [ ] **ROUTE-06**: Feedback path without a delay produces a compile error (prevents algebraic loops)

### DSP Primitives

- [ ] **DSP-06**: Built-in LFO with selectable waveform (sine, triangle, square, sawtooth), rate, and depth parameters
- [ ] **DSP-07**: Built-in envelope follower with configurable attack and release (output: 0.0–1.0 amplitude)
- [ ] **DSP-08**: Built-in allpass filter primitive (coefficient parameter) for phaser/reverb building blocks
- [ ] **DSP-09**: Built-in waveshaper with drive parameter and tanh soft-clip curve for distortion/saturation
- [ ] **DSP-10**: Built-in DC blocker (automatic coefficient derived from sample rate)
- [ ] **DSP-11**: Built-in noise generator (white and pink noise types)

### Type System

- [ ] **TYPE-01**: LFO and envelope follower outputs are typed as control signals, distinct from audio signals
- [ ] **TYPE-02**: Routing a control signal directly to audio output produces a compile error with a fix hint

### Compiler Intelligence

- [ ] **COMP-01**: Compiler auto-inserts DC blocker after waveshaper and feedback paths when not explicitly present, with a warning

### Language

- [ ] **LANG-09**: A plugin can use multiple instances of the same DSP primitive in one process block without collision

### Safety & Escape Hatch

- [ ] **SAFE-01**: `raw_dsp {}` block allows inline Rust code as an opaque node in the signal graph
- [ ] **SAFE-02**: RT-safety violations (allocation, locks) detected during `sequins test` with stack traces
- [ ] **SAFE-03**: `raw_dsp {}` blocks display a compiler warning that RT-safety is the author's responsibility

### Plugin Formats

- [ ] **FMT-01**: `sequins build` produces CLAP format output alongside VST3
- [ ] **FMT-02**: `sequins build --au` produces AUv2 format output that loads in Logic Pro
- [ ] **FMT-03**: CLAP plugin ID is deterministically derived from plugin name and documented as permanent

### Toolchain

- [ ] **TOOL-07**: `latency: N` declaration in plugin block reports latency to the DAW (static only)

### Quality & Proof of Concept

- [ ] **QUAL-01**: Existing v1.0 `.sqns` fixtures (gain.sqns, osc_adsr.sqns) produce byte-identical output after all v1.1 changes
- [ ] **POC-02**: One complete reference plugin exercising parallel routing, feedback, and at least two new v1.1 primitives, validated in a DAW

## v1.2 Requirements

Deferred to next minor release. Tracked but not in current roadmap.

### Modulation Enhancements

- **MOD-01**: LFO tempo sync — musical rate values (1/4, 1/8 note) synced to host BPM
- **MOD-02**: Expanded waveshaper curves — soft/medium/hard/asymmetric, user-defined via `raw_dsp {}`

### Compiler Intelligence

- **COMP-02**: Auto DC-blocker insertion refinement — smarter detection patterns, suppression when author handles it explicitly

## Out of Scope

Explicitly excluded. Documented to prevent scope creep.

| Feature | Reason |
|---------|--------|
| Full modulation routing system (CV matrix) | Doubles the language scope — requires a second signal graph. v2.0 |
| Sidechain / multi-bus support | Requires bus declaration syntax and multi-buffer codegen. v2.0 |
| Mid-side processing | Requires channel-aware routing. v2.0 |
| Compile-time RT-safety enforcement | Requires Rust RFC #3766 (not yet stable). Runtime via RTSan is sufficient for v1.1 |
| MIDI instrument support | Polyphony, note events, voice management — complete subsystem. v2.0 |
| Declarative GUI system | Separate domain (layout, rendering). Use nih-plug auto-generated UI |
| Windows / Linux targets | macOS first. Cross-platform later |
| LSP / IDE integration | CLI-only for now |
| AAX (Pro Tools) format | Avid SDK complexity, commercial license required |
| Hot-reload / live coding | Fast recompile is sufficient |
| Dynamic latency changes | Known CLAP wrapper crash bug (nih-plug issue #177). Static only for v1.1 |
| LFO rates > 100 Hz | Aliasing risk at audio rate. Clamp in codegen, document limitation |
| Arbitrary feedback (no delay) | Digital feedback without 1-sample delay = algebraic loop / undefined behavior |
| Stereo-independent processing | Requires per-channel routing graph. v2.0 |

## Traceability

Which phases cover which requirements. Updated during roadmap creation.

| Requirement | Phase | Status |
|-------------|-------|--------|
| QUAL-01 | Phase 6 | Pending |
| ROUTE-01 | Phase 7 | Pending |
| ROUTE-02 | Phase 7 | Pending |
| ROUTE-03 | Phase 7 | Pending |
| ROUTE-04 | Phase 7 | Pending |
| FMT-01 | Phase 7 | Pending |
| FMT-03 | Phase 7 | Pending |
| LANG-09 | Phase 7 | Pending |
| TYPE-01 | Phase 7 | Pending |
| TYPE-02 | Phase 7 | Pending |
| ROUTE-05 | Phase 8 | Pending |
| ROUTE-06 | Phase 8 | Pending |
| COMP-01 | Phase 8 | Pending |
| DSP-06 | Phase 9 | Pending |
| DSP-07 | Phase 9 | Pending |
| DSP-08 | Phase 9 | Pending |
| DSP-09 | Phase 9 | Pending |
| DSP-10 | Phase 9 | Pending |
| DSP-11 | Phase 9 | Pending |
| SAFE-01 | Phase 9 | Pending |
| SAFE-02 | Phase 9 | Pending |
| SAFE-03 | Phase 9 | Pending |
| FMT-02 | Phase 9 | Pending |
| TOOL-07 | Phase 9 | Pending |
| POC-02 | Phase 10 | Pending |

**Coverage:**
- v1.1 requirements: 25 total
- Mapped to phases: 25
- Unmapped: 0 ✓

---
*Requirements defined: 2026-02-17*
*Last updated: 2026-02-17 after roadmap creation*
