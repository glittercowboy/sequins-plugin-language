# Feature Research

**Domain:** AI-native audio programming language — v1.1 Ship-Ready Language milestone
**Researched:** 2026-02-17
**Confidence:** HIGH (DSP primitives and routing patterns from DSPRelated, CCRMA, official Faust docs); MEDIUM (AU/CLAP format coverage from official sources + community confirmation); HIGH (RT-safety mechanisms from LLVM RTSan docs and Rust RFC)

---

## Context: What v1.1 Must Unlock

v1.0 proved linear effects work: `input -> filter -> gain -> output` compiles to a real VST3.
v1.1's job is to expand the expression surface so the full range of standard audio effects can be built — chorus, compressor, reverb, phaser, distortion, gates, limiters, noise-based textures, and more.

Every v1.1 feature exists to unblock a category of effect that v1.0 cannot express.

### Feature Categories

The v1.1 scope splits into five categories:

| Category | What It Unlocks |
|----------|----------------|
| **Routing** | Parallel paths, feedback loops, signal math — unlocks dry/wet, reverb, chorus |
| **DSP Primitives** | LFO, envelope follower, allpass, waveshaper, DC blocker, noise — unlocks modulation effects, compressors, distortion, phaser, reverb |
| **Plugin Formats** | AU + CLAP output — triples DAW coverage |
| **Safety** | RT-safety compile enforcement, `raw_dsp {}` escape hatch — fulfills two-layer architecture promise |
| **Toolchain** | Latency declaration — enables lookahead effects |

---

## Feature Landscape

### Table Stakes (Users Expect These)

Features that producers and AI authors expect. Missing these = the language cannot express standard effects.

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| **Parallel signal paths** (split/merge) | Every plugin with a dry/wet knob requires parallel routing — one path processes, one stays dry. Chorus, reverb, all modulation effects need this. Without it the v1.0 dry/wet bug cannot be fixed. | MEDIUM | Faust models this with `<:` (split) and `:>` (merge/sum). Sequins needs declarative keywords: `split` and `merge`. Split duplicates the signal; merge sums. The IR already uses petgraph DAG — this is adding fan-out and fan-in node types. |
| **True dry/wet mix** | Producers universally expect 0% = fully dry (original signal unaffected), 100% = fully wet (only processed). The current v1.0 behavior where 0% = muted is a known bug. | LOW | Requires parallel routing first. Once split/merge exists, dry/wet is a parallel path with a crossfade at merge. No new language syntax — it's a fixable codegen pattern for the existing `mix` parameter. |
| **Multi-waveform LFO** | LFO is the universal modulation source. Every modulation effect — tremolo, vibrato, auto-wah, phaser sweeps, chorus pitch variation — is an LFO connected to a parameter. Producers expect: sine, triangle, square, sawtooth at minimum. | MEDIUM | Rate and depth are the core parameters. Waveform select is a third (enum). Sequins DSL: `lfo(waveform: sine, rate: 2.0, depth: 0.5)`. Output is a control signal (not audio) that feeds into parameter modulation. |
| **Feedback mechanism** | Delay with feedback, reverb, comb filters, and flangers all require the output to feed back into the input. Without feedback, only memoryless effects are expressible. | HIGH | The hardest routing feature. All feedback loops in digital audio require at minimum a 1-sample delay (Faust enforces this via the `~` operator with implicit 1-sample delay). The SFG IR cycle detection must be modified: feedback edges are allowed ONLY when they include an explicit delay node. The compiler must enforce this. Sequins DSL: `feedback(node, gain: 0.5)` wraps a node with its own delay line. |
| **Signal math operations** | `mix(a, b, 0.5)` to blend signals, `add(a, b)` for summing parallel paths, `multiply(signal, lfo_output)` for amplitude modulation. These are the connective tissue of complex signal graphs. | LOW | These are utility nodes with no state. Codegen is trivial. The main design decision is syntax: treat as function-call primitives or as operators (`+`, `*`)? Recommend function calls for AI clarity: `mix(dry, wet, param_mix)`. |
| **Envelope follower** | The building block of every dynamics processor. An envelope follower tracks the amplitude of a signal over time (with configurable attack and release) and produces a control signal. Required for compressors, gates, auto-wah, and any effect that responds to input dynamics. | MEDIUM | Two parameters: attack_ms and release_ms. Output: amplitude 0.0–1.0. Implementation: exponential moving average (IIR smoothing). The critical design point is that the output is a control signal, not audio — it feeds parameter values, not the audio path directly. |
| **Allpass filter** | The primary building block of phaser effects and reverb algorithms. Allpass passes all frequencies at equal gain but shifts phase differently per frequency. A series of allpass filters sweeping together creates a phaser. Schroeder reverb uses allpass + comb filter combinations. | MEDIUM | First-order or second-order IIR. Parameters: coefficient (controls phase shift frequency). In reverb: coefficient determines reverb density. In phaser: sweep coefficient with LFO. Sequins DSL: `allpass(coefficient: 0.7)`. |
| **Waveshaper (soft clipper / saturator)** | The building block of all distortion and saturation effects. Maps input amplitude through a nonlinear transfer function (tanh, soft clip, tube saturation curves). Essential for any effect with "warmth," "drive," or "grit." | MEDIUM | Core implementation: apply a per-sample transfer function to the signal. The industry-standard curve is `tanh(drive * x)` for soft clipping. Parameters: drive (pre-gain), curve type (soft/medium/hard), output gain. Waveshaping introduces DC offset — must be followed by DC blocker in most cases. |
| **DC blocker** | DC offset in audio causes clicker in speakers, amplifier saturation, and incorrect behavior in dynamics processing. Feedback paths and waveshapers both introduce DC. The DC blocker removes it. It is a table-stakes companion to feedback paths and waveshapers. | LOW | Implementation: single-pole high-pass filter with very low cutoff (~10 Hz). Coefficients: `y[n] = x[n] - x[n-1] + 0.995 * y[n-1]`. Zero parameters needed — it always runs. Sequins DSL: `dc_blocker`. Can be auto-inserted after `waveshaper` and `feedback` in codegen if compiler detects the pattern. |
| **Noise generator** | Used in drum synthesis (white noise for hi-hats and snares), texture layers (pink noise adds presence), test signal generation, and as a synthesis input for subtractive synthesis. Standard primitive in every audio toolkit. | LOW | Two types: white noise (uniform random per sample) and pink noise (filtered white to -3dB/octave roll-off). Parameters: type (white/pink), gain. Rust: `rand::random::<f32>()` for white noise; pink noise requires a 3-pole IIR filter or Voss-McCartney algorithm. Note: `rand` crate must be verified as no-alloc in the audio path. |
| **Latency declaration** | Lookahead effects (limiters, look-ahead compressors, linear-phase EQs) require the DAW to delay all other tracks to stay in sync. The plugin reports its latency in samples. Without this, lookahead effects cause time-alignment problems in a mix. | LOW | In nih-plug, latency is reported through the `ProcessContext`. Sequins DSL: `latency: 256 // samples`. The compiler emits the correct nih-plug call. This is a declaration-only feature — the actual lookahead buffer management is the author's responsibility (or done in `raw_dsp {}`). |
| **AU (Audio Unit) format output** | Logic Pro only loads AU plugins. Logic is the dominant DAW on macOS — the Sequins target platform. Without AU, Sequins plugins are invisible to Logic users. This is blocking for the stated target market. | HIGH | nih-plug does NOT natively support AU. The path is: `sequins build --au` → generate CLAP output → wrap with `clap-wrapper` crate → produces AUv2 bundle. This requires bundling `CLAP_WRAPPER_AUV2_SDK` at build time and generating a correct `Info.auv2.plist`. The complexity is real: build infrastructure more than language changes. |
| **CLAP format output** | CLAP is supported by Bitwig, Reaper, and FL Studio. It has open-source MIT licensing and thread-pool support. nih-plug has native CLAP support via `nih_export_clap!()` macro — this is the easiest of the three new formats. | LOW | nih-plug already generates CLAP from the same plugin struct. Sequins codegen adds `nih_export_clap!()` alongside `nih_export_vst3!()`. The `cargo xtask bundle` command already handles CLAP bundling. This is a code generation change, not an architecture change. |

---

### Differentiators (Competitive Advantage)

Features that set Sequins apart from Faust, Cmajor, and hand-rolled nih-plug for the v1.1 scope.

| Feature | Value Proposition | Complexity | Notes |
|---------|-------------------|------------|-------|
| **Feedback with enforced 1-sample delay** | Every audio language that allows feedback paths must solve the algebraic loop problem (computing current output requires knowing current output). Faust enforces a 1-sample delay implicitly via the `~` operator. Sequins should do the same: `feedback(node, gain)` compiles to a delay-line-wrapped feedback path, never an algebraic loop. Competitors that don't enforce this produce undefined behavior or crashes. | HIGH | This is both a safety feature and a differentiator. The compile-time check that a feedback path contains at least one sample of delay is what separates a reliable tool from a footgun. This must be enforced in the IR layer (petgraph cycle detection + delay node presence check). |
| **RT-safety compile enforcement** | The signal processing path in a plugin must never allocate memory, take locks, or call blocking system functions. If it does, the DAW audio thread glitches or crashes. Currently Sequins reserves RT-safety zones in the AST but does not enforce them. v1.1 should emit a compile error if allocation-capable constructs appear in the signal path. | HIGH | Two approaches: (1) compile-time: type-level constraints on what can appear in the signal graph; (2) runtime: integrate RTSan (`rtsan-standalone-rs` crate) into `sequins test` to catch violations during simulation. Recommend runtime-in-test as the initial implementation — feasible in v1.1. Full compile-time enforcement is a v2 goal. **RTSan is the right tool.** It's available for Rust via the `rtsan-standalone-rs` crate (standalone wrapper around LLVM RTSan). It works on macOS. It catches malloc, free, mutex calls at runtime with stack traces. Add it to `sequins test` first. |
| **`raw_dsp {}` escape hatch** | Some DSP algorithms cannot be expressed in Sequins' declarative model — convolution reverbs, neural network inference, custom lookup tables, SIMD-optimized FFTs. The escape hatch drops to safe Rust with access to the nih-plug process context. This makes Sequins a viable tool for the 10% of plugins that need custom algorithms, not just the 90% that standard primitives cover. | MEDIUM | The escape hatch is an opaque node in the signal graph: it takes N inputs and produces M outputs, but its internal computation is raw Rust code the compiler does not analyze. The boundary is: RT-safety enforcement does not apply inside `raw_dsp {}`. The author is responsible. The compiler should warn when a `raw_dsp {}` block is present: "raw_dsp block detected — RT-safety is author's responsibility inside this block." |
| **Auto DC-blocker insertion** | Waveshaping and feedback paths commonly introduce DC offset that authors forget to handle. Sequins can detect the pattern (waveshaper followed by a mixing node, or feedback path without a DC blocker) and insert a DC blocker automatically with a compiler warning: "DC offset possible after waveshaper — inserting dc_blocker. Add dc_blocker explicitly to suppress this warning." | LOW | Pure analysis pass over the signal graph — no new IR nodes needed. This is a quality-of-life feature that prevents a common "why does my distortion sound wrong at 0% input" bug. No other audio language does this automatically. |
| **Control signal type system** | LFO and envelope follower outputs are control signals — they modulate parameters but should not be routed directly to audio output. A type error when routing an LFO output to `output` directly ("LFO produces a control signal, not audio. Use it as a parameter modifier.") prevents a class of bugs where modulation signals end up in the audio path. | MEDIUM | Requires adding a `ControlSignal` type distinct from `AudioSignal` in the type checker. The `->` operator validates that connected nodes have compatible signal types. This is a type system extension, not just a syntax addition. |

---

### Anti-Features (Commonly Requested, Often Problematic)

| Anti-Feature | Why Requested | Why Problematic | Alternative |
|--------------|---------------|-----------------|-------------|
| **Full modulation routing system (CV matrix)** | Producers want to connect any LFO to any parameter dynamically, like a modular synthesizer's CV matrix | This requires a second complete signal graph running in parallel to the audio graph, with its own scheduling, type system, and expression — effectively doubling the language scope | v1.1 adds LFO and envelope follower as DSP primitives that are statically wired at compile time. Dynamic modulation routing (any mod to any param at runtime) is v2.0. |
| **Arbitrary feedback (no delay requirement)** | Algebraic loops exist in analog circuitry — some authors want to replicate feedback circuits that have no inherent delay | Digital feedback without at least 1 sample of delay creates an algebraic loop — the computation is undefined, producing NaN or requiring an iterative solver (Newton-Raphson), which is not RT-safe | Enforce that all feedback paths include at minimum a 1-sample delay. Document this constraint as a digital limitation. Authors who need analog-style feedback (e.g. Moog filter resonance) implement it via a biquad, which models the feedback internally. |
| **Stereo-independent processing** | Advanced effects want to process left and right channels differently (mid-side processing, Haas effect) | Requires declaring two parallel signal chains, one per channel, which explodes the routing graph and forces the language to understand channel identity | Defer to v2. v1.1 assumes all processing is identical per channel (stereo = process each channel through the same graph). Mid-side requires a matrix transform primitive and channel-aware routing. |
| **Sidechain inputs** | Compressors with external sidechain, vocoders, and ducking effects require a second audio input bus | Multi-bus plugin architecture requires separate bus declarations, separate audio buffers in the process loop, and bus routing in the signal graph — significant scope | v1.1 is single stereo I/O only. Sidechain support is a dedicated milestone requiring bus declaration syntax and multi-buffer codegen. |
| **LFO syncing to host BPM** | Producers want LFO rates in musical values (1/4 note, 1/8 note) synced to project tempo | Requires reading host transport information (BPM, time signature, playhead position) — a new set of host API calls and a new declaration type for tempo-synced rates | The `lfo` primitive takes a rate in Hz for v1.1. Tempo sync requires a `tempo_sync` modifier that the compiler resolves using host transport info. Defer to v1.2 as a modifier to the LFO primitive. |
| **Pink noise via exact Voss-McCartney** | Pink noise requires a multi-pole filter approximation — some request the exact Voss-McCartney random octave algorithm | Voss-McCartney uses multiple random values combined, requires careful state management with multiple counters — complexity exceeds value for a primitive | Implement pink noise with a simple 3-pole IIR filter approximation. The filter approach is indistinguishable in practice and RT-safe. If exact spectral accuracy is required, `raw_dsp {}` is the right tool. |
| **AAX format (Pro Tools)** | Pro Tools users want to use Sequins plugins | AAX requires a commercial license from Avid and a proprietary SDK — it cannot be open-source distributed, and requires Pro Tools-certified signing | Out of scope permanently at the Sequins language level. Authors can use clap-wrapper or other wrapper tools if they need AAX, but Sequins will not generate AAX. |

---

## Feature Dependencies

```
Parallel signal paths (split/merge)
    └──required by──> True dry/wet fix
    └──required by──> Chorus, flangers, reverb (all need wet path + dry path)
    └──required by──> Signal math operations (mix/add/multiply have no meaning without branching)

Feedback mechanism
    └──requires──> Parallel signal paths (feedback is a special case of routing)
    └──requires──> DC blocker (feedback accumulates DC offset)
    └──requires──> At least 1-sample implicit delay (enforced by compiler)
    └──enables──> Delay with feedback, reverb, comb filter, flanger

Multi-waveform LFO
    └──requires──> Control signal type system (LFO output ≠ audio output)
    └──enables──> Tremolo (LFO -> gain), vibrato (LFO -> delay time), phaser (LFO -> allpass coefficient)

Envelope follower
    └──requires──> Control signal type system
    └──enables──> Compressor (envelope follower -> gain), gate (envelope follower -> threshold gate), auto-wah

Allpass filter
    └──enables──> Phaser (series allpass + LFO sweep)
    └──enables──> Reverb (allpass + comb filter combinations)
    └──requires nothing new from routing layer

Waveshaper
    └──requires──> DC blocker (waveshaping introduces DC offset)
    └──enables──> Distortion, saturation, soft clipping, tube emulation

DC blocker
    └──no dependencies (simple IIR, stateless constructor)
    └──companion to──> Waveshaper, Feedback mechanism

Noise generator
    └──no dependencies
    └──enables──> Drum synthesis (noise -> filter), texture layers, test signals

RT-safety enforcement (RTSan in sequins test)
    └──requires──> DSP simulation mode (sequins test) — already exists in v1.0
    └──enhances──> All signal path features (catches violations at test time)

raw_dsp {} escape hatch
    └──requires──> Signal routing (escape hatch is an opaque graph node)
    └──conflicts──> RT-safety enforcement (RT safety not enforced inside raw_dsp block)
    └──enables──> Convolution reverb, ML inference, SIMD DSP, custom lookup tables

Latency declaration
    └──no dependencies (declaration only — author manages actual lookahead buffer)
    └──enables──> Lookahead compressors, linear-phase EQ, lookahead limiters

AU format output
    └──requires──> CLAP format output (AU is generated by wrapping CLAP via clap-wrapper)
    └──requires──> clap-wrapper build infrastructure + AUv2 SDK

CLAP format output
    └──requires──> nih-plug CLAP export (already supported by nih-plug)
    └──requires──> Sequins codegen emitting nih_export_clap!() macro
```

### Dependency Notes

- **CLAP before AU**: AU is generated by wrapping CLAP via the `clap-wrapper` crate. CLAP output must ship first and be verified before AU wrapping can work. Implement CLAP in the same phase as VST3 codegen changes; implement AU in the following phase.
- **Parallel routing before feedback**: Feedback is a cycle in the signal graph — a special case of routing. The petgraph IR must handle fan-in/fan-out before it can handle cycles.
- **DC blocker ships with waveshaper**: Any plugin that uses waveshaping will need DC blocking. Ship them together. Consider auto-insertion by the compiler.
- **LFO + envelope follower require control signal type**: To prevent routing LFO output directly to `output`, the type system must distinguish audio signals from control signals. This type system work gates both features.
- **RT-safety enforcement does not block other features**: RTSan-in-test is additive to `sequins test`. Other features can ship before RT enforcement is in place.

---

## MVP Definition for v1.1

### Launch With (v1.1 — Ship-Ready Language)

Minimum needed to unlock the full range of standard audio effects.

- [ ] **Parallel signal paths** (split/merge + signal math) — fixes dry/wet bug, enables all parallel effects
- [ ] **Feedback mechanism** (with enforced 1-sample delay) — enables delay+feedback, reverb building blocks, flanger
- [ ] **Multi-waveform LFO** (sine, triangle, square, sawtooth, rate, depth) — enables tremolo, phaser, chorus, vibrato
- [ ] **Envelope follower** (attack_ms, release_ms) — enables compressor, gate, auto-wah
- [ ] **Allpass filter** — enables phaser, reverb building block
- [ ] **Waveshaper** (tanh curve, drive param) — enables distortion, saturation, soft clipping
- [ ] **DC blocker** — companion to waveshaper and feedback paths
- [ ] **Noise generator** (white + pink) — enables drum synthesis, texture, test signals
- [ ] **CLAP format output** — expands DAW support (Bitwig, Reaper, FL Studio)
- [ ] **AU format output** — enables Logic Pro (primary macOS DAW, critical for target market)
- [ ] **`raw_dsp {}` escape hatch** — delivers on two-layer architecture promise
- [ ] **RT-safety enforcement** (RTSan in `sequins test`) — catches RT violations during development
- [ ] **Latency declaration** (`latency: N`) — enables lookahead effects
- [ ] **True dry/wet fix** — fix existing v1.0 known bug using new parallel routing

### Add After Validation (v1.2)

- [ ] **LFO tempo sync** — musical rate values (1/4, 1/8 note) synced to host BPM
- [ ] **Auto DC-blocker insertion** — compiler inserts dc_blocker after waveshaper automatically
- [ ] **Control signal type system** — formal type distinction between audio and control signals (may be needed earlier if LFO routing bugs emerge)
- [ ] **Expanded waveshaper curves** — soft/medium/hard/asymmetric, user-defined curve via lookup table in `raw_dsp {}`

### Future Consideration (v2+)

- [ ] **Full modulation routing system** — dynamic CV matrix connecting any mod source to any target
- [ ] **Sidechain / multi-bus support** — enables proper sidechain compressors
- [ ] **Mid-side processing** — channel-aware routing for stereo manipulation
- [ ] **Compile-time RT-safety enforcement** — formal type-level constraints (vs. runtime RTSan)
- [ ] **MIDI instrument support** — polyphony, note events, synth architecture

---

## Feature Prioritization Matrix

| Feature | User Value | Implementation Cost | Priority | Blocks |
|---------|------------|---------------------|----------|--------|
| Parallel signal paths (split/merge) | HIGH | MEDIUM | P1 | Dry/wet fix, chorus, reverb |
| True dry/wet fix | HIGH | LOW | P1 (after split/merge) | Producer expectation |
| Signal math (mix, add, multiply) | HIGH | LOW | P1 | All parallel effects |
| Feedback mechanism | HIGH | HIGH | P1 | Delay+FB, reverb, flanger |
| DC blocker | HIGH | LOW | P1 (ship with FB + waveshaper) | Feedback stability |
| CLAP format output | HIGH | LOW | P1 | Bitwig, Reaper, FL Studio users |
| AU format output | HIGH | HIGH | P1 | Logic Pro users — primary macOS DAW |
| Multi-waveform LFO | HIGH | MEDIUM | P1 | Tremolo, phaser, chorus |
| Envelope follower | HIGH | MEDIUM | P1 | Compressor, gate |
| Allpass filter | HIGH | LOW | P1 | Phaser, reverb building block |
| Waveshaper | HIGH | MEDIUM | P1 | Distortion, saturation |
| Noise generator | MEDIUM | LOW | P1 | Drum synthesis, texture |
| raw_dsp {} escape hatch | HIGH | MEDIUM | P1 | Advanced DSP, architecture promise |
| RT-safety enforcement (RTSan) | HIGH | MEDIUM | P1 | Developer confidence |
| Latency declaration | MEDIUM | LOW | P2 | Lookahead effects |
| LFO tempo sync | HIGH | MEDIUM | P2 | Musical LFO rates |
| Auto DC-blocker insertion | MEDIUM | LOW | P2 | Quality of life |
| Control signal type system | MEDIUM | HIGH | P2 | Prevents LFO routing errors |

**Priority key:**
- P1: Must have for v1.1 launch
- P2: Should have, add when possible
- P3: Nice to have, future consideration

---

## Competitor Feature Analysis

| Feature | Faust | Cmajor | SuperCollider | Sequins v1.1 |
|---------|-------|--------|---------------|--------------|
| Parallel routing | YES — `,` operator | YES — explicit node graph | YES — UGen graph | YES — `split`/`merge` |
| Feedback paths | YES — `~` operator with implicit 1-sample delay | YES — explicit delay node required | YES — feedback is natural in SC | YES — `feedback(node, gain)` with enforced delay |
| LFO primitive | YES — `os.osc`, `os.lf_*` functions | YES — built-in LFOs | YES — LFO UGens | YES — `lfo(waveform, rate, depth)` |
| Envelope follower | YES — `an.amp_follower` | YES — built-in | YES — Amplitude UGen | YES — `env_follower(attack_ms, release_ms)` |
| Allpass filter | YES — `fi.allpass_*` | YES | YES — AllpassN/AllpassL UGens | YES — `allpass(coefficient)` |
| Waveshaper | YES — `ef.wavefolder`, `fi.nlf2` | YES | YES — Shaper UGen | YES — `waveshaper(drive, curve)` |
| DC blocker | YES — `fi.dcblocker` | YES | YES — LeakDC UGen | YES — `dc_blocker` |
| Noise generator | YES — `no.noise`, `no.pink_noise` | YES | YES — WhiteNoise, PinkNoise UGens | YES — `noise(type)` |
| AU format | YES — via architecture files | YES — via JUCE export | YES | YES — via clap-wrapper |
| CLAP format | YES — via architecture files | NO (JUCE doesn't support CLAP) | NO | YES — via nih-plug native |
| RT-safety enforcement | NO — author responsibility | NO | NO | YES — RTSan in `sequins test` |
| Escape hatch | PARTIAL — `ffunction` for FFI | YES — inline C++ | YES — Primitive UGens | YES — `raw_dsp {}` drops to Rust |
| Feedback delay enforcement | YES — implicit 1-sample in `~` | NO | NO | YES — compiler enforced |
| AI-optimized syntax | NO | NO | NO | YES — one canonical form |

---

## Expected Behavior: Producer's Perspective

This section documents what a producer (or AI directing a producer) expects when using these features. This is the user-facing contract the implementation must satisfy.

### Parallel Routing

"I have a distortion plugin. When the mix knob is at 0, I hear my original guitar with zero distortion. When it's at 100, I hear only the distorted signal. When it's at 50, I hear a blend. If I turn off the plugin, it bypasses cleanly."

The current v1.0 behavior (0% = silence) is wrong. Split/merge enables the correct behavior.

### Feedback

"I want a delay effect where the echoes gradually fade out, each echo quieter than the last. The 'feedback' knob controls how much the echo repeats — 0 means one echo, 90% means many echoes, 100% means infinite echoes (or I freeze the sound)."

The key constraint: feedback must be stable. The implicit 1-sample delay prevents infinite loops. The gain parameter controls stability — values > 1.0 cause exponential growth (distortion or blowup).

### LFO

"Tremolo means the volume pulses rhythmically. Vibrato means the pitch wobbles. Phaser means the sound sweeps like a jet. All of these use an LFO. I set the rate in Hz (or later, in beats) and the depth controls how strong the effect is."

Producer expectation for waveforms:
- Sine: smooth, natural-sounding oscillation
- Triangle: similar to sine but with a slightly sharper character
- Square: abrupt switching between two states (robot tremolo)
- Sawtooth: builds up, drops off sharply (produces distinctive ramp character)

### Envelope Follower

"A compressor turns down loud sounds automatically. An auto-wah filter opens when I play loudly. Both respond to how loud my input signal is — that's the envelope follower. Attack sets how fast it responds to a signal getting louder; release sets how fast it recovers."

The control signal output is 0.0–1.0 representing normalized amplitude. It does not produce audio — it drives parameter values.

### AU/CLAP Formats

"I use Logic Pro (AU) and Bitwig (CLAP). When I download a Sequins plugin, I should be able to run `sequins build --au` and get a plugin that Logic recognizes, and `sequins build --clap` for Bitwig. I should not need to know what clap-wrapper or AUv2 means."

The build command abstraction is critical. Producers should not see the clap-wrapper plumbing.

### RT-Safety Enforcement

"I used a Rust Vec inside my raw_dsp block. When I run `sequins test`, it should tell me 'allocation detected in audio path — Vec::push allocates. Use a fixed-size array instead.' with a stack trace."

This is a development-time catch via RTSan, not a production runtime error. The workflow: write code, run `sequins test`, see violations, fix before shipping.

### raw_dsp Escape Hatch

"I need a convolution reverb that loads an impulse response file. That's not in the Sequins standard library. I can write the FFT + convolution in `raw_dsp {}` in Rust and connect it into my signal graph like any other node."

The escape hatch is for DSP algorithms that don't fit the declarative model — not for circumventing the language. The boundary is explicit and compiler-visible.

---

## Sources

**HIGH confidence (official documentation, primary sources):**
- Faust syntax documentation (composition operators, parallel, recursive): https://faustdoc.grame.fr/manual/syntax/
- nih-plug Plugin trait documentation: https://nih-plug.robbertvanderhelm.nl/nih_plug/plugin/trait.Plugin.html
- nih-plug GitHub — CLAP native support confirmed: https://github.com/robbert-vdh/nih-plug
- clap-wrapper for AU output: https://github.com/free-audio/clap-wrapper
- RTSan for Rust (`rtsan-standalone-rs`): https://github.com/realtime-sanitizer/rtsan-standalone-rs
- RTSan in Rust blog post: https://steck.tech/posts/rtsan-in-rust/
- CCRMA — Schroeder allpass sections: https://ccrma.stanford.edu/~jos/pasp/Schroeder_Allpass_Sections.html
- CCRMA — DC blocker: https://www.dsprelated.com/freebooks/filters/DC_Blocker.html
- CLAP official site: https://cleveraudio.org/
- CLAP GitHub: https://github.com/free-audio/clap
- Faust FFI (foreign function interface): https://faustdoc.grame.fr/manual/syntax/#foreign-function-interface

**MEDIUM confidence (multiple sources agree):**
- CLAP DAW adoption (Bitwig, Reaper, FL Studio — confirmed; Logic Pro does not support CLAP): https://librearts.org/2024/11/clap-api-two-years-later/
- Logic Pro AU-only, no CLAP support confirmed by community: https://www.logicprohelp.com/forums/topic/142690-clap-new-open-source-plug-in-standard/
- Envelope follower = compressor building block: KVR Audio developer forums, Noise Engineering blog
- LFO waveform producer expectations: https://audioservices.studio/sound-design/lfo-shapes-a-guide-to-modulating-sound-with-different-waveforms
- Waveshaper tanh as standard soft clip curve: https://www.elementary.audio/docs/tutorials/distortion-saturation-wave-shaping
- Parallel dry/wet expected behavior: https://babyaud.io/blog/parallel-processing

**LOW confidence (single source, analysis-based):**
- AU output path via clap-wrapper complexity estimate — based on reading clap-wrapper README, not hands-on testing. Actual build infrastructure work may be higher than estimated.
- RTSan-in-test as v1.1 implementation vs. compile-time enforcement as v2 — this is an architectural recommendation based on RTSan being runtime-only. Compile-time enforcement requires Rust RFC #3766 which is not yet stable.

---

*Feature research for: Sequins v1.1 Ship-Ready Language milestone*
*Researched: 2026-02-17*
