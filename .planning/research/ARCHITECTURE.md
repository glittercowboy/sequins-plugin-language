# Architecture Research

**Domain:** Audio programming language compiler — v1.1 Ship-Ready Language
**Researched:** 2026-02-17
**Confidence:** HIGH (existing codebase read directly), HIGH (nih-plug CLAP integration), MEDIUM (RT-safety enforcement design), MEDIUM (parallel/feedback SFG topology)

---

## Standard Architecture

### Current System Overview (v1.0 baseline)

```
.sqns source
    |
    v
sequins-lexer        logos tokenizer → Vec<Token>
    |
    v
sequins-parser       chumsky grammar → Ast { items: Vec<TopLevelItem> }
    |
    v
sequins-types        check() → TypedAst { plugin, params, process, tests }
    |
    v
sequins-ir           lower() → SfgGraph (petgraph StableDiGraph<SfgNode, ()>)
    |
    |-----> sequins-sim    fundsp interpreter for `sequins test`
    |
    v
sequins-codegen      emit_plugin() → String (nih-plug Rust source)
    |
    v
sequins-cli          write_project() + cargo xtask bundle → .vst3
```

### v1.0 SFG Node Variants

```
SfgNode:
  Input { span }
  Output { span }
  Gain(GainNode { param_name, source_line })
  Filter(FilterNode { mode: Lp/Hp/Bp/Notch, freq_param, q_param?, q_literal? })
  Delay(DelayNode { time_param, feedback_param })
  Oscillator(OscillatorNode { waveform: Sine/Saw/Square/Triangle, freq_param })
  Envelope(EnvelopeNode { attack_param, decay_param, sustain_param, release_param })
```

### v1.0 Signal Flow Model

All signal chains are **strictly linear**: Input → node → node → Output.
`let` bindings allow naming intermediate signals but codegen treats these as
sequential assignments to `signal_l` / `signal_r`. There is no graph divergence
or convergence — a single bus flows through the chain.

The SFG DAG is **acyclic** (enforced by `graph_validate()` → E0500). The Delay node
implements feedback internally via a ring buffer, not via a DAG back-edge.

---

## v1.1 Architecture Changes

### New Features and Their Pipeline Impact

| Feature | AST | IR (SFG) | Codegen | Sim |
|---------|-----|----------|---------|-----|
| Parallel signal paths | New syntax (split/mix) | **New**: fork/join topology in DAG | **New**: multi-bus emit | **Modified**: already sums predecessors |
| Feedback mechanism | New syntax (feedback node or edge annotation) | **New**: FeedbackNode with delay | **New**: atomic read-before-write emit | **Modified**: DelayBuffer already present |
| Multi-waveform LFO | New DspNode variant | **New**: LfoNode | **New**: per-waveform LFO codegen | **New**: fundsp lfo() mapping |
| Envelope follower | New DspNode variant | **New**: FollowerNode | **New**: afollow(a,r) codegen | **New**: fundsp afollow() mapping |
| Allpass filter | New FilterMode variant | **Modified**: FilterMode enum | **Modified**: biquad coefficients | **New**: fundsp allpass_hz() mapping |
| Waveshaper | New DspNode variant | **New**: WaveshaperNode | **New**: tanh/soft-clip codegen | **New**: fundsp shape() mapping |
| DC blocker | New DspNode variant | **New**: DcBlockerNode | **New**: first-order IIR codegen | **New**: fundsp dcblock() mapping |
| Noise generator | New DspNode variant | **New**: NoiseNode | **New**: LFSR or white noise codegen | **New**: fundsp noise() mapping |
| AU + CLAP format output | None | None | **New**: emit_clap_exports(), emit_au_note | **None** |
| RT-safety enforcement | None (annotations reserved) | **New**: validation pass | **Modified**: assert_no_alloc wrapping | None |
| raw_dsp escape hatch | **New**: RawDspBlock top-level item | **New**: OpaqueNode | **New**: verbatim emit | **Modified**: passthrough |
| Latency declaration | **New**: ParamDecl extension or keyword | **New**: graph metadata field | **New**: CLAP latency constant | None |

---

## Component Boundaries — What Changes vs What Doesn't

### sequins-lexer (NO CHANGE)
Token vocabulary already covers the DSL surface. New keywords (`lfo`, `follow`,
`shape`, `noise`, `raw_dsp`, `feedback`, `latency`, `allpass`) must be added to
the logos `Token` enum. Lexer logic itself is untouched — logos handles the rest.

**Modified files:**
- `crates/sequins-lexer/src/token.rs` — add new Token variants

### sequins-parser (MODIFIED)
Grammar rules must be added for every new DSP node and top-level construct.
chumsky parsers compose cleanly — add new `DspNode` variants to `ast.rs` and
new match arms to the parser.

**Modified files:**
- `crates/sequins-parser/src/ast.rs` — new DspNode variants, new top-level items
- `crates/sequins-parser/src/parser.rs` — new grammar rules

**New DspNode variants needed:**
```rust
DspNode::LfoCall { waveform: LfoWaveform, args: Vec<(String, ChainExpr)>, span }
DspNode::FollowerCall { args: Vec<(String, ChainExpr)>, span }  // attack/release
DspNode::WaveshaperCall { mode: WaveshaperMode, span }          // tanh, softclip, hardclip
DspNode::DcBlockerCall { span }
DspNode::NoiseCall { kind: NoiseKind, span }                    // white, pink
DspNode::AllpassCall { args: Vec<(String, ChainExpr)>, span }  // freq, q
DspNode::FeedbackRef { target: String, span }                  // reference to named bus as feedback
DspNode::MixCall { args: Vec<ChainExpr>, span }                // sum multiple busses
```

**New top-level items needed:**
```rust
TopLevelItem::RawDsp(RawDspBlock)    // escape hatch: verbatim Rust in process body
TopLevelItem::Latency(LatencyDecl)  // static latency declaration
```

**New enums needed:**
```rust
enum LfoWaveform { Sine, Triangle, Square, Saw }   // separate from Waveform — LFO context
enum WaveshaperMode { Tanh, SoftClip, HardClip }
enum NoiseKind { White, Pink }
```

**Parallel signal syntax design:**
```
// Split: let dry = input
// Merge: mix(dry, wet) -> output
let dry = input
let wet = input -> filter lp(freq: cutoff, q: 0.707)
mix(dry, wet, mix_ratio: mix) -> output
```
This maps cleanly onto the existing `LetBinding` + new `DspNode::MixCall`.

### sequins-types (MODIFIED)
Type checker must validate new constructs:
- `raw_dsp` blocks: pass through verbatim (no type checking of Rust content)
- `latency` declarations: must be a positive integer literal
- `mix()` calls: all inputs must be signal buses
- `feedback` references: target bus must be declared before the feedback node

**Modified files:**
- `crates/sequins-types/src/checker.rs` — validation for new node kinds and top-level items

**New error codes needed:**
```
E0320  feedback target bus not found
E0321  raw_dsp block contains disallowed content (future: sandboxing)
E0322  latency must be a non-negative integer literal
```

### sequins-ir (MODIFIED — most significant changes)

The SFG DAG currently assumes a single-bus linear chain. Parallel paths require
the DAG to express **fork** (one node → multiple successors) and **join** (multiple
nodes → one node). The existing petgraph `StableDiGraph<SfgNode, ()>` handles
arbitrary fan-out and fan-in already — this is purely an IR node and lowering
change, not a graph structure change.

**New SfgNode variants:**

```rust
SfgNode::Lfo(LfoNode {
    waveform: LfoWaveform,
    rate_param: String,   // Hz
    span: SimpleSpan,
})

SfgNode::Follower(FollowerNode {
    attack_param: String,   // ms
    release_param: String,  // ms
    span: SimpleSpan,
})

SfgNode::Waveshaper(WaveshaperNode {
    mode: WaveshaperMode,
    drive_param: Option<String>,  // None = unity drive
    span: SimpleSpan,
})

SfgNode::DcBlocker {
    span: SimpleSpan,
}

SfgNode::Noise(NoiseNode {
    kind: NoiseKind,
    span: SimpleSpan,
})

SfgNode::Allpass(AllpassNode {
    freq_param: String,
    q_param: Option<String>,
    q_literal: Option<f32>,
    span: SimpleSpan,
})

SfgNode::Mixer {
    // Fan-in node: N predecessors → 1 output
    // Predecessors provide signals to sum (with optional per-input weights)
    weights: Vec<Option<String>>,  // per-input mix weight param names
    span: SimpleSpan,
}

SfgNode::Feedback(FeedbackNode {
    // Reads from a named bus from a *previous block*
    // The delay is implicit: 1 sample (the DAG still remains acyclic)
    // Codegen emits: read from prev_cycle_signal_l/r, write for next cycle
    source_binding: String,
    span: SimpleSpan,
})

SfgNode::RawDsp(RawDspNode {
    // Verbatim Rust code injected into the process body
    code: String,
    span: SimpleSpan,
})
```

**Feedback topology — key design decision:**

The existing `graph_validate()` enforces no DAG cycles (E0500). True feedback
(signal looping back) requires a deliberate 1-sample delay break. The recommended
approach: `FeedbackNode` is a special source that reads from a `prev_*` field set
at the end of the previous process block call. This keeps the DAG acyclic while
enabling feedback routing. The Delay node already uses this model internally.

```
// .sqns source:
let fb_signal = input -> filter lp(freq: 800, q: 0.7)
let with_feedback = mix(fb_signal, feedback(fb_out, amount: fb_gain))
with_feedback -> output
// FeedbackNode reads self.fb_out_prev_l/r and writes self.fb_out_l/r for next block

// DAG shape: Input → Filter → Mixer → Output
//                   ↑
//             FeedbackNode (source — reads prev state field)
```

**SfgGraph metadata additions:**

```rust
pub struct SfgGraph {
    // ... existing fields ...
    pub latency_samples: u32,         // declared latency (default 0)
    pub has_raw_dsp: bool,            // true if any RawDspNode present
}
```

**Modified files:**
- `crates/sequins-ir/src/node.rs` — new SfgNode variants + supporting structs/enums
- `crates/sequins-ir/src/graph.rs` — new SfgGraph metadata fields
- `crates/sequins-ir/src/lower.rs` — new lowering arms for all new DspNode variants
- `crates/sequins-ir/src/validate.rs` — new RT-safety validation pass (E0320-E0322)

**New validation pass in validate.rs:**

```rust
// RT-safety: scan for heap allocation patterns in raw_dsp blocks
// (static analysis: Vec::new(), String::new(), Box::new() in raw_dsp content)
pub fn rt_safety_validate(graph: &SfgGraph) -> DiagnosticBag
```

### sequins-codegen (MODIFIED — most new code)

The codegen currently emits a single linear signal chain (`signal_l`, `signal_r`
mutated in place). Parallel paths require **named signal buses** emitted as local
variables in the process body.

**Pattern shift for parallel paths:**

v1.0 (linear):
```rust
let mut signal_l = *out_l;
let mut signal_r = *out_r;
signal_l = lowpass(signal_l, freq, q);
signal_r = lowpass(signal_r, freq, q);
*out_l = signal_l;
```

v1.1 (parallel):
```rust
let mut bus_dry_l = *out_l;
let mut bus_dry_r = *out_r;
let mut bus_wet_l = bus_dry_l;
let mut bus_wet_r = bus_dry_r;
bus_wet_l = lowpass(bus_wet_l, freq, q);
bus_wet_r = lowpass(bus_wet_r, freq, q);
let signal_l = bus_dry_l * (1.0 - mix_val) + bus_wet_l * mix_val;
let signal_r = bus_dry_r * (1.0 - mix_val) + bus_wet_r * mix_val;
*out_l = signal_l;
```

**Codegen must track:** which SFG nodes belong to which named bus, and emit bus
variable declarations for each `let` binding in the process block. This requires
the codegen to walk the SFG with awareness of signal bus names, not just the
topological schedule.

**New emit functions needed in emit.rs:**

```rust
fn emit_lfo_node(n: &LfoNode, sample_rate_expr: &str) -> String
fn emit_follower_node(n: &FollowerNode) -> String
fn emit_waveshaper_node(n: &WaveshaperNode) -> String
fn emit_dcblocker_node() -> String
fn emit_noise_node(n: &NoiseNode) -> String
fn emit_allpass_node(n: &AllpassNode) -> String
fn emit_mixer_node(n: &MixerNode, input_buses: &[&str]) -> String
fn emit_feedback_node(n: &FeedbackNode) -> String
fn emit_raw_dsp_node(n: &RawDspNode) -> String
```

**New state fields (auto-added per node type):**

```rust
// LFO: phase accumulator (same pattern as Oscillator)
lfo_phase: f32,

// Feedback: previous-cycle bus values (per named feedback source)
{source_name}_prev_l: f32,
{source_name}_prev_r: f32,

// DC Blocker: 1-pole filter state per channel
dcblock_x1_l: f32, dcblock_y1_l: f32,
dcblock_x1_r: f32, dcblock_y1_r: f32,

// Allpass: 2nd-order biquad state (reuse existing biquad state fields)
// NOTE: if both Filter and Allpass present, need separate state fields per node
// Recommendation: prefix state fields with node index: ap0_x1_l, ap0_x2_l ...
// This is the main state naming change needed across Filter/Allpass/DCBlocker
```

**CLAP format output — template.rs:**

Add `nih_export_clap!(PluginName)` to the generated lib.rs. The `ClapPlugin` trait
requires:
```rust
impl ClapPlugin for PluginName {
    const CLAP_ID: &'static str = "com.sequins.{crate_name}";
    const CLAP_DESCRIPTION: Option<&'static str> = None;
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::AudioEffect];
}
```

Then append `nih_export_clap!(PluginName);` alongside `nih_export_vst3!`.

**AU format:** nih-plug does NOT support AU. AU requires Apple's proprietary SDK
and Objective-C bridging — not in nih-plug's scope. The milestone description's
"AU format" should be interpreted as: generate both CLAP + VST3 (the two open
formats), not literal Audio Units. If AU is genuinely required, a separate
framework like `vst3-sys` + AU SDK bridging would be a multi-month effort that
would require a new crate entirely outside the current pipeline.
**Confidence: HIGH** — verified directly from nih-plug README and documentation.

**Latency declaration — generated code:**

```rust
impl Plugin for PluginName {
    // ... existing constants ...
    fn latency(&self) -> u32 { {latency_samples} }
}
// CLAP: nih-plug's ClapPlugin automatically reports latency via Plugin::latency()
// VST3: nih-plug's Vst3Plugin wrapper reads Plugin::latency() as well
```

**RT-safety enforcement — generated code:**

Use `assert_no_alloc` crate. The generated Cargo.toml gains a dependency:
```toml
[dependencies]
assert_no_alloc = { version = "0.2", features = ["warn_release"] }
```

The process() function body is wrapped:
```rust
fn process(&mut self, buffer: &mut Buffer, ...) -> ProcessStatus {
    assert_no_alloc(|| {
        // ... existing process body ...
    });
    ProcessStatus::Normal
}
```

In debug builds this aborts on any allocation in the process callback.
In release builds the `warn_release` feature prints a warning instead of aborting.

**Modified files:**
- `crates/sequins-codegen/src/emit.rs` — new node emit functions, parallel bus emit, CLAP impl
- `crates/sequins-codegen/src/template.rs` — CLAP export macro, assert_no_alloc dep, latency

### sequins-sim (MODIFIED — minimal)

The existing `SfgInterpreter::simulate()` already handles multi-predecessor signal
summing via `graph.predecessors(idx)`. New SfgNode variants need new `process_node`
arms, mapping to fundsp equivalents:

```rust
SfgNode::Lfo(n) => {
    // fundsp: lfo(|t| waveform(t * n.rate)) or sine_hz/saw_hz/etc
    // Same pattern as Oscillator
}
SfgNode::Follower(n) => {
    // fundsp: afollow(attack_s, release_s)
}
SfgNode::Waveshaper(n) => {
    // fundsp: shape(mode) or tanh() directly
}
SfgNode::DcBlocker { .. } => {
    // fundsp: dcblock()
}
SfgNode::Noise(n) => {
    // fundsp: noise() or pink()
}
SfgNode::Allpass(n) => {
    // fundsp: allpass_hz(freq, q)
}
SfgNode::Mixer(n) => {
    // Sum all predecessor signals with weights — already handled by predecessors() summing
    // Mixer node just applies per-input weight scaling before the implicit sum
}
SfgNode::Feedback(n) => {
    // Track prev-cycle value in SfgInterpreter state
    // Requires SfgInterpreter to become stateful (currently stateless)
}
SfgNode::RawDsp(_) => {
    // Cannot simulate raw DSP — emit pass-through or panic with clear message
}
```

**Feedback simulation requires SfgInterpreter to become stateful:**
Currently `SfgInterpreter::simulate()` builds fresh fundsp units per call. For
feedback, a `prev_cycle: HashMap<NodeIndex, Vec<f32>>` field is needed, updated
at the end of each simulate() call. This is a contained change to interpreter.rs.

**Modified files:**
- `crates/sequins-sim/src/interpreter.rs` — new process_node arms, stateful feedback tracking

---

## Component Dependency Graph

```
sequins-diagnostics    (no changes)
       |
sequins-lexer          (add Token variants)
       |
sequins-parser         (add DspNode variants, grammar rules)
       |
sequins-types          (add validation for new constructs)
       |
sequins-ir             (add SfgNode variants, lowering, RT-safety validate)
      / \
     /   \
sequins-codegen    sequins-sim
(CLAP, parallel,   (new node arms,
 RT-safety wrap,    stateful feedback)
 new nodes)
     |
sequins-cli        (no changes to build.rs — cargo xtask handles multi-format)
```

---

## Architectural Patterns

### Pattern 1: Linear Bus Emit (v1.0 — unchanged for simple chains)

**What:** A single `signal_l` / `signal_r` pair mutated in place through all nodes.
**When to use:** Any chain with no `let` bindings and no `mix()` calls.
**Trade-off:** Simple codegen but cannot express parallel paths.

```rust
// Emitted for: input -> filter lp(freq: cutoff, q: 0.7) -> output
for channel_samples in buffer.iter_samples() {
    let mut ch_iter = channel_samples.into_iter();
    let out_l = ch_iter.next().unwrap();
    let out_r = ch_iter.next().unwrap();
    let mut signal_l = *out_l;
    let mut signal_r = *out_r;
    // ... filter biquad ...
    *out_l = signal_l;
    *out_r = signal_r;
}
```

### Pattern 2: Named Bus Emit (v1.1 — for parallel paths)

**What:** Each `let` binding in the process block becomes a named `bus_{name}_l/r`
pair. The `mix()` node sums multiple buses with weights. The final Output reads
from the last bus.
**When to use:** Any process block with `let` bindings and/or `mix()` calls.
**Trade-off:** More generated code, but direct representation of user intent.

```rust
// Emitted for:
//   let dry = input
//   let wet = input -> filter lp(freq: cutoff, q: 0.7)
//   mix(dry, wet, mix_ratio: mix) -> output
for channel_samples in buffer.iter_samples() {
    let mut ch_iter = channel_samples.into_iter();
    let out_l = ch_iter.next().unwrap();
    let out_r = ch_iter.next().unwrap();

    // bus: dry
    let bus_dry_l = *out_l;
    let bus_dry_r = *out_r;

    // bus: wet
    let mut bus_wet_l = *out_l;
    let mut bus_wet_r = *out_r;
    // ... filter biquad applied to bus_wet_l/r ...

    // mix node
    let mix_val = self.params.mix.smoothed.next();
    let signal_l = bus_dry_l * (1.0 - mix_val) + bus_wet_l * mix_val;
    let signal_r = bus_dry_r * (1.0 - mix_val) + bus_wet_r * mix_val;

    *out_l = signal_l;
    *out_r = signal_r;
}
```

### Pattern 3: 1-Sample Feedback (v1.1 — for feedback routing)

**What:** Feedback nodes read from state fields written at the end of the previous
process block execution. The DAG remains acyclic because the feedback path crosses
block boundaries.
**When to use:** Any `feedback(bus_name, amount: param)` call.
**Trade-off:** 1-sample latency in the feedback path (unavoidable for RT-safety).
This is the standard approach — JUCE, Max/MSP, and all block-based DAWs use it.

```rust
// State fields (auto-added when feedback node present):
// fb_wet_prev_l: f32,
// fb_wet_prev_r: f32,

// Emitted for: feedback(wet, amount: fb_gain)
let fb_signal_l = self.fb_wet_prev_l;
let fb_signal_r = self.fb_wet_prev_r;
// ... use fb_signal_l/r in processing ...
// At end of process block, update:
self.fb_wet_prev_l = bus_wet_l;
self.fb_wet_prev_r = bus_wet_r;
```

### Pattern 4: Per-Node State Field Namespacing (v1.1 — addresses state field collision)

**What:** State fields are prefixed with a node index or role prefix rather than
a generic type prefix. This allows multiple instances of the same node type.
**When to use:** Any plugin with more than one Filter, Allpass, or DCBlocker node.
**Current problem:** v1.0 has a single set of `biquad_x1_l` etc. fields — two
filter nodes would collide.
**Solution:** Name fields by node position in schedule: `n0_biquad_x1_l`,
`n1_biquad_x1_l`. Or by user-visible name if the node was assigned to a `let`.

```rust
// For: let hp = input -> filter hp(freq: hpf_freq, q: 0.7)
//      let lp_out = hp -> filter lp(freq: lpf_freq, q: 0.7)
// Emit:
let mut n0_biquad_x1_l = self.n0_biquad_x1_l; // HP filter state
let mut n1_biquad_x1_l = self.n1_biquad_x1_l; // LP filter state
```

This is the most significant internal codegen refactor in v1.1. It replaces the
current flat state field names with indexed ones.

### Pattern 5: Raw DSP Escape Hatch (v1.1)

**What:** A `raw_dsp { ... }` top-level block contains verbatim Rust code that is
injected literally into the plugin struct's impl block or process body.
**When to use:** When the .sqns DSL cannot express a required DSP algorithm.
**Trade-off:** Bypasses type safety, RT-safety checking, and sim compatibility.
The codegen emits the block verbatim with a clear comment boundary.

```rust
// In generated lib.rs:
// --- BEGIN raw_dsp (user-provided, unverified) ---
{raw_dsp content}
// --- END raw_dsp ---
```

---

## Data Flow Changes for Parallel Paths

### Current (v1.0) Data Flow

```
ChainExpr [ Input -> Filter -> Delay -> Output ]
                        |
                    lower_chain_expr()
                        |
         SFG: Input → Filter → Delay → Output  (linear DAG)
                        |
                   schedule_connected_nodes()
                        |
         Codegen: signal_l/signal_r mutated in place
```

### v1.1 Data Flow (Parallel)

```
ProcessBlock {
  Let("dry", ChainExpr[Input])
  Let("wet", ChainExpr[Input -> Filter -> Delay])
  Chain(MixCall([ParamRef("dry"), ParamRef("wet")], mix_ratio: "mix") -> Output)
}
                        |
                    lower_with_process()
                        |
SFG:  Input ──────────────────────────────────┐
        │                                     │
      [dry binding: Input node, idx=0]        │
        │                                     │
      Input → Filter → Delay                  │
      [wet binding: Delay node, idx=3]        │
                     │                        │
                   Mixer ←─────────────────────┘
                     │
                   Output

(petgraph already handles fan-out and fan-in with no code changes)
                        |
                  schedule() → [Input, Filter, Delay, Input, Mixer, Output]
                  (Input appears twice if both branches start from input)
                        |
         Codegen: named bus variables, weighted sum at Mixer
```

**Key insight:** petgraph's `StableDiGraph` already supports fork/join topology.
The only change needed is in `lower_with_process()` to connect multiple chain
head nodes back to the same source (Input node reuse), and in codegen to emit
named bus variables instead of a single `signal_l/r`.

**Input node deduplication:** Currently `lower_chain_expr()` creates a new
`SfgNode::Input` node per `input` reference. For parallel paths where two chains
both start from `input`, they should share a single Input node. The lowering step
must deduplicate: if a binding map entry `"input"` already exists, reuse its index.

---

## Build Order for v1.1 Features

Dependencies determine the order. Each layer can only be built after the layer
below it compiles and passes tests.

### Tier 1: Foundation (no dependencies between items — can parallelize)

1. **Lexer token additions** (`sequins-lexer`) — add token variants for `lfo`,
   `follow`, `shape`, `allpass`, `dcblock`, `noise`, `mix`, `feedback`, `raw_dsp`,
   `latency`. No downstream impact until parser uses them.

2. **AST node additions** (`sequins-parser`) — add `DspNode` variants, new enums
   (`LfoWaveform`, `WaveshaperMode`, `NoiseKind`), `RawDspBlock`, `LatencyDecl`.
   Parser grammar rules for each. Tests: snapshot tests for each new construct.

### Tier 2: IR (depends on Tier 1)

3. **SfgNode additions** (`sequins-ir/node.rs`) — new variants matching new DspNode
   variants. No logic yet.

4. **Lowering additions** (`sequins-ir/lower.rs`) — new `lower_chain_expr` match
   arms for each new DspNode variant. Input node deduplication for parallel paths.
   **This is where parallel topology becomes real in the DAG.**

5. **State field namespacing** (`sequins-ir` + `sequins-codegen`) — refactor state
   field naming from flat (`biquad_x1_l`) to indexed (`n{idx}_biquad_x1_l`).
   This is a breaking change to the generated code — do it before adding more nodes.

6. **SfgGraph metadata** (`sequins-ir/graph.rs`) — add `latency_samples`, `has_raw_dsp`.

### Tier 3: Validation (depends on Tier 2)

7. **RT-safety validate pass** (`sequins-ir/validate.rs`) — scan for allocating
   patterns in `raw_dsp` blocks, validate feedback target names exist.

8. **Type checker additions** (`sequins-types/checker.rs`) — validate new node
   kinds, `latency` declarations, `mix()` argument count/type.

### Tier 4: Codegen (depends on Tier 2, Tier 3)

9. **Parallel bus codegen** (`sequins-codegen/emit.rs`) — emit named bus variables.
   This is the largest single implementation task. Requires understanding SFG
   binding structure and mapping it to variable names.

10. **New node emit functions** — one per new SfgNode variant. Each is self-contained:
    write the emit function, write a fixture .sqns, verify generated code compiles.

11. **CLAP export** (`sequins-codegen/template.rs` + `emit.rs`) — add `ClapPlugin`
    impl and `nih_export_clap!` to the generated project.

12. **RT-safety wrapping** (`sequins-codegen/emit.rs`) — wrap process body in
    `assert_no_alloc(|| { ... })`. Add `assert_no_alloc` to generated Cargo.toml.

13. **Latency constant** (`sequins-codegen/emit.rs`) — emit `fn latency()` override
    when `latency_samples > 0`.

### Tier 5: Sim (depends on Tier 2, parallel with Tier 4)

14. **New sim arms** (`sequins-sim/interpreter.rs`) — one per new SfgNode variant,
    using fundsp equivalents. Stateful feedback tracking.

---

## Integration Points Between New and Existing Components

| Integration Point | Existing Code | Change Required |
|-------------------|---------------|-----------------|
| Lexer → Parser | `Token` enum | Add new token variants before grammar rules |
| Parser → Types | `DspNode` enum in AST | Add variants; checker must handle or passthrough |
| Types → IR | `TypedAst::process` | No structural change; new DspNode variants lowered |
| IR → Codegen | `SfgGraph::schedule_connected_nodes()` | Node variants drive new emit arms |
| IR → Sim | `SfgGraph::schedule()` + `predecessors()` | No structural change; new variants need process_node arms |
| IR → IR | `lower_chain_expr()` binding deduplication | Input node reuse for parallel paths |
| Codegen → Generated Cargo | `template.rs` | Add assert_no_alloc dep, CLAP dep already in nih-plug |
| Codegen → Generated lib.rs | `emit_plugin()` | CLAP trait impl + export macro |

---

## Anti-Patterns to Avoid

### Anti-Pattern 1: State Field Name Collision

**What people do:** Add new stateful nodes (`allpass`, `dcblock`, `lfo`) using the
same flat naming convention as v1.0 (`biquad_x1_l`, `osc_phase`).
**Why it's wrong:** Two filters in one process block → two sets of biquad state →
name collision → generated code doesn't compile.
**Do this instead:** Refactor state field naming to use schedule index prefix
(`n{idx}_biquad_x1_l`) BEFORE adding any new stateful nodes. This is Tier 2
step 5 and must not be skipped.

### Anti-Pattern 2: Back-Edge Feedback in the DAG

**What people do:** Add a directed edge from a downstream node back to an upstream
node to represent signal feedback.
**Why it's wrong:** `graph_validate()` (E0500) correctly rejects this. `schedule()`
panics on cycles. More fundamentally, a true DAG cycle is not schedulable.
**Do this instead:** Use `FeedbackNode` with prev-cycle state fields. The DAG
remains acyclic; feedback crosses block boundaries via struct fields.

### Anti-Pattern 3: Reinventing Parallel Processing with Separate Interpreters

**What people do:** Create a second `SfgGraph` or `SfgInterpreter` for the "dry"
signal path.
**Why it's wrong:** Massive duplication, inconsistent parameter application, breaks
the single-graph invariant that codegen and sim both rely on.
**Do this instead:** Express parallel paths as fork/join within the single DAG.
The existing `predecessors()` summing in sim already handles fan-in correctly.

### Anti-Pattern 4: AU Format via nih-plug

**What people do:** Try to emit AU plugins by adding `nih_export_au!` or similar.
**Why it's wrong:** nih-plug does not support AU. The macro doesn't exist.
**Do this instead:** Treat "AU + CLAP" in the milestone as "add CLAP alongside
existing VST3". AU support would require a completely separate Objective-C/Swift
bridging layer outside the current stack — scope it to a future milestone.

### Anti-Pattern 5: RT-Safety Check Only in Debug

**What people do:** Use `#[cfg(debug_assertions)]` to wrap the no-alloc assertion.
**Why it's wrong:** Release builds in DAWs are where glitches actually happen. The
`warn_release` feature of `assert_no_alloc` provides a non-aborting warning in
release that preserves safety visibility without crashing the host.
**Do this instead:** Use `assert_no_alloc` with `features = ["warn_release"]` so
both debug (abort) and release (warn) modes get coverage.

---

## Scaling Considerations

This is a compiler, not a server — "scaling" means handling larger .sqns files
and more complex plugin graphs, not concurrent users.

| Scale | Architecture Adjustments |
|-------|--------------------------|
| Single-chain plugins (current) | Linear bus emit, flat state fields — already works |
| 2-4 parallel paths | Named bus emit, indexed state fields — v1.1 target |
| 10+ parallel paths | State field count grows linearly; no architectural change needed |
| Many filters (>5) | Indexed state field naming handles it without change |
| `raw_dsp` with complex code | Verbatim emit; compilation time dominated by cargo, not codegen |

The petgraph DAG has no meaningful upper bound on node count for plugin-scale graphs.
The generated Rust code size grows linearly with graph size. cargo build time is
the practical ceiling.

---

## Sources

- Direct codebase reading — all source files in `crates/` at revision `83bbf36`
- nih-plug README (verified 2026-02-17): VST3 + CLAP only, no AU support
  https://github.com/robbert-vdh/nih-plug
- nih-plug ClapPlugin trait docs (verified 2026-02-17):
  https://nih-plug.robbertvanderhelm.nl/nih_plug/plugin/clap/trait.ClapPlugin.html
- assert_no_alloc docs (verified 2026-02-17):
  https://docs.rs/assert_no_alloc
- fundsp hacker module (verified 2026-02-17) — allpass_hz, dcblock, shape, afollow, lfo, noise:
  https://docs.rs/fundsp/latest/fundsp/hacker/index.html

---
*Architecture research for: Sequins v1.1 — Ship-Ready Language*
*Researched: 2026-02-17*
