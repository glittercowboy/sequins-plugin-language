# Phase 4: DSP Stdlib + Reference Plugin — Research

**Researched:** 2026-02-17
**Domain:** Sequins DSL extension, nih-plug parameter codegen, fundsp DSP primitives, SFG IR expansion
**Confidence:** HIGH (fundsp API verified from docs.rs + source; nih-plug API verified from official docs + working codebase; codebase read directly)

---

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Parameter syntax
- Typed declaration style: `param freq: Hz = 440 [20..20000]` — type-first, value separate
- Display names auto-derived from identifier: `cutoff_freq` shows as "Cutoff Freq" in DAW; optional override with `param cutoff_freq "Cutoff": Hz = 1000`
- Implicit smart scaling by unit type: Hz gets log scaling, dB gets linear, ms gets log — no explicit `log`/`linear` annotation needed
- Parameter groups with nesting: `envelope { param attack: ms = 10 [1..1000] ... }` — groups params visually in .sqns AND in DAW UI

#### DSP primitive behavior
- **Biquad filter:** Mode fixed per instance, not a runtime parameter. `filter lp(freq: 1000, q: 0.7)` — no mode-switching artifacts, AI declares intent clearly
- **Delay line:** Feedback with safety cap at 0.99. `delay(time: 500ms, feedback: 0.5)` — musically useful repeating echoes, no runaway risk
- **Oscillator:** Four waveforms in v1: sine, saw, square, triangle. `osc sine(freq: 440)` / `osc saw(freq: 440)` — mode fixed per instance like filters
- **ADSR envelope:** Fixed standard exponential curves, no configurable curve shape. `adsr(attack: 10ms, decay: 100ms, sustain: 0.7, release: 200ms)` — sounds correct out of the box

#### Signal routing
- `->` chains for sequential processing: `input -> filter lp(freq: 1000) -> gain(0.8) -> output`
- Split/mix syntax for parallel chains: `input -> split { dry: gain(0.5), wet: delay(500ms) -> gain(0.5) } -> output` — explicit named branches
- Auto stereo handling: stereo by default (matches I/O declaration), mono primitives auto-expand. Explicit L/R only when needed: `channel { left: ..., right: ... }`
- Named buses with let bindings: `let compressed = input -> compressor(...)` — reusable signal references, prevents DSP duplication
- Top-to-bottom section layout: `params { ... }` then `process { input -> ... -> output }` — reads like a document, AI generates in logical order

#### Reference plugin
- **Plugin:** SequinsPingPong — stereo ping-pong delay with LP filter in feedback path
- Exercises nearly every v1 feature: params, filter, delay with feedback, stereo routing (L/R alternating), split/mix for dry/wet
- LP filter in feedback path so repeats progressively lose high end — professional sound, not sterile digital echo
- Lightly commented .sqns source: brief section comments, code speaks for itself

### Claude's Discretion
- Exact interpolation method for delay line (linear vs allpass)
- Specific exponential curve constants for ADSR
- Denormal protection strategy (FTZ/DAZ) in feedback paths
- How `let` bindings interact with the SFG IR internally
- Exact auto-stereo expansion rules for each primitive

### Deferred Ideas (OUT OF SCOPE)
None — discussion stayed within phase scope
</user_constraints>

---

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| LANG-03 | Plugin can declare parameters with type, range, default, and unit | `param freq: Hz = 440 [20..20000]` parses to `ParamDecl` AST node; lowering produces `FloatParam::new(...)` with `FloatRange::Skewed`+`.with_unit(" Hz")` in codegen |
| LANG-04 | Signal chain uses `->` operator to route audio | Arrow token (`->`) added to lexer; `process { ... }` block with chain expression parser maps to ordered edge list in SFG DAG |
| LANG-07 | Parameter declarations are self-documenting | Display name derived from snake_case ident; optional string override; unit type in param declaration; groups surfaced via `#[nested(group = "...")]` in generated code |
| DSP-02 | Built-in biquad filter with mode switch (LP/HP/BP/notch) | fundsp `lowpass_hz(f, q)` / `highpass_hz(f, q)` / `bandpass_hz(f, q)` / `notch_hz(f, q)` — mode fixed per instance via `SfgNode::Filter { mode }` variant |
| DSP-03 | Built-in delay line primitive | fundsp `delay(t)` (fixed, seconds) for fixed delays; feedback loop via explicit `feedback` field; `tap(min, max)` for variable delay — implementation choice is Claude's discretion |
| DSP-04 | Built-in sine oscillator primitive | fundsp `sine()` (freq input), `saw()`, `square()`, `triangle()` — all take frequency as first input |
| DSP-05 | Built-in ADSR envelope primitive | fundsp `adsr_live(a, d, s, r)` — attack/decay/release in seconds, sustain in 0..1; gate input > 0.0 triggers, <= 0.0 releases |
| POC-01 | One complete reference plugin (effect) built in Sequins that loads and runs in a DAW | SequinsPingPong: stereo ping-pong delay with LP in feedback path — exercises all v1 features; compiled via existing `sequins build` + `sequins install` pipeline |
</phase_requirements>

---

## Summary

Phase 4 is the largest phase in the compiler. It has four distinct workstreams that must compose: (1) extend the Sequins grammar with `param`, `process`, and signal routing syntax, (2) expand the SFG IR to carry all five DSP primitive node types, (3) extend codegen to emit correct nih-plug FloatParam declarations and per-node process code, and (4) write the SequinsPingPong reference plugin in .sqns and verify it loads in Logic Pro.

The existing codebase is well-structured for this extension. The lexer already has reserved tokens for `param`, `filter`, `delay`, `osc`, `env` (E0400-E0404 reserved errors). The parser already has the two-stage `parser_raw()` + string-extraction pattern established for the test block grammar. The codegen already emits a complete nih-plug plugin with one hardcoded gain param. The SFG IR already has a petgraph `StableDiGraph<SfgNode, ()>` with a `schedule_nodes()` API. The simulation backend (`sequins-sim`) already has a `SfgInterpreter::simulate()` that maps `SfgNode::Gain` to fundsp's `mul()`.

The biggest architectural decision in Phase 4 is where the complexity lives. The route is: extend the IR `SfgNode` enum with `Filter`, `Delay`, `Oscillator`, `Envelope` variants (each carrying their runtime parameters), teach `lower()` to build these from the `process { }` block AST, teach codegen to emit the right nih-plug code for each node type, and teach `sequins-sim`'s interpreter to map each node type to the correct fundsp unit. This is additive — the gain path continues working unchanged.

**Primary recommendation:** Implement in this order: (1) param syntax (lexer→parser→types→IR→codegen), (2) process block routing (lexer→parser→IR edges→codegen), (3) DSP primitives in IR + sim (fundsp mapping), (4) reference plugin. Each step is independently testable via the existing snapshot test infrastructure.

---

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| fundsp | 0.23.0 | DSP simulation reference backend — biquad filters, delay, oscillators, ADSR | Already in workspace; provides all five primitive types; AudioUnit trait already integrated in sequins-sim |
| nih-plug | git (workspace) | VST3 codegen target — FloatParam, nested Params groups, smoother | Already the codegen target; FloatParam builder API verified from official docs |
| petgraph | 0.8 | SFG DAG — adding new SfgNode variants is additive | Already in workspace; StableDiGraph<SfgNode, ()> is the existing IR |
| chumsky | 0.12 | Parser combinators — adding new grammar rules for param + process + routing | Already in workspace; two-stage raw+string pattern established in Phase 3 |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| logos | 0.16 | Lexer — adding `->` token and unit keyword tokens | Already in workspace; new token variants are additive |
| insta | 1 | Snapshot testing of new AST nodes, codegen output | Already in workspace; all new parsers need snapshot coverage |
| fnv | 1.0 | VST3 class ID (already switched from DefaultHasher in Phase 3) | Already in workspace |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| fundsp fixed-mode filters `lowpass_hz(f, q)` | fundsp dynamic `lowpass()` with 3 inputs | Dynamic version takes audio+freq+Q as inputs — complex to drive from the interpreter. Fixed-mode `lowpass_hz(f, q)` is simpler and matches the locked decision (mode fixed per instance) |
| Linear delay interpolation (fundsp `tap_linear`) | Allpass interpolation | Allpass has no amplitude error but adds phase distortion; for a fixed-time ping-pong delay (non-modulated), linear interpolation is simpler and sounds correct. Allpass is overkill for non-pitch-shifting delays |
| fundsp `adsr_live()` for ADSR simulation | Custom exponential curve impl | `adsr_live()` is a tested reference; curve shape uses exponential segments internally matching the "exponential curves" locked decision |

---

## Architecture Patterns

### Recommended Project Structure Changes

```
crates/
├── sequins-lexer/src/
│   └── token.rs        # Add: Token::Arrow (->), Token::Hz, Token::Db, Token::Ms
│                       # Repurpose: Token::Param from reserved → active keyword
│
├── sequins-parser/src/
│   ├── ast.rs          # Add: ParamDecl, GroupDecl, ProcessBlock, ChainExpr, DspNode
│   └── parser.rs       # Add: param_decl(), process_block(), chain_expr(), dsp_node()
│
├── sequins-types/src/
│   └── checker.rs      # Remove E0400 (param now active); validate param values/ranges
│
├── sequins-ir/src/
│   ├── node.rs         # Add: SfgNode::Filter, Delay, Oscillator, Envelope variants
│   ├── lower.rs        # Extend: lower() reads process block + param decls from TypedAst
│   └── graph.rs        # Possibly: add pub fields for all param nodes (codegen access)
│
├── sequins-codegen/src/
│   ├── emit.rs         # Extend: emit params from ParamNode list; emit per-node process code
│   └── template.rs     # Possibly: update Cargo.toml template if new deps needed
│
└── sequins-sim/src/
    └── interpreter.rs  # Extend: map SfgNode::Filter/Delay/Oscillator/Envelope to fundsp units
```

### Pattern 1: Unit-to-FloatRange Mapping

The locked decision is: Hz → log scaling, dB → linear, ms → log. This maps to nih-plug's `FloatRange` and `SmoothingStyle`:

```rust
// Source: nih-plug official docs + verified from existing codebase emit.rs pattern
pub enum ParamUnit {
    Hz,
    Db,
    Ms,
    Linear,  // unitless ratio (e.g. feedback 0.0..1.0, Q factor)
}

impl ParamUnit {
    /// Map unit to nih-plug FloatRange.
    pub fn to_float_range(&self, min: f32, max: f32) -> String {
        match self {
            // Hz: Skewed range — log spacing feels natural on frequency knobs
            ParamUnit::Hz => format!(
                "FloatRange::Skewed {{ min: {min}, max: {max}, factor: FloatRange::skew_factor(-2.0) }}"
            ),
            // dB: Linear — equal spacing in dB is perceptually uniform
            ParamUnit::Db => format!("FloatRange::Linear {{ min: {min}, max: {max} }}"),
            // ms: Skewed — short times feel cramped with linear spacing
            ParamUnit::Ms => format!(
                "FloatRange::Skewed {{ min: {min}, max: {max}, factor: FloatRange::skew_factor(-2.0) }}"
            ),
            // Linear/ratio: Linear — feedback, Q, sustain level
            ParamUnit::Linear => format!("FloatRange::Linear {{ min: {min}, max: {max} }}"),
        }
    }

    /// Map unit to nih-plug with_smoother style.
    pub fn to_smoother(&self) -> &'static str {
        match self {
            ParamUnit::Hz | ParamUnit::Ms => "SmoothingStyle::Logarithmic(5.0)",
            ParamUnit::Db | ParamUnit::Linear => "SmoothingStyle::Linear(5.0)",
        }
    }

    /// The unit string shown in the DAW (space-prefixed per nih-plug convention).
    pub fn display_str(&self) -> &'static str {
        match self {
            ParamUnit::Hz => " Hz",
            ParamUnit::Db => " dB",
            ParamUnit::Ms => " ms",
            ParamUnit::Linear => "",
        }
    }
}
```

### Pattern 2: Display Name Derivation from snake_case

Locked decision: `cutoff_freq` → "Cutoff Freq". Implementation is straightforward:

```rust
/// Derive DAW display name from snake_case identifier.
/// "cutoff_freq" → "Cutoff Freq"
/// "attack" → "Attack"
fn derive_display_name(ident: &str) -> String {
    ident
        .split('_')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
```

### Pattern 3: Parameter Group Generation with #[nested(group = "...")]

Locked decision: `envelope { param attack: ms = 10 ... }` groups params in DAW UI. nih-plug's mechanism for this is `#[nested(group = "GroupName")]` on a nested Params struct.

Codegen must emit a separate struct for each group and nest it into the main Params struct:

```rust
// Source: nih-plug official docs — verified #[nested(group = "...")] attribute
//
// For: envelope { param attack: ms = 10 [1..1000]; param decay: ms = 100 [1..5000] }
// Emit:

#[derive(Params)]
pub struct SequinsPingPongEnvelopeParams {
    #[id = "attack"]
    pub attack: FloatParam,
    #[id = "decay"]
    pub decay: FloatParam,
    // ... etc
}

#[derive(Params)]
pub struct SequinsPingPongParams {
    #[id = "bypass"]
    pub bypass: BoolParam,

    // Top-level params (no group)
    #[id = "time"]
    pub time: FloatParam,

    // Nested group — appears as "Envelope" subtree in DAW
    #[nested(group = "Envelope")]
    pub envelope: SequinsPingPongEnvelopeParams,
}
```

**Critical:** The `#[id]` values must be stable across plugin versions. Once emitted and saved in a DAW project, changing an `#[id]` breaks preset recall. The ID is derived from the snake_case param name in .sqns — this is the contract.

### Pattern 4: SfgNode Extension for DSP Primitives

The existing `SfgNode` enum has `Gain(GainNode)` and `Output`. Phase 4 adds five new variants (plus retains Gain for backward compatibility):

```rust
// In sequins-ir/src/node.rs
pub enum SfgNode {
    // Phase 2/3 — retained as-is for codegen compatibility
    Gain(GainNode),
    Output { span: SimpleSpan },

    // Phase 4 — new DSP primitive variants
    Filter(FilterNode),
    Delay(DelayNode),
    Oscillator(OscillatorNode),
    Envelope(EnvelopeNode),

    // Phase 4 — signal routing helpers
    Split { branches: Vec<String>, span: SimpleSpan },
    Merge { branch_count: usize, span: SimpleSpan },
}

pub enum FilterMode { Lp, Hp, Bp, Notch }

pub struct FilterNode {
    pub mode: FilterMode,        // fixed at declaration time (locked decision)
    pub freq_param: String,      // parameter name for cutoff freq
    pub q_param: String,         // parameter name for Q
    pub span: SimpleSpan,
}

pub struct DelayNode {
    pub time_param: String,      // parameter name for delay time (ms)
    pub feedback_param: String,  // parameter name for feedback (0..0.99 safety cap)
    pub span: SimpleSpan,
}

pub struct OscillatorNode {
    pub waveform: Waveform,      // Sine, Saw, Square, Triangle — fixed at declaration
    pub freq_param: String,      // parameter name for frequency
    pub span: SimpleSpan,
}

pub enum Waveform { Sine, Saw, Square, Triangle }

pub struct EnvelopeNode {
    pub attack_param: String,
    pub decay_param: String,
    pub sustain_param: String,
    pub release_param: String,
    pub span: SimpleSpan,
}
```

### Pattern 5: fundsp Unit Construction for Each Primitive

The `SfgInterpreter` maps `SfgNode` variants to `Box<dyn AudioUnit>`. Here are the confirmed patterns:

```rust
// Source: fundsp prelude.rs docs.rs verified

// --- Filter (fixed mode, fixed freq/Q) ---
// lowpass_hz(freq, q) → An<FixedSvf<f32, LowpassMode<f32>>> implements AudioUnit
let filter_unit: Box<dyn AudioUnit> = match mode {
    FilterMode::Lp => Box::new(lowpass_hz(freq_hz, q)),
    FilterMode::Hp => Box::new(highpass_hz(freq_hz, q)),
    FilterMode::Bp => Box::new(bandpass_hz(freq_hz, q)),
    FilterMode::Notch => Box::new(notch_hz(freq_hz, q)),
};

// --- Delay line (fixed time in seconds) ---
// delay(t) takes time in SECONDS — convert from ms at construction
let delay_unit: Box<dyn AudioUnit> = Box::new(delay(time_ms / 1000.0));
// Note: delay(t) is a fixed delay. Feedback is implemented in the SFG topology
// (output of delay feeds back with a feedback gain node), not inside the delay unit.

// --- Oscillator (mode fixed per instance) ---
// sine()/saw()/square()/triangle() take frequency as INPUT signal (1 input, 1 output)
// sine_hz(f)/saw_hz(f)/etc take NO inputs, constant frequency (0 inputs, 1 output)
// For simulation: use constant(freq_hz) >> sine() pattern or sine_hz(freq_hz)
let osc_unit: Box<dyn AudioUnit> = match waveform {
    Waveform::Sine => Box::new(sine_hz(freq_hz)),
    Waveform::Saw => Box::new(saw_hz(freq_hz)),
    Waveform::Square => Box::new(square_hz(freq_hz)),
    Waveform::Triangle => Box::new(triangle_hz(freq_hz)),
};

// --- ADSR envelope ---
// adsr_live(a, d, s, r): a/d/r in SECONDS, s is sustain level 0..1
// Input: gate signal (>0.0 = attack/sustain, <=0.0 = release)
// Output: envelope level 0..1
let env_unit: Box<dyn AudioUnit> = Box::new(adsr_live(
    attack_ms / 1000.0,   // convert ms → seconds
    decay_ms / 1000.0,
    sustain_level,         // 0.0..1.0, no conversion needed
    release_ms / 1000.0,
));
```

**Critical:** All fundsp fixed-mode units (`lowpass_hz`, `sine_hz`, etc.) return `An<X>` where X implements `AudioUnit`. `Box::new(lowpass_hz(f, q))` gives `Box<dyn AudioUnit>` directly — no intermediate `An::new()` wrapper needed.

### Pattern 6: Feedback Loop Implementation for Delay

The locked decision is: feedback capped at 0.99. For the simulation backend, feedback is modeled as a cycle in the SFG with a feedback gain node. For codegen (nih-plug), it's modeled as a ring buffer with explicit read/write.

Simulation approach (sequins-sim — simple and correct):
```rust
// Feedback loop simulation: manual ring buffer — fundsp's delay() is stateful,
// but feedback requires routing output back to input, which fundsp's graph
// doesn't do natively without the feedback combinators.
// For Phase 4 simulation: implement a simple delay buffer struct directly.

struct DelayBuffer {
    buf: Vec<f32>,
    write_pos: usize,
}
impl DelayBuffer {
    fn new(delay_samples: usize) -> Self {
        Self { buf: vec![0.0; delay_samples.max(1)], write_pos: 0 }
    }
    fn process(&mut self, input: f32, feedback: f32) -> f32 {
        let read_pos = self.write_pos;
        let output = self.buf[read_pos];
        self.buf[self.write_pos] = input + output * feedback.min(0.99);
        self.write_pos = (self.write_pos + 1) % self.buf.len();
        output
    }
}
```

Codegen approach (nih-plug — real-time audio): The process body for a delay node emits a similar ring buffer as Rust code, with the feedback safety cap baked in.

### Pattern 7: Auto-Stereo Expansion Rules

Locked decision: stereo by default, mono primitives auto-expand. The expansion rule per primitive:

| Primitive | fundsp unit | Stereo expansion |
|-----------|-------------|-----------------|
| gain | `mul(v)` | Same gain node processes L and R in sequence (nih-plug's `iter_samples()` already handles this) |
| filter lp/hp/bp/notch | `lowpass_hz(f, q)` | Two independent filter instances (one per channel) — filters have state, must not share |
| delay | ring buffer | Two independent ring buffers (L and R) |
| osc | `sine_hz(f)` etc | Single mono output (sum into stereo at routing level) |
| adsr | `adsr_live(...)` | Single mono control signal (applied as amplitude to stereo signal) |

For codegen, stereo expansion means emitting two instances of the state-holding primitives (filter, delay) and applying the mono signal (osc, adsr) to both channels.

For the `channel { left: ..., right: ... }` explicit stereo block (needed for ping-pong): left and right chains are emitted as separate code paths.

### Pattern 8: SequinsPingPong — Reference Plugin .sqns Structure

The reference plugin must exercise nearly every v1 feature. Here is the target .sqns source (self-documenting, lightly commented):

```
plugin SequinsPingPong {
    input stereo
    output stereo
}

// Parameters
params {
    param time: ms = 400 [50..2000]
    param feedback: = 0.5 [0..0.99]
    param cutoff: Hz = 4000 [500..20000]
    param mix: = 0.5 [0..1]
}

// Signal path: stereo ping-pong delay with LP filter in feedback loop
process {
    // Dry signal preserved for wet/dry mix
    let dry = input

    // Left channel feeds right delay, right channel feeds left delay
    channel {
        left: input.left -> delay(time: time, feedback: feedback)
                         -> filter lp(freq: cutoff, q: 0.7)
        right: input.right -> delay(time: time, feedback: feedback)
                           -> filter lp(freq: cutoff, q: 0.7)
    }

    // Cross-feed: left output routes to right, right output routes to left
    let ping = channel { left: wet.right, right: wet.left }

    // Wet/dry mix
    input -> split {
        dry: gain(1.0 - mix)
        wet: ping -> gain(mix)
    } -> output
}
```

Note: The exact .sqns syntax may simplify based on what the parser supports at planning time. The critical semantic: LP filter in feedback path (each repeat loses high end), alternating L/R (the "ping-pong" character), clean dry/wet mix.

### Pattern 9: `->` Chain AST and Lowering to SFG Edges

The `process { }` block parses to a sequence of expressions connected by `->`. Each expression is either a DSP primitive instantiation or `input`/`output` terminals. Lowering converts these to SFG edges:

```
input -> filter lp(freq: cutoff, q: 0.7) -> delay(...) -> output
```
becomes:
```
SfgGraph edges: Input→Filter, Filter→Delay, Delay→Output
```

Each `->` creates a directed edge in the `StableDiGraph`. The process block has exactly one `output` terminal (the sink). Named `let` bindings (`let dry = input`) create a named handle to a node index in the graph — referenced later as a source in the chain.

### Anti-Patterns to Avoid

- **Sharing filter state between L and R channels:** Biquad filters are stateful (they have internal history). A single filter unit cannot process both channels. Always create two independent filter units for stereo audio.
- **Using fundsp `delay(t)` directly for feedback loops:** `delay(t)` is a feedforward fixed delay with no feedback input. Feedback requires either fundsp's `FeedbackUnit` wrapper or an explicit ring buffer in the simulation/codegen. The explicit ring buffer is clearer for code generation.
- **Emitting `#[id]` values with more than 6 chars:** nih-plug's documentation warns the ID should be "up to 6 characters." Use abbreviated IDs: `"freq"` not `"cutoff_frequency"`, `"fb"` not `"feedback"`, `"atk"` not `"attack"`. Breaking this silently drops parameters in some hosts.
- **Removing the GainNode / SfgNode::Gain:** Phase 4 does not remove the existing implicit gain — it adds `process { }` block parsing alongside the existing plugin body. The gain path continues working for existing .sqns files with no process block.
- **Storing ADSR times in ms in the SfgNode:** fundsp `adsr_live()` takes seconds. Always convert at the point of SfgInterpreter construction, not in the IR. The IR should store values in the declared unit (ms), and conversion happens at the boundary.
- **Auto-deriving FloatRange::skew_factor from unit alone:** The skew factor controls the curve shape within the range, not just log vs linear. `FloatRange::gain_skew_factor(min_db, max_db)` is the nih-plug helper for dB gain specifically. For Hz ranges, use `FloatRange::Skewed { factor: FloatRange::skew_factor(-2.0) }` which approximates logarithmic spacing. Verify these produce sensible knob behavior.

---

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Biquad filter math | Custom biquad with b0/b1/b2/a1/a2 coefficients | `fundsp::prelude32::lowpass_hz(f, q)` etc. | fundsp's SVF (state-variable filter) is numerically stable, handles frequency modulation gracefully, and is the same code path used for reference testing |
| Oscillator wavetable | Custom wavetable or Fourier synthesis | `fundsp::prelude32::sine_hz(f)`, `saw_hz(f)`, etc. | fundsp uses PolyBLEP for saw/square/triangle (bandlimited, no aliasing) — hand-rolled is hard to get right |
| ADSR curve shapes | Custom piecewise exponential | `fundsp::prelude32::adsr_live(a, d, s, r)` | adsr_live's exponential segments are battle-tested; the locked decision says "fixed exponential curves" which is exactly what fundsp provides |
| Display name derivation | Nothing — it's 5 lines of Rust | `snake_case.split('_').map(capitalize).join(" ")` | Actually just write this — but do it once in a `display_name_from_ident()` utility, not inline in codegen |
| Parameter ID stability | Random UUIDs or hash-based IDs | Derive `#[id]` from the snake_case param name (first 6 chars if needed) | The .sqns file IS the source of truth for param identity — changing the param name in .sqns is a breaking change by definition |
| Denormal protection | Manual FTZ/DAZ flag manipulation | Nothing — nih-plug handles this automatically | nih-plug documentation: "denormals have already been taken care of by NIH-plug" — explicit FTZ/DAZ is not needed in the process() body |

**Key insight:** The fundsp units used for simulation are exactly the right primitives for generating test oracles. The test oracle for `filter lp(freq: 1000, q: 0.7)` IS `fundsp::lowpass_hz(1000.0, 0.7)` — and the codegen output's biquad filter should produce numerically close results when cross-validated.

---

## Common Pitfalls

### Pitfall 1: nih-plug `#[id]` 6-Character Limit

**What goes wrong:** Parameter states fail to save/restore in some DAW hosts if the `#[id]` string is too long.

**Why it happens:** nih-plug docs state IDs should be "up to 6 characters." Some hosts silently truncate or reject longer IDs. The 6-char limit is documented but easy to overlook when deriving IDs from descriptive param names.

**How to avoid:** Define a deterministic 6-char ID derivation rule. Option: use the first 6 characters of the snake_case ident (truncate). Examples: `cutoff_freq` → `"cutoff"`, `attack` → `"attack"` (6 chars), `feedback` → `"feedba"`. Apply this consistently in codegen so there are no surprises.

**Warning signs:** Parameters don't restore on DAW project reload, but no compile error occurs. The bug is silent at build time.

### Pitfall 2: fundsp `_hz` Variants Take `f32` Not `f64`

**What goes wrong:** Type mismatch — `lowpass_hz(freq, q)` in `prelude32` expects `f32`. In Phase 3 research, we noted that `mul()` in `prelude32` takes `f32`. Confirmed: `prelude32` functions all operate in `f32`.

**Why it happens:** fundsp has `prelude` (f64) and `prelude32` (f32) variants. Since Phase 3 uses `prelude32`, all Phase 4 work should continue using `prelude32`.

**How to avoid:** `use fundsp::prelude32::*;` consistently in `sequins-sim`. Cast from `f64` storage (if used in IR) to `f32` at the fundsp call site.

**Warning signs:** Compiler error `expected f32, found f64` on filter/oscillator construction.

### Pitfall 3: Filter State Must Not Be Shared Between Stereo Channels

**What goes wrong:** A biquad filter built once and called with L then R samples produces incorrect results — the filter's internal history (z1, z2) gets mixed between channels, causing phase and amplitude errors.

**Why it happens:** SVF biquad filters (like fundsp's `lowpass_hz`) are stateful — they maintain two delay elements that hold cross-sample state. Processing both channels through the same unit mixes the history.

**How to avoid:** For every filter node in a stereo chain, construct two separate units: `filter_l` and `filter_r`, each with their own state. Apply `filter_l` to all left samples, `filter_r` to all right samples.

**Warning signs:** Simulation passes mono tests but stereo tests show phase artifacts. The bug is subtle because individual channels sound correct in isolation.

### Pitfall 4: `delay()` in fundsp Is Feedforward Only

**What goes wrong:** Using `fundsp::delay(t)` as the delay primitive and expecting feedback to happen automatically. `delay(t)` is a pure feedforward fixed delay line — it has one input and produces the signal delayed by `t` seconds. It has no feedback input.

**Why it happens:** The name "delay" in music production contexts implies feedback (echo). In DSP graph terms, feedback is a separate architectural concern — the output of the delay must be routed back to its input through the graph.

**How to avoid:** Implement feedback as an explicit ring buffer in the simulation and codegen. The ring buffer `process(input, feedback)` function (see Pattern 6 above) is 15 lines and correct. Alternatively, use fundsp's `FeedbackUnit::new(delay_seconds, inner)` — but this is more complex to drive from the interpreter.

**Recommendation (Claude's discretion):** Use the explicit ring buffer for both simulation and codegen. It's transparent, auditable, and the feedback safety cap (`.min(0.99)`) is visible in the code.

**Warning signs:** Delay node produces no feedback (single echo only), no matter what feedback parameter value is set.

### Pitfall 5: `adsr_live()` Requires a Gate Signal Input

**What goes wrong:** Treating `adsr_live()` like a static envelope — calling `tick()` with a constant 1.0 input and expecting a decay curve. The ADSR only descends to sustain during decay, then holds at sustain until the gate drops (input <= 0.0).

**Why it happens:** ADSR envelopes require a gate signal (on/off trigger). Without a defined gate pattern in the test signal, the envelope behavior is undefined from the test's perspective.

**How to avoid:** For simulation tests of envelope nodes, use a gate signal: high for N samples (attack+decay+sustain), then low (release). Add a `TestSignal::Gate { high_samples, total_samples }` variant for Phase 4 test blocks.

**Warning signs:** `adsr` node's simulation test shows output at sustain level indefinitely (gate never drops) or zero output (gate never raises).

### Pitfall 6: `->` Token Conflicts with `->` in Rust Token Stream

**What goes wrong:** The logos lexer rule for `->` conflicts with negative numbers (`-0.5`) if not ordered correctly.

**Why it happens:** `-` followed by `>` is lexed as `Arrow`. Negative float literals (`-0.5`) would need the lexer to distinguish `-` as part of a number from `-` as the start of `->`.

**How to avoid:** In Sequins v1, parameter values are always non-negative (ranges are positive numbers). So `->` and negative literals are not ambiguous in practice. But the lexer rule for `Arrow` must be defined before `Float`/`Integer` to take priority. Or: disallow negative literals and let the range use absolute values (freq ranges, ms ranges, and 0..1 ratios are all non-negative).

**Warning signs:** `->` inside a process block tokenizes as two separate tokens (`-` and `>`) rather than a single `Arrow` token.

### Pitfall 7: Process Block Parse Breaks Existing Test Block Parser

**What goes wrong:** Adding `process { }` as a new top-level item alongside `plugin { }` and `test { }` breaks the existing parser if the grammar change isn't additive.

**Why it happens:** The current `parser_raw()` uses `choice((plugin_item, test_item)).repeated()`. Adding `process_item` to the choice is additive, but if the grammar accidentally consumes `process` keyword as a `SnakeIdent` inside a plugin body, existing files break.

**How to avoid:** `process` must become a new reserved keyword token (`Token::Process`) in the lexer, lexed before `SnakeIdent`. The parser then `choice((plugin_item, test_item, process_item))`. Existing snapshot tests (gain plugin without process block) must continue to pass.

**Warning signs:** `cargo test -p sequins-parser` fails on existing snapshots after adding process block grammar.

---

## Code Examples

Verified patterns from official sources:

### FloatParam with Hz unit (log-scaled)

```rust
// Source: nih-plug official docs (https://nih-plug.robbertvanderhelm.nl/) + gain example verified
FloatParam::new(
    "Cutoff",                    // display name (derived from "cutoff" or explicit override)
    1000.0,                      // default value in Hz
    FloatRange::Skewed {
        min: 20.0,
        max: 20_000.0,
        factor: FloatRange::skew_factor(-2.0),  // approximate log spacing
    },
)
.with_smoother(SmoothingStyle::Logarithmic(5.0))
.with_unit(" Hz")
```

### FloatParam with ms unit (log-scaled)

```rust
FloatParam::new(
    "Attack",
    10.0,                        // default in ms
    FloatRange::Skewed {
        min: 1.0,
        max: 1000.0,
        factor: FloatRange::skew_factor(-2.0),
    },
)
.with_smoother(SmoothingStyle::Logarithmic(5.0))
.with_unit(" ms")
```

### Nested parameter group codegen

```rust
// Source: nih-plug official docs — #[nested(group = "...")] pattern
#[derive(Params)]
pub struct SequinsPingPongEnvelopeParams {
    #[id = "atk"]    // 3 chars — safe
    pub attack: FloatParam,
    #[id = "dec"]
    pub decay: FloatParam,
    #[id = "sus"]
    pub sustain: FloatParam,
    #[id = "rel"]
    pub release: FloatParam,
}

#[derive(Params)]
pub struct SequinsPingPongParams {
    #[id = "bypass"]
    pub bypass: BoolParam,
    #[id = "time"]
    pub time: FloatParam,
    #[nested(group = "Envelope")]
    pub envelope: SequinsPingPongEnvelopeParams,
}
```

### fundsp filter unit construction (verified from prelude.rs)

```rust
// Source: https://docs.rs/fundsp/latest/fundsp/prelude/index.html
use fundsp::prelude32::*;

// Fixed-mode filters — each returns Box<dyn AudioUnit> via An<X: AudioUnit>
let lp: Box<dyn AudioUnit> = Box::new(lowpass_hz(1000.0f32, 0.7f32));
let hp: Box<dyn AudioUnit> = Box::new(highpass_hz(1000.0f32, 0.7f32));
let bp: Box<dyn AudioUnit> = Box::new(bandpass_hz(1000.0f32, 0.7f32));
let nt: Box<dyn AudioUnit> = Box::new(notch_hz(1000.0f32, 0.7f32));

// Each has 1 input (audio) and 1 output (filtered audio)
// Freq and Q are fixed at construction — this is the locked decision
```

### fundsp ADSR envelope (verified from docs.rs)

```rust
// Source: https://docs.rs/fundsp/latest/fundsp/prelude/fn.adsr_live.html
use fundsp::prelude32::*;

// adsr_live: a=attack(s), d=decay(s), s=sustain(0..1), r=release(s)
// Input: gate (>0 = on, <=0 = off). Output: level 0..1
let env: Box<dyn AudioUnit> = Box::new(adsr_live(
    0.01f32,   // 10ms attack
    0.1f32,    // 100ms decay
    0.7f32,    // 0.7 sustain level
    0.2f32,    // 200ms release
));
```

### fundsp oscillators (verified from prelude.rs)

```rust
// Source: https://docs.rs/fundsp/latest/fundsp/prelude/index.html
use fundsp::prelude32::*;

// _hz variants: no input, constant frequency, output: waveform sample
let sine: Box<dyn AudioUnit> = Box::new(sine_hz(440.0f32));
let saw:  Box<dyn AudioUnit> = Box::new(saw_hz(440.0f32));
let sq:   Box<dyn AudioUnit> = Box::new(square_hz(440.0f32));
let tri:  Box<dyn AudioUnit> = Box::new(triangle_hz(440.0f32));
// All: 0 inputs, 1 output
```

### Stereo ping-pong process body (nih-plug codegen target)

```rust
// Source: nih-plug buffer API (iter_samples() verified from gain example)
// This is the pattern that codegen must emit for SequinsPingPong's process block.
fn process(&mut self, buffer: &mut Buffer, ...) -> ProcessStatus {
    for channel_samples in buffer.iter_samples() {
        let time_ms = self.params.time.smoothed.next();
        let feedback = self.params.feedback.smoothed.next().min(0.99);
        let mix = self.params.mix.smoothed.next();

        let mut channels = channel_samples.into_iter();
        let left = channels.next().unwrap();
        let right = channels.next().unwrap();

        // Read delayed samples (ping-pong: L reads from R buffer, R reads from L buffer)
        let delayed_l = self.delay_r.read();
        let delayed_r = self.delay_l.read();

        // Filter the delayed signal (LP in feedback path — darkens repeats)
        let filtered_l = self.filter_l.process_sample(delayed_l);
        let filtered_r = self.filter_r.process_sample(delayed_r);

        // Write into delay buffers with feedback
        self.delay_l.write(*left + filtered_l * feedback);
        self.delay_r.write(*right + filtered_r * feedback);

        // Wet/dry mix
        *left  = *left  * (1.0 - mix) + filtered_l * mix;
        *right = *right * (1.0 - mix) + filtered_r * mix;
    }
    ProcessStatus::Normal
}
```

### New SfgNode::Filter reference test oracle

```rust
// Source: fundsp prelude32 verified + Phase 3 simulation pattern
// In sequins-sim/src/assertions.rs — extend with filter impulse response check

fn biquad_impulse_response(mode: FilterMode, freq: f32, q: f32, n: usize) -> Vec<f32> {
    let mut unit: Box<dyn AudioUnit> = match mode {
        FilterMode::Lp => Box::new(lowpass_hz(freq, q)),
        FilterMode::Hp => Box::new(highpass_hz(freq, q)),
        FilterMode::Bp => Box::new(bandpass_hz(freq, q)),
        FilterMode::Notch => Box::new(notch_hz(freq, q)),
    };
    unit.reset();
    unit.set_sample_rate(44100.0);

    (0..n).map(|i| {
        let input = if i == 0 { 1.0f32 } else { 0.0f32 };
        let mut out = [0.0f32; 1];
        unit.tick(&[input], &mut out);
        out[0]
    }).collect()
}
```

---

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Implicit hardcoded `gain` param in codegen | Declared `param` blocks in .sqns → generated FloatParam | Phase 4 | Params come from .sqns source; AI controls param names, units, ranges, defaults |
| Flat SfgGraph with only Gain + Output nodes | SfgGraph with full DSP primitive nodes (Filter, Delay, Osc, Env) | Phase 4 | The SFG becomes a real audio graph, not just a placeholder |
| `filter`/`delay`/`osc`/`env` reserved (E0400-E0404) | Active keywords with parser support | Phase 4 | Errors go from "not yet" to correct syntax |
| No process block — plugin body only declares I/O | `process { input -> ... -> output }` routing block | Phase 4 | Signal flow is now expressed in .sqns, not assumed |

**Deprecated/outdated:**
- `E0400` ("param reserved — Phase 4"): This error code goes away in Phase 4. The type checker must be updated to remove the `scan_reserved_keywords` scan for `Token::Param`.
- `E0401` through `E0404` (`filter`, `delay`, `osc`, `env` reserved): These are removed as each keyword becomes active. Only `E0406` (`import`) remains reserved.
- `GainNode` implicit construction in `lower()`: Replaced by explicit `ParamDecl` lowering from the AST. Maintain backward compat: if no `process` block exists, continue to synthesize a gain node (for existing .sqns files without routing).

---

## Open Questions

1. **How does the process block relate to the existing plugin body for files without a process block?**
   - What we know: Phase 3 .sqns files have `plugin Foo { input stereo; output stereo }` with no routing. The codegen synthesizes a gain plugin.
   - What's unclear: Should Phase 4 require a `process` block, or should no-process-block files continue to produce a gain plugin?
   - Recommendation: Keep backward compat — no `process` block → synthesize gain plugin (existing behavior). Add a type-checker warning (not error) if a `process` block is missing. This way existing test files and examples continue to work.

2. **Exact `FloatRange::skew_factor()` value for Hz and ms**
   - What we know: `FloatRange::skew_factor(-2.0)` is the nih-plug helper for a log-like curve. `FloatRange::gain_skew_factor(min, max)` is specific to gain in dB.
   - What's unclear: Is `-2.0` the right skew for Hz and ms, or should it be `-1.5`? This affects how the knob feels to a user.
   - Recommendation: Use `-2.0` as the starting value. Flag for Lex to evaluate visually when the plugin loads — he needs to turn the knobs and report if the spacing feels right. This is a "needs Lex's eyes" moment.

3. **`let` bindings in process blocks — how they map to SFG node indices**
   - What we know: `let dry = input` creates a named reference to the input node. Later, `dry -> gain(0.5)` routes from that node.
   - What's unclear: Whether `let` creates a new SFG node or is purely a name alias for an existing node index. Alias is simpler — `let` binds a name to a `NodeIndex` in the lowering context, no new node added.
   - Recommendation: `let` is a pure alias — it binds `name → NodeIndex` in a `HashMap<String, NodeIndex>` during lowering. No SFG node is added for `let` itself. This is the correct semantic (no signal copying, just a named handle).

4. **How to encode the ping-pong cross-feed in the SFG without cycles**
   - What we know: Ping-pong delay crosses L→R and R→L. A naive SFG would create cycles (L output → R input → L input). But audio feedback is inherently delay-based (the samples being fed back are always from the previous buffer).
   - What's unclear: Whether the SFG should represent feedback as a cycle (and handle it specially at codegen) or as a special `Feedback` edge type.
   - Recommendation: Model feedback as a `FeedbackEdge` (different from regular signal edges) in the SFG. The ring buffer IS the delay — the feedback path reads the previously written sample, so there's no instantaneous cycle. Codegen handles `FeedbackEdge` by emitting ring buffer reads before ring buffer writes (maintaining causal ordering). The cycle detection in `graph_validate()` must skip `FeedbackEdge` edges.

5. **Test signal for filter impulse response validation**
   - What we know: Phase 3's `signal impulse` / `signal silence` are sufficient for gain. Filters have richer behavior — their frequency response is the meaningful thing to validate.
   - What's unclear: Whether `output_matches_reference` is sufficient for filter validation (it checks specific sample values) or whether a frequency domain check is needed.
   - Recommendation: Extend the test assertion set with `assert magnitude_response_at {freq: Hz} tolerance N dB`. This checks the filter's attenuation at a specific frequency from its impulse response (FFT magnitude at that bin). This is the standard way to validate filter correctness without hard-coding exact time-domain samples. Add `MagnitudeResponseAt { freq_hz, tolerance_db }` to `TestAssertion`.

---

## Sources

### Primary (HIGH confidence)
- `/robbert-vdh/nih-plug` (Context7) — `#[derive(Params)]`, `#[nested(group = "...")]`, `FloatParam`, `FloatRange`, `SmoothingStyle` — verified from Context7 query and official README
- `https://nih-plug.robbertvanderhelm.nl/nih_plug/plugin/trait.Plugin.html` — confirmed nih-plug handles denormals automatically in process()
- `https://docs.rs/fundsp/latest/fundsp/prelude/index.html` — all filter, oscillator opcodes with input/output counts verified
- `https://docs.rs/fundsp/latest/fundsp/prelude/fn.adsr_live.html` — `adsr_live(a, d, s, r)` signature: times in seconds, sustain in 0..1, gate semantics confirmed
- `/samiperttu/fundsp` (Context7) — AudioUnit trait tick() API confirmed; fundsp version 0.23.0 in workspace
- Codebase direct reads: `sequins-ir/src/node.rs`, `lower.rs`, `graph.rs`, `sequins-codegen/src/emit.rs`, `sequins-lexer/src/token.rs`, `sequins-parser/src/parser.rs` + `ast.rs`, `sequins-types/src/checker.rs`, `sequins-sim/src/interpreter.rs`, `crates/Cargo.toml`
- fundsp prelude.rs source — oscillator function names `sine_hz`, `saw_hz`, `square_hz`, `triangle_hz` confirmed; filter names `lowpass_hz`, `highpass_hz`, `bandpass_hz`, `notch_hz` confirmed
- fundsp oscillator.rs source — PolyBLEP implementation for saw/square/triangle confirmed

### Secondary (MEDIUM confidence)
- nih-plug gain example `plugins/examples/gain/src/lib.rs` — FloatParam with Skewed range, gain_skew_factor pattern confirmed; iter_samples() stereo processing pattern confirmed
- WebSearch: adsr_live gate behavior (input > 0.0 starts attack, <= 0.0 starts release) — confirmed from multiple sources + docs.rs
- fundsp delay.rs source — `delay(t)` is feedforward only; `FeedbackUnit` exists for feedback loops; `tap(min, max)` with cubic interpolation for variable delays
- dsprelated.com — linear vs allpass interpolation tradeoffs for fixed delay (non-modulated) confirm linear is appropriate for ping-pong

### Tertiary (LOW confidence)
- `FloatRange::skew_factor(-2.0)` as the right value for Hz/ms log approximation — derived from documentation description and gain example pattern, but exact value not independently verified for Hz/ms contexts. Flag for Lex to evaluate.
- Auto-stereo expansion rules for each primitive — logically derived from DSP principles (stateful filters need separate instances per channel), not verified against a specific reference implementation

---

## Metadata

**Confidence breakdown:**
- Standard stack (fundsp, nih-plug): HIGH — all API calls verified from official docs.rs + source reads
- Architecture (SfgNode extension, codegen structure): HIGH — directly derived from Phase 3 codebase structure
- fundsp unit construction patterns: HIGH — verified from prelude.rs source + docs.rs
- nih-plug parameter codegen: HIGH — verified from official docs + gain example
- Pitfalls: MEDIUM-HIGH — filter state sharing, #[id] length limit, delay feedback are from official docs and DSP principles; skew_factor value is LOW

**Research date:** 2026-02-17
**Valid until:** 2026-03-17 (fundsp and nih-plug APIs are stable; skew_factor question needs Lex validation when plugin loads)
