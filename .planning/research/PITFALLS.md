# Pitfalls Research

**Domain:** Adding parallel routing, feedback, AU/CLAP formats, RT-safety enforcement, raw_dsp escape hatch, and new DSP primitives to an existing Sequins compiler
**Researched:** 2026-02-17
**Confidence:** HIGH (nih-plug traits verified via official docs; RT-safety rules are canonical; petgraph behavior is known), MEDIUM (feedback loop resolution, raw_dsp interop, LFO/envelope follower specifics)

---

## Critical Pitfalls

### Pitfall 1: Parallel Routing Collapses the Linear-Chain Assumption Throughout the Codebase

**What goes wrong:**
The existing `lower_chain_expr()` function builds the DAG by connecting nodes sequentially — each node connects to exactly one predecessor. `schedule_connected_nodes()` then iterates the topological order as if every node has exactly one input and one output. When a parallel path is added (`let dry = input; let wet = input -> filter lp(...); dry + wet -> output`), the `+` merge node has two incoming edges. Every piece of code that assumes `predecessors(idx).len() == 1` silently processes only the first predecessor, dropping the second signal path entirely. No compile error. No panic. Just wrong output audio.

**Why it happens:**
The linear-chain assumption is implicit, not enforced. `lower_chain_expr()` was written to handle `A -> B -> C` and that's it. The `emit_process_from_sfg()` codegen iterates `schedule_connected_nodes()` and emits one `signal_l`/`signal_r` variable pair — it has no concept of multiple named buses. Adding a new syntax for parallel routing without auditing every consumer of the SFG produces silent behavioral bugs.

**How to avoid:**
Before implementing any new parallel routing syntax, audit every function that traverses the DAG: `lower_chain_expr()`, `emit_process_from_sfg()`, `schedule_connected_nodes()`, `predecessors()`, and the sim interpreter. For each: enumerate which functions assume exactly one predecessor per non-source node. Add a DAG validation assertion: any `Mix` or `Sum` node must have exactly 2 incoming edges; any other node must have exactly 1 incoming edge (except `Input` which has 0). Fail loudly at validation time, not silently at runtime.

For codegen, the linear `signal_l`/`signal_r` variable model must be replaced with a named-bus model: each node's output is a named variable (`let bus_N_l`, `bus_N_r`), and each node reads its predecessors by their bus names. This is a non-trivial codegen change and is the core of parallel routing support.

**Warning signs:**
- A parallel-routing `.sqns` file compiles and loads without error but sounds identical to the wet-only path (dry signal missing)
- `schedule_connected_nodes()` returns the correct number of nodes but audio is wrong
- Any function iterates `predecessors(idx)` and only uses `.first()` or `[0]`
- Codegen emits `signal_l` and `signal_r` as the only variable names (no bus indexing)

**Phase to address:** Parallel routing phase — must audit and refactor the codegen's variable model before any parallel syntax is added to the parser.

---

### Pitfall 2: Feedback Loop Exception Breaks the "No Cycles" DAG Contract Globally

**What goes wrong:**
`graph_validate()` currently rejects ALL cycles with E0500. Adding feedback (e.g., a delay with a filtered feedback path where the filter node re-enters the delay node) requires specific cycles to be allowed. The naive fix is to remove cycle detection or add a special case. If the exception is too broad, valid cycle detection breaks — users can accidentally write genuine circular references that neither the validator nor the codegen handles. If the exception is too narrow, legitimate feedback topologies are rejected.

The deeper danger: `schedule()` panics on any cycle (`petgraph::algo::toposort` returns an error). The feedback path in the SFG is not a standard edge — it is a back-edge that must be treated as a 1-sample delay at the DSP level. If the back-edge is represented as a regular DAG edge, `toposort` fails. If it's not in the DAG at all, the codegen doesn't know the feedback exists.

**Why it happens:**
Feedback in DSP is fundamentally a cycle, but digital signal processing resolves cycles by inserting an implicit 1-sample delay at the back-edge. This is not representable in a pure DAG. The architecture must distinguish between "regular edges" (zero delay, topologically sortable) and "feedback edges" (1-sample delay, cycle-breaking). Conflating them destroys both the DAG property and the feedback semantics.

**How to avoid:**
Model feedback explicitly at the IR level. Add a `FeedbackEdge` marker to the `StableDiGraph` — either as a second edge type (changing the DAG from `StableDiGraph<SfgNode, ()>` to `StableDiGraph<SfgNode, EdgeKind>` where `EdgeKind = Signal | Feedback`), or as a separate `HashSet<(NodeIndex, NodeIndex)>` of feedback edges that are excluded from `toposort`.

The validation rule becomes: a cycle is valid if and only if every back-edge in the cycle is a `Feedback` edge. A cycle with any `Signal` edge is still E0500. Codegen then handles feedback edges by: (a) reading from a pre-allocated ring buffer at the start of the sample loop, (b) writing back to that ring buffer at the end. This is exactly the delay-buffer pattern already used for `SfgNode::Delay`.

Do NOT represent feedback as a regular DAG edge. Do NOT remove cycle detection. Do NOT allow arbitrary cycles.

**Warning signs:**
- `graph_validate()` passes on a feedback graph but `schedule()` panics with "cycle detected"
- The feedback path produces a 2-sample delay instead of 1-sample (double-buffering bug)
- A `raw_dsp` feedback path works but a declared `feedback` path doesn't
- Removing a feedback keyword from `.sqns` causes unrelated tests to fail

**Phase to address:** Feedback mechanism phase — requires the `EdgeKind` IR change before any feedback syntax lands in the parser or codegen.

---

### Pitfall 3: Adding CLAP Support Breaks the Generated Cargo.toml and Bundler.toml

**What goes wrong:**
The existing `template.rs` generates a `Cargo.toml` with `crate-type = ["cdylib"]` and a `bundler.toml` with one entry per plugin. Adding `nih_export_clap!()` to the generated plugin requires no Cargo feature flags (CLAP is built-in to nih-plug), but it does require the `bundler.toml` to declare both VST3 and CLAP bundle names. The existing `bundler_toml()` function produces a single entry per plugin — it does not know about format-specific naming. If the generated bundler.toml is missing the CLAP entry, `cargo xtask bundle` silently produces only the VST3 bundle. The CLAP bundle does not appear and no error is raised.

Additionally, the `ClapPlugin` trait requires a `CLAP_ID` in reverse-domain notation (`com.manufacturer.plugin-name`). The current codegen does not generate this. Adding `nih_export_clap!()` to the generated plugin without implementing `ClapPlugin` is a compile error, but implementing `ClapPlugin` with a bad `CLAP_ID` (e.g., just the plugin name) will compile and load but break CLAP preset recall across DAW sessions because the ID is not stable across name changes.

**Why it happens:**
The codegen was designed exclusively for VST3. The template functions (`cargo_toml()`, `bundler_toml()`, `emit_plugin()`) have no format-awareness parameter. Adding a second format requires threading format selection through the entire codegen layer, which touches every template function.

**How to avoid:**
The `CLAP_ID` must be derived deterministically from the plugin name using the same logic as `plugin_class_id()` for VST3 — use the plugin name as `com.sequins.[plugin-name-lowercase]`. This is stable across builds and DAW sessions. Document in the codegen that the CLAP_ID must NEVER change once a plugin ships, because changing it is equivalent to deleting all user presets.

For `bundler.toml`, add a `formats` parameter to `bundler_toml()` that controls whether the entry includes a `clap_name` field alongside the VST3 `name`. Verify with `cargo xtask bundle` that both `.vst3` and `.clap` bundles appear in the target directory.

AU (Audio Unit) is NOT supported by nih-plug natively. Do not attempt to generate AU exports. The `clap-wrapper` project can wrap a CLAP plugin into AUv2, but this is a post-build step requiring Xcode tooling, not something Sequins codegen should manage in v1.1.

**Warning signs:**
- `cargo xtask bundle` succeeds but only a `.vst3` appears in the output directory
- CLAP presets disappear between DAW sessions
- The CLAP_ID in generated code contains spaces or uppercase letters
- `nih_export_clap!()` appears in generated code without a `ClapPlugin` impl block

**Phase to address:** AU/CLAP codegen phase — bundler template and ClapPlugin impl must be designed together before any CLAP output is tested in a DAW.

---

### Pitfall 4: RT-Safety "Annotation" vs. "Enforcement" Gap Causes Silent Violations

**What goes wrong:**
The existing type system has `AudioPath` and `NonAudioPath` markers in `context.rs` (`resolve_audio_context()`), but these are only annotations — they classify nodes, they do not prevent non-RT-safe operations from appearing in the generated `process()` function. v1.1 adds enforcement. The enforcement gap means: any `raw_dsp` block, any new DSP node that uses `Vec::new()`, `String`, or `HashMap` inside the generated process loop, any call to a function that panics — all of these currently compile successfully and only fail at runtime as audio glitches.

The specific danger in v1.1 is the `raw_dsp` escape hatch. If the compiler allows arbitrary Rust inside a `raw_dsp` block and emits it directly into the `process()` body without any analysis, users can trivially violate RT-safety. The feature that is supposed to enable power users to write optimized DSP becomes the largest source of RT violations.

**Why it happens:**
Annotation-only systems feel safe because the compiler passes. But the type marker does nothing at code generation time — `resolve_audio_context()` sets `AudioContext` markers on AST nodes, but `emit_process_from_sfg()` does not consult those markers to validate the generated code. The markers exist but are unused in codegen.

**How to avoid:**
Define the enforcement boundary precisely: the generated `process()` function body (everything inside the sample loop) is the RT-critical zone. Enforcement has two layers:

1. **Static analysis (new):** For known-bad patterns in `raw_dsp` blocks, scan the provided Rust token stream for identifiers that are on a blocklist: `Vec`, `String`, `HashMap`, `Box`, `Arc`, `Mutex`, `RwLock`, `println`, `eprintln`, `thread::spawn`. Emit a compiler error if any are found. This is not a soundness guarantee — it is a heuristic that catches the most common mistakes.

2. **Runtime validation (existing but extend):** The `assert_no_alloc` crate wraps the process callback and aborts in debug builds if any allocation occurs. Ensure this wrapping survives the addition of `raw_dsp` blocks — if `raw_dsp` code bypasses the allocator hook, the enforcement is silently broken.

Do NOT promise full compile-time RT-safety. The type marker approach in the current AST is not connected to codegen. Connect it — at minimum, make `AudioPath` nodes subject to the blocklist scan.

**Warning signs:**
- `raw_dsp` blocks containing `Vec::new()` compile without errors or warnings
- `assert_no_alloc` is not present in the generated plugin's process callback wrapper
- The `AudioPath` marker is set on nodes but `emit_process_from_sfg()` never reads it
- A `raw_dsp` block containing `println!` produces output during live audio (proves it's running in process())

**Phase to address:** RT-safety enforcement phase — must be designed as the `raw_dsp` escape hatch is designed, not added afterwards.

---

### Pitfall 5: raw_dsp Escape Hatch Produces Unsound Interop with the Named-Bus Codegen Model

**What goes wrong:**
When parallel routing is added, the codegen moves from a single `signal_l`/`signal_r` variable pair to a named-bus model (`bus_N_l`, `bus_N_r` per node output). A `raw_dsp` block embedded in the process body needs to read from and write to the current signal bus. If the generated variable names change (e.g., due to a new node being inserted before the `raw_dsp` block in topological order), the `raw_dsp` code that references `signal_l` directly breaks with a Rust compile error in the generated plugin — far from the original `.sqns` source.

The compile error appears in the generated plugin crate, not in the Sequins compiler output. The user sees something like `error[E0425]: cannot find value 'signal_l'` in a file they didn't write and are told not to edit.

**Why it happens:**
`raw_dsp` code is user-written Rust that is inlined verbatim into the generated process body. The generated context (variable names, types, layout) changes when the surrounding codegen changes. There is no contract between the user's raw Rust and the generated scaffolding.

**How to avoid:**
Define a stable API surface for `raw_dsp` blocks. The `raw_dsp` block must NOT reference internal codegen variable names (`signal_l`, `bus_3_l`). Instead, inject a fixed-name API at the insertion point:

```rust
// GENERATED: raw_dsp block entry — read these, write these back
let mut raw_in_l: f32 = [current bus L value];
let mut raw_in_r: f32 = [current bus R value];
// --- BEGIN USER raw_dsp ---
[user code here]
// --- END USER raw_dsp ---
let [current bus L] = raw_in_l;
let [current bus R] = raw_in_r;
```

The stable names `raw_in_l` and `raw_in_r` are the contract. These are always injected, always readable, always writable. Internal bus variable names change freely. The `raw_dsp` block only sees the stable contract names.

**Warning signs:**
- A `raw_dsp` block that references `signal_l` compiles today but breaks after a parallel route is added
- The user-provided Rust in a `raw_dsp` block refers to `self.params.*` (accessing params directly) — this works but is fragile
- Compile errors from the generated plugin crate point at lines inside `// --- BEGIN USER raw_dsp ---`

**Phase to address:** raw_dsp escape hatch phase — define the stable API surface in the spec before the first `raw_dsp` implementation.

---

### Pitfall 6: Multi-Waveform LFO at Audio Rate Introduces Aliasing Artifacts

**What goes wrong:**
A naively-generated LFO that produces square or sawtooth waveforms at audio-rate frequencies (above ~1 kHz) introduces aliasing because the harmonics of band-limited waveforms exceed Nyquist. The resulting sound has inharmonic digital artifacts. At control rate (sub-100 Hz), this is inaudible. At audio rate (which is the whole point of audio-rate LFO), it is conspicuous and incorrect.

The current oscillator codegen (in `emit_process_from_sfg`) emits a naive phase-accumulator for all waveforms. The sine case is alias-free by nature. Square and sawtooth are NOT — they require band-limited synthesis (BLIT, minBLEP, or poly-BLEP anti-aliasing) to be used at audio rates without aliasing artifacts.

**Why it happens:**
Phase-accumulator oscillators are the simplest correct implementation for low-frequency signals. At audio frequencies, they are well-known to produce aliasing. The existing `SfgNode::Oscillator` implementation was designed for the ADSR carrier use case (low-frequency envelope modulation), not high-frequency audio-rate modulation.

**How to avoid:**
For the v1.1 LFO node, define the intended frequency range in the spec: LFO is for sub-audio-rate modulation (0.01 Hz to ~100 Hz maximum). Document this constraint explicitly. At these frequencies, naive phase accumulation is alias-free. If audio-rate use is explicitly desired later, that is a separate `osc` node that requires poly-BLEP anti-aliasing.

For the LFO node itself: emit the same phase-accumulator code as the existing oscillator, but add a codegen-level clamp: `lfo_freq.min(100.0)` before computing the phase increment. This prevents the LFO from accidentally operating at audio rate and producing artifacts. Make this visible in the generated code as a `// GENERATED: LFO clamped to 100Hz max — use osc node for audio rate` comment.

**Warning signs:**
- A square or sawtooth LFO at frequencies above 1 kHz sounds "gritty" or "buzzy" rather than clean
- No frequency clamp exists in the generated LFO code
- The same codegen path is used for both the `lfo` node and the `osc` node
- Tests only run the LFO at 1 Hz, missing the audio-rate failure mode

**Phase to address:** LFO and new DSP primitives phase — the frequency range contract must be in the spec before codegen, and a test at 100 Hz boundary must be included.

---

### Pitfall 7: Envelope Follower Needs Peak Detection, Not RMS — Getting This Wrong is Silent but Wrong

**What goes wrong:**
An envelope follower that uses RMS averaging instead of peak detection + smoothing envelope tracks the average power of the signal, not the perceptual loudness envelope. This produces correct-sounding output for sustained notes but is too slow to track transients (drum hits, plucks). The incorrect implementation compiles, loads, and produces audio that sounds plausible but misses the dynamic tracking behavior that makes envelope followers useful for sidechain compression and auto-wah.

More subtle: a peak detector with a too-slow attack (e.g., attack time 50 ms for a drum hit that peaks in 5 ms) misses the transient entirely. The envelope follower tracks nothing — it produces a near-DC signal regardless of input.

**Why it happens:**
RMS is mathematically simpler and more commonly documented than the attack/release envelope detector. AI-generated code for "envelope follower" frequently produces RMS implementations.

**How to avoid:**
The envelope follower must use the classic attack/release detector pattern:

```
abs(input) > level → level += (abs(input) - level) * attack_coeff
else               → level += (abs(input) - level) * release_coeff
```

where `attack_coeff = 1 - exp(-2.2 / (attack_ms * 0.001 * sample_rate))` (per the Audio EQ Cookbook pattern). Default attack: 5ms. Default release: 50ms. These defaults track transients while smoothing noise.

Write a reference test: apply a 10ms burst at -3 dBFS followed by silence to the envelope follower. After 10ms, the output should be within 3 dB of -3 dBFS. After 100ms of silence (2x release), it should be below -40 dBFS. This test catches both too-slow attack and too-slow release.

**Warning signs:**
- The envelope follower produces a smooth slowly-varying signal even on drum inputs with sharp transients
- The implementation squares the input before averaging (RMS pattern)
- No attack/release time parameters exist — just a single "smoothing" parameter
- Tests only use sine wave input (steady-state, not transient)

**Phase to address:** New DSP primitives phase — include envelope follower reference test before codegen, not after.

---

### Pitfall 8: Allpass Filter Adds Phase Shift that Breaks Mix/Sum Nodes in Parallel Paths

**What goes wrong:**
An allpass filter does not change magnitude but shifts phase. When the wet (allpass-filtered) path is summed with a dry (unfiltered) path using a `Mix` node, the result is frequency-dependent cancellation: constructive and destructive interference that produces a comb-filter effect. This is correct behavior for a phaser. It is incorrect behavior if the user intends a parallel "add allpass for phase correction" path.

The pitfall: the allpass node will be described in the spec as "adds phase shift without changing frequency content." Users who add it to a parallel mix expecting a phase-corrected signal will hear comb filtering instead. This is a user documentation failure that causes loss of trust in the compiler.

**Why it happens:**
Allpass filters are typically used in series to correct group delay, or in parallel as a phaser (where the comb filtering is the intended effect). Documenting only that "it shifts phase" without explaining the parallel-mix consequence is incomplete.

**How to avoid:**
Document clearly in the Sequins language reference: "allpass in parallel with dry signal produces a phaser (comb filtering) — this is intentional for phaser effects. For pure phase correction, use allpass in series." Add a test that confirms the allpass in series produces identical magnitude to bypass (zero magnitude change within floating-point tolerance). Add a note in the DSL syntax: if an allpass appears in a parallel branch that mixes with the dry signal, emit a codegen warning: `// GENERATED: allpass in parallel mix — this creates a phaser effect (comb filtering). See docs if you want phase correction.`

**Warning signs:**
- A plugin with `let wet = input -> allpass(…); (dry + wet) * 0.5 -> output` sounds like a phaser
- Users report "the mix node makes my signal sound hollow/filtered"
- No documentation exists for parallel vs. series allpass semantics

**Phase to address:** New DSP primitives phase — allpass docs and the parallel-mix warning must be written before the allpass node ships.

---

### Pitfall 9: Existing .sqns Test Fixtures Break When the SFG Adds New Node Variants

**What goes wrong:**
Adding new `SfgNode` variants (`LFO`, `EnvelopeFollower`, `Allpass`, `Waveshaper`, `DcBlocker`, `Noise`) requires adding new arms to every `match` on `SfgNode`. Rust's `match` is exhaustive — any missing arm is a compile error. This is safe in theory but dangerous in practice because the snapshot tests in `sequins-codegen/tests/snapshots.rs` compare generated Rust output against stored `.snap` files. When a new node variant changes the generated code for an existing plugin (e.g., because the "has_delay" detection now also checks for new node types), the snapshot diffs must be manually reviewed and accepted.

If snapshots are accepted blindly (via `cargo insta review --accept-all`), regressions in existing plugin output hide behind the new test additions. The gain plugin codegen could subtly change and the diff gets accepted as "expected change."

**Why it happens:**
Snapshot review requires careful human judgment on each diff. In a fast-moving milestone where many nodes are added in parallel, the volume of snapshot diffs can overwhelm careful review. Auto-accept is the fast path that hides regressions.

**How to avoid:**
Never use `cargo insta review --accept-all`. Review every snapshot diff individually. For the gain plugin and SequinsDelay snapshots (the v1.0 reference plugins), treat any unexpected change as a regression that must be explained before acceptance. Add a comment in the test file: `// INVARIANT: GainPlugin and SequinsDelay output must not change unless explicitly intended.`

Add a separate test that compiles the existing `fixtures/gain.sqns` and `fixtures/osc_adsr.sqns` files and asserts the generated output is byte-identical to the stored reference output (not a snapshot — a hard comparison). This is a stronger guarantee than snapshots.

**Warning signs:**
- `cargo insta review` shows diffs for gain plugin or osc_adsr snapshots with no corresponding .sqns change
- The "generated" fixture in `/crates/sequins-cli/fixtures/` changes without an explicit intent
- New SfgNode variants added to `node.rs` but `label()` match arm is missing (compile error — catches this)

**Phase to address:** Every phase that adds new SfgNode variants — set up the regression guard before adding any new variants.

---

### Pitfall 10: DC Blocker Placement Error Causes Low-Frequency Loss in the Wet Signal

**What goes wrong:**
A DC blocker is a first-order highpass filter at ~5-10 Hz. If placed at the wrong point in the signal chain, it removes low-frequency content from the wet signal, not just the DC component. Specifically: if the DC blocker is placed immediately after a waveshaper (correct) but the user has a subwoofer-range bass instrument (20-40 Hz), the DC blocker at 10 Hz could attenuate the fundamental frequency of the bass by 6-12 dB, making the bass sound thin.

The standard cutoff for a DC blocker is 5 Hz — high enough to remove true DC, low enough to not affect even sub-bass content. Using a 20 Hz or 50 Hz cutoff (a common "rough approximation" seen in tutorial code) is audibly damaging.

**Why it happens:**
Tutorial implementations of DC blockers often use round numbers for the cutoff coefficient that produce effective cutoff frequencies of 20-50 Hz — well into the audible range for bass instruments.

**How to avoid:**
The DC blocker coefficient must be computed from the sample rate: `coeff = 1.0 - (2.0 * PI * 5.0 / sample_rate)`. This produces a 5 Hz cutoff at any sample rate. Do NOT hardcode a coefficient like `0.995` (which produces different cutoffs at different sample rates). The generated code must use: `let dc_coeff = 1.0 - (2.0 * std::f32::consts::PI * 5.0 / sample_rate);`. Write a test: at 44.1 kHz, the DC blocker output at 20 Hz must be within -1 dB of the input. This catches overcorrection.

**Warning signs:**
- DC blocker coefficient is a hardcoded literal like `0.995` or `0.999`
- Bass-heavy test signal loses power through the DC blocker at 20-40 Hz
- DC blocker is not recomputed when sample rate changes (i.e., coefficient is computed at Default::default() time, not in initialize())

**Phase to address:** New DSP primitives phase — include a 20 Hz magnitude test for the DC blocker before ship.

---

### Pitfall 11: Latency Declaration Reported to Host Must Match Actual Algorithmic Delay

**What goes wrong:**
nih-plug supports reporting algorithmic latency to the host via `Plugin::latency_samples()`. If the declared latency does not match the actual processing delay in the plugin, the DAW's latency compensation is wrong: tracks using the plugin are out of sync with tracks that don't. For a delay plugin with a 500ms delay that is declared as 0 latency, the DAW cannot compensate. Users hear timing drift between the Sequins-generated plugin and other tracks.

The v1.1 latency declaration feature must report the correct sample count. For a delay node, the latency is the delay time. For a waveshaper with oversampling, the latency is the oversampling delay. For most nodes (LFO, filter, allpass, envelope follower), latency is 0.

**Why it happens:**
Latency declaration is a plugin metadata feature that most developers add late or get wrong. The common mistake is returning 0 for all plugins, which is incorrect for delay-based effects.

**How to avoid:**
For the v1.1 scope, define the latency calculation rule clearly: latency = sum of all `Delay` node delay times (in samples), rounded to integer samples. The LFO, envelope follower, allpass, waveshaper, and DC blocker contribute 0 latency. Emit `fn latency_samples(&self) -> u32 { (self.sample_rate * self.params.delay_time.value() / 1000.0).round() as u32 }` when a Delay node is present in the SFG.

Write a test: create a plugin with a 100ms delay, set sample_rate to 44100, assert `latency_samples()` returns 4410. This is a contract test, not just a unit test.

**Warning signs:**
- `latency_samples()` is not generated for delay-containing plugins
- The value returned by `latency_samples()` is a constant (not derived from the current delay time)
- DAW-level timing tests show the plugin's output is early or late relative to a reference track

**Phase to address:** New DSP primitives phase — latency declaration must be part of the Delay node codegen from the start.

---

## Technical Debt Patterns

| Shortcut | Immediate Benefit | Long-term Cost | When Acceptable |
|----------|-------------------|----------------|-----------------|
| Skip named-bus codegen model, use signal_l/signal_r for parallel routing | Faster first implementation of parallel routing | First user who adds three parallel paths gets silent wrong output | Never — the bus model must come first |
| Represent feedback as a regular DAG edge, remove cycle detection | Feedback works for simple cases | toposort panics on any topology that's not a tree; breaks all validate() tests | Never |
| Generate CLAP_ID as just the plugin name (not reverse domain notation) | Simpler codegen | CLAP preset recall breaks if plugin is renamed; user preset data is lost | Never once shipped |
| Hardcode DC blocker coefficient at 0.995 | One line instead of a formula | Wrong cutoff at non-44.1kHz sample rates; audible bass loss | Never — formula takes 2 seconds to write |
| Auto-accept all snapshot diffs | Faster development | Silent regressions in gain plugin and SequinsDelay codegen | Never — always review per-file |
| Emit raw_dsp user code with direct `signal_l` references | Simpler escape hatch | User code breaks silently when parallel routing changes bus names | Never — stable API surface required |
| Skip LFO frequency clamp | Simpler codegen | Audio-rate LFO with square wave produces aliasing artifacts | Never |
| Use RMS for envelope follower | Simpler math | Misses transients; envelope follower unusable for sidechain | Never |

---

## Integration Gotchas

| Integration | Common Mistake | Correct Approach |
|-------------|----------------|------------------|
| nih-plug CLAP export | Adding `nih_export_clap!()` without implementing `ClapPlugin` trait | Implement both traits; CLAP requires 5 constants (CLAP_ID, CLAP_DESCRIPTION, CLAP_MANUAL_URL, CLAP_SUPPORT_URL, CLAP_FEATURES) |
| CLAP bundler.toml | Missing CLAP entry means only VST3 bundle is produced | `cargo xtask bundle` only bundles formats with entries in bundler.toml; verify both `.vst3` and `.clap` appear in output |
| nih-plug AU (Audio Unit) | Attempting to generate AU output via nih-plug | nih-plug does NOT support AU. Use CLAP + clap-wrapper as a post-build step (out of scope for v1.1 Sequins codegen) |
| petgraph toposort + feedback | Adding feedback edges to the same StableDiGraph used for toposort | toposort fails on any cycle; feedback edges must be tracked separately (HashSet or EdgeKind enum) |
| assert_no_alloc + raw_dsp | raw_dsp block bypasses allocator hook if it uses a different allocator | Ensure the custom global allocator (assert_no_alloc) wraps ALL allocation paths including user-provided raw_dsp |
| Snapshot tests + new SfgNode variants | New variants change schedule_connected_nodes() output; existing snapshots show unexpected diffs | Review every snapshot diff from existing .sqns files individually; never batch-accept |
| Latency declaration + delay time param | latency_samples() must match delay time but delay time is a smoothed param | Report unsmoothed (current display) value for latency; smoothed value is for audio, unsmoothed for host metadata |

---

## Performance Traps

| Trap | Symptoms | Prevention | When It Breaks |
|------|----------|------------|----------------|
| Biquad coefficients computed once per buffer instead of per-sample | Filter sounds correct at static settings but wrong/aliased during automation | Compute omega/sin/cos/alpha inside the sample loop, not outside | Every automation sweep |
| Envelope follower attack/release coefficients computed per-sample | CPU spike proportional to sample count when computing `exp()` | Precompute coefficients in `initialize()` or when params change; cache in plugin struct | > 96kHz sample rate |
| Parallel path duplicating input reads | CPU doubles for each parallel branch because each branch re-reads the nih-plug buffer | Read input once at the Input node into named bus variables; parallel branches reference the same bus variables | 2+ parallel paths |
| DC blocker coefficient not updated on sample rate change | Plugin sounds different in projects at 44.1kHz vs 96kHz | Recompute DC blocker coefficient in `initialize()` from the actual sample_rate | Projects at 96kHz or 192kHz |
| LFO phase not wrapping (using %= instead of floor) | LFO drifts from correct pitch after 10+ minutes (floating-point accumulation) | Use `phase -= phase.floor()` (already correct in existing osc codegen) | Long sessions |

---

## "Looks Done But Isn't" Checklist

- [ ] **CLAP format:** `cargo xtask bundle` produces BOTH `.vst3` AND `.clap` in the output directory — verify with `ls target/bundled/`
- [ ] **CLAP preset recall:** Save a project with CLAP plugin in a CLAP host, reload session — verify all parameters restored
- [ ] **Parallel routing sum:** A `dry + wet -> output` plugin where both paths are unity gain produces a signal that is 6 dB louder than the input (correct sum behavior, not averaged)
- [ ] **Feedback path:** A delay-with-feedback plugin where feedback is set to 0.0 produces identical output to a delay with no feedback path in the SFG
- [ ] **Feedback edge excluded from toposort:** `graph_validate()` passes on a graph with a correctly-marked feedback edge but E0500 still fires for genuine graph cycles
- [ ] **RT-safety blocklist:** A `raw_dsp` block containing `let v: Vec<f32> = Vec::new();` produces a Sequins compiler error, not a Rust compile error
- [ ] **DC blocker at 96kHz:** DC blocker output at 20 Hz is within -1 dB of input when compiled and run at 96kHz sample rate
- [ ] **LFO aliasing:** A square LFO at 100 Hz modulating a parameter sounds clean (no audible aliasing in the modulation artifacts)
- [ ] **Envelope follower transient:** 10ms burst followed by silence — output reaches within 3 dB of burst peak within the attack time; drops to -40 dBFS within 2x release time
- [ ] **Latency declaration:** A plugin with a 100ms delay at 44.1kHz reports `latency_samples() == 4410` to the host
- [ ] **Existing fixture backward compat:** `sequins build fixtures/gain.sqns` and `sequins build fixtures/osc_adsr.sqns` produce byte-identical output to their stored reference snapshots after all new node variants are added

---

## Recovery Strategies

| Pitfall | Recovery Cost | Recovery Steps |
|---------|---------------|----------------|
| Linear bus model shipped for parallel routing | HIGH | Refactor codegen from signal_l/r to named buses; all codegen tests must be re-reviewed; existing snapshots become invalid |
| Feedback as regular DAG edge (toposort panics) | HIGH | Add EdgeKind to StableDiGraph; audit every graph traversal that assumes edges are signal edges; re-run all ir tests |
| CLAP_ID incorrect after ship | HIGH | Changing CLAP_ID destroys all user preset data; if shipped, document as breaking change and provide migration tool |
| DC blocker hardcoded coefficient shipped | MEDIUM | Add formula, recompute in initialize(); regenerate all DC blocker plugins; no user-visible preset loss |
| LFO aliasing discovered post-ship | MEDIUM | Add frequency clamp + document in DSL reference; regenerate existing plugins; artifacts appear only for users above 100 Hz (rare) |
| Snapshot regression not caught during snapshot review | MEDIUM | Git bisect to find when gain/delay output changed; compare against v1.0 reference binary output |
| Envelope follower RMS shipped | MEDIUM | Replace with attack/release detector; document API change; no param range changes so no preset breakage |
| raw_dsp stable API not defined before ship | MEDIUM | Once `signal_l` is referenced in user .sqns files, renaming to `raw_in_l` is a breaking change |

---

## Pitfall-to-Phase Mapping

| Pitfall | Prevention Phase | Verification |
|---------|------------------|--------------|
| Parallel routing linear-bus assumption | Parallel routing phase (before parser changes) | All existing snapshot tests pass; named-bus codegen emits `bus_N_l`/`bus_N_r`; parallel mix plugin produces 6dB gain |
| Feedback edge breaks toposort | Feedback mechanism phase (before feedback syntax) | E0500 still fires for genuine cycles; graph_validate() passes for feedback-edge graphs; schedule() does not panic |
| CLAP codegen breaks bundler.toml | AU/CLAP codegen phase | `cargo xtask bundle` produces both formats; CLAP preset round-trip in Bitwig or Reaper |
| RT-safety enforcement gap | RT-safety enforcement phase | `raw_dsp` with `Vec::new()` emits Sequins compiler error E0600+; assert_no_alloc wraps full process body including raw_dsp |
| raw_dsp stable API breakage | raw_dsp escape hatch phase (spec before impl) | `raw_in_l`/`raw_in_r` are the only names in any raw_dsp example; existing test .sqns files compile after adding parallel routing |
| LFO aliasing | New DSP primitives phase | 100 Hz square LFO test at 44.1kHz; spectral analysis shows no content above 10kHz from the LFO |
| Envelope follower RMS | New DSP primitives phase | 10ms burst transient test; phase test passes before codegen ships |
| Allpass parallel-mix semantics | New DSP primitives phase | Spec documents series vs. parallel semantics; codegen emits warning comment on parallel allpass |
| Existing .sqns fixture regressions | Every phase adding new SfgNode variants | Byte-identical comparison of gain.sqns and osc_adsr.sqns output against stored v1.0 reference |
| DC blocker coefficient at non-44.1kHz | New DSP primitives phase | DC blocker at 96kHz passes 20 Hz magnitude test |
| Latency declaration mismatch | New DSP primitives phase (Delay node update) | latency_samples() == 4410 at 44.1kHz with 100ms delay; verify host compensates correctly in Logic Pro |

---

## Sources

- [nih-plug ClapPlugin trait documentation](https://nih-plug.robbertvanderhelm.nl/nih_plug/plugin/clap/trait.ClapPlugin.html) — CLAP_ID format, required constants (HIGH confidence, official docs)
- [nih-plug GitHub README](https://github.com/robbert-vdh/nih-plug) — VST3 and CLAP support confirmed; AU not supported (HIGH confidence)
- [nih-plug CHANGELOG](https://github.com/robbert-vdh/nih-plug/blob/master/CHANGELOG.md) — breaking changes to ClapPlugin trait, CLAP_FEATURES array type (HIGH confidence)
- [Delay-Free Loops paper — Jatin Chowdhury, CCRMA](https://ccrma.stanford.edu/~jatin/papers/DelayFreeLoops.pdf) — feedback loop resolution methods, 1-sample delay approach (HIGH confidence, academic)
- [KVR Audio — Allpass filter phase shift in parallel routing](https://www.kvraudio.com/forum/viewtopic.php?t=271680) — comb filtering from parallel allpass (MEDIUM confidence, community forum)
- [KVR Audio — Implicit feedback loop discussion](https://www.kvraudio.com/forum/viewtopic.php?p=6473687) — feedback path modeling in audio graphs (MEDIUM confidence)
- [KVR Audio — LFO aliasing discussion](https://www.kvraudio.com/forum/viewtopic.php?t=470275) — LFO alias-free requirements at audio rate (MEDIUM confidence)
- [Ross Bencina — Real-time audio programming 101](http://www.rossbencina.com/code/real-time-audio-programming-101-time-waits-for-nothing) — RT-safety canonical reference (HIGH confidence)
- [assert_no_alloc crate](https://crates.io/crates/assert_no_alloc/1.1.0) — runtime enforcement of no-allocation in audio callback (HIGH confidence)
- [petgraph docs — StableDiGraph](https://docs.rs/petgraph/) — toposort failure on cycle, EdgeRef traversal (HIGH confidence, official docs)
- [clap-wrapper — AU wrapping via CLAP](https://github.com/free-audio/clap-wrapper) — post-build AU wrapping of CLAP plugins (MEDIUM confidence)
- [Rust Nomicon — unsafe and soundness](https://doc.rust-lang.org/nomicon/safe-unsafe-meaning.html) — raw_dsp escape hatch soundness constraints (HIGH confidence)

---
*Pitfalls research for: Sequins v1.1 — Ship-Ready Language additions to existing working compiler*
*Researched: 2026-02-17*
