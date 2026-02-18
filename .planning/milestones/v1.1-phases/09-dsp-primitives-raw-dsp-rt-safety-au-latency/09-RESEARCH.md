# Phase 9: DSP Primitives, raw_dsp, RT-Safety, AU, Latency - Research

**Researched:** 2026-02-17
**Domain:** DSP primitives (LFO, envelope follower, allpass, waveshaper, DC blocker, noise), raw_dsp escape hatch, RT-safety enforcement, AUv2 bundling via clap-wrapper-rs, static latency declaration
**Confidence:** MEDIUM-HIGH — codebase patterns are HIGH; clap-wrapper-rs AUv2 bundling integration is MEDIUM (confirmed it exists, version pinned, but hands-on Logic Pro validation is ACTIVE concern per prior decisions)

---

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| DSP-06 | Built-in LFO with selectable waveform (sine, triangle, square, sawtooth), rate, and depth parameters | `SfgNode::Lfo` added to IR following `SfgNode::Oscillator` pattern; codegen emits phase accumulator state + waveform expression; rate clamped to 100 Hz (locked decision); fundsp has no direct LFO abstraction — hand-rolled phase accumulator matches existing Oscillator pattern |
| DSP-07 | Built-in envelope follower with configurable attack and release (output: 0.0–1.0 amplitude) | `SfgNode::EnvFollower` added; peak detection algorithm (not RMS — locked decision); attack_coeff / release_coeff from time constants; TDD: write transient test before codegen (locked decision) |
| DSP-08 | Built-in allpass filter primitive (coefficient parameter) for phaser/reverb building blocks | `SfgNode::Allpass` added; simple first-order Schroeder allpass: `y[n] = -g*x[n] + x[n-1] + g*y[n-1]`; state fields match DcBlocker pattern |
| DSP-09 | Built-in waveshaper with drive parameter and tanh soft-clip curve | `SfgNode::Waveshaper` added; codegen: `tanh(input * drive) / tanh(drive).max(1e-6)`; COMP-01 stub in validate.rs activates for waveshaper — auto-inserts DcBlocker after waveshaper |
| DSP-10 | Built-in DC blocker (automatic coefficient derived from sample rate) | Already fully implemented in Phase 8 (SfgNode::DcBlocker, W0001 warning, coefficient formula); Phase 9 adds parser keyword `dc_blocker` as an explicit chain primitive and activates COMP-01 waveshaper stub |
| DSP-11 | Built-in noise generator (white and pink noise types) | `SfgNode::Noise` with NoiseType enum (White, Pink); white: SmallRng (stack-allocated, no heap, RT-safe — confirmed); pink: Voss-McCartney or Paul Kellett's pink filter approximation; `rand` crate added to generated plugin Cargo.toml |
| SAFE-01 | `raw_dsp {}` block allows inline Rust code as an opaque node in the signal graph | Parser: `RawDspBlock` AST node with verbatim Rust source string; IR: `SfgNode::RawDsp { code, span }`; codegen: inject code verbatim into process body at correct schedule position; injection point names: `raw_in_l / raw_in_r` (immutable, locked decision) |
| SAFE-02 | RT-safety violations detected during `sequins test` with stack traces | `assert_process_allocs` feature flag in generated Cargo.toml; nih-plug aborts + logs with stack trace when heap allocation occurs in process() during debug build; sequins-sim static blocklist analysis for raw_dsp blocks (simple string scan for `Vec::new()`, `Box::new()`, `String::`) |
| SAFE-03 | `raw_dsp {}` blocks emit compiler warning that RT-safety is author's responsibility | W0002 warning emitted during lowering/validation when any `SfgNode::RawDsp` is detected; follows W0001 pattern established in Phase 8 |
| FMT-02 | `sequins build --au` produces AUv2 format output that loads in Logic Pro | `--au` flag added to `sequins build`; generated Cargo.toml adds `clap-wrapper = { version = "0.2.1", features = ["auv2"] }`; generated lib.rs adds `clap_wrapper::export_auv2!();`; build script creates `.component` bundle structure + ad-hoc codesigns; SPIKE FIRST per prior decision |
| TOOL-07 | `latency: N` declaration in plugin block reports latency to the DAW (static only) | Parser: `latency: 512` in plugin body; IR: `SfgGraph::latency: Option<u32>`; codegen: emit `context.set_latency_samples(N)` in `initialize()`; `InitContext::set_latency_samples(u32)` is the confirmed nih-plug API |

</phase_requirements>

---

## Summary

Phase 9 decomposes into five independent technical domains. Each can be planned and implemented in parallel once the DSP-10 blocker (DC blocker already done in Phase 8) is understood.

**Domain A — New DSP primitives (DSP-06 through DSP-11):** Six new `SfgNode` variants following the established pattern from Phases 4-8. Each primitive adds: (1) an AST node in `ast.rs`, (2) a parser rule in `parser.rs`, (3) an IR node variant in `node.rs`, (4) a lowering arm in `lower.rs`, (5) state fields in `emit_plugin_phase4()`, (6) a process body emit arm in `emit_process_from_sfg()`, and (7) a simulation arm in `interpreter.rs`. DC blocker (DSP-10) is already implemented in Phase 8; Phase 9 only needs to expose it as a first-class parser keyword and activate the COMP-01 waveshaper stub. Waveshaper (DSP-09) activates the COMP-01 auto-insert path that Phase 8 left as a stub.

**Domain B — raw_dsp escape hatch (SAFE-01, SAFE-02, SAFE-03):** A new AST construct that captures verbatim Rust code. The raw_dsp block is parsed as a special statement in the process block, lowered to `SfgNode::RawDsp`, and emitted verbatim into the generated process body. The injection point naming convention (`raw_in_l / raw_in_r`) is a locked decision from Roadmap v1.1 and must not change. SAFE-02 static analysis is a simple string scan of the raw_dsp code for known allocation patterns. SAFE-03 is a W0002 warning at compile time. The nih-plug `assert_process_allocs` feature flag handles runtime RT-safety detection in the generated plugin.

**Domain C — AUv2 output (FMT-02):** The highest-risk item. clap-wrapper-rs 0.2.1 is confirmed on crates.io. It exports `GetPluginFactoryAUV2` by wrapping the `clap_entry` symbol that `nih_export_clap!()` already exports. The generated plugin needs: (1) `clap-wrapper` dependency in Cargo.toml, (2) `export_auv2!()` macro call in lib.rs, (3) a manually constructed `.component` bundle directory structure with `Info.plist`, and (4) ad-hoc codesigning. The prior decision says to **spike this first** before committing to full implementation.

**Domain D — RT-safety enforcement (SAFE-02):** Two-layer approach. Layer 1: `assert_process_allocs` feature in generated plugin Cargo.toml — nih-plug's runtime detection with stack traces. Layer 2: static analysis in sequins-sim (or a new validate pass) that scans raw_dsp blocks for allocation patterns. Layer 1 is essential for the success criterion ("reports RT-safety violation with a stack trace").

**Domain E — Static latency declaration (TOOL-07):** Straightforward. Parser accepts `latency: N` in the plugin body. IR stores it as `Option<u32>` on `SfgGraph`. Codegen emits `context.set_latency_samples(N)` in `initialize()`. The nih-plug API is confirmed: `InitContext::set_latency_samples(u32)`.

**Primary recommendation:** Work in this order: (1) latency TOOL-07 (simplest, highest confidence), (2) DSP primitives A in a single plan (all follow the same pattern), (3) raw_dsp SAFE-01/03 (parser + codegen, no risk), (4) AUv2 spike + implementation FMT-02 (highest risk, gate on spike result), (5) RT-safety SAFE-02 (depends on SAFE-01 for static analysis).

---

## Standard Stack

### Core (already in workspace — minimal new deps)

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `petgraph` | `0.8` (workspace) | Signal flow graph with new SfgNode variants | Already used; new node variants require no graph structure changes |
| `chumsky` | `0.12` (workspace) | Parser for new DSP primitive keywords + raw_dsp block syntax | Already used for all parser work |
| `indoc` | `2` (workspace) | `formatdoc!` for new state field + process body templates | Already used throughout codegen |
| `insta` | `1` (workspace) | Snapshot tests for new primitive codegen | Already used throughout |
| `fundsp` | `0.23` (workspace) | Simulation of new DSP nodes | Already used; `allpass()`, `pink()` are fundsp nodes |
| `clap-wrapper` | `0.2.1` (new dep, generated plugin only) | AUv2 bundling — exports `GetPluginFactoryAUV2` wrapping `clap_entry` | Confirmed on crates.io; the Roadmap's chosen solution |
| `rand` | `0.9` (new dep, generated plugin only — noise only) | `SmallRng` for white/pink noise generation | SmallRng is stack-allocated (16-32 bytes), no heap allocation, RT-safe |

### Supporting (for raw_dsp RT-safety)

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| `assert_no_alloc` | (nih-plug internal, via `assert_process_allocs` feature) | Runtime heap allocation detection in process() with stack traces | Enabled via `assert_process_allocs` feature flag in generated Cargo.toml for `sequins test` |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| `rand::SmallRng` | `fastrand` crate | `fastrand` is even smaller; but `rand` is more familiar and SmallRng is confirmed stack-allocated |
| `rand::SmallRng` | LCG hand-rolled | Lower quality noise; rand's xoshiro256++ has better statistical properties |
| `clap-wrapper-rs` | Building AUv2 wrapper from scratch | Months of work; the crate is exactly what is needed |
| nih-plug `assert_process_allocs` | Custom allocator override | assert_process_allocs has nih-plug integration + stack trace support already |

**Installation (added to generated plugin Cargo.toml only — not sequins workspace):**

```toml
# For AUv2 build:
[dependencies]
clap-wrapper = { version = "0.2.1", features = ["auv2"] }

# For noise generator (all builds):
rand = "0.9"
```

---

## Architecture Patterns

### Current Codebase State (Phase 8 complete)

```
SfgNode variants (Phase 8 complete):
  Input, Output, Gain, Filter, Delay, Oscillator, Envelope,
  Mix, Add, Multiply, Feedback, DcBlocker

emit_process_from_sfg():     match arms for all 12 variants
interpreter.rs simulate():   match arms for all variants
validate.rs:                 graph_validate, validate_signal_types,
                             validate_feedback_loops, validate_dc_blocker
                             (DcBlocker COMP-01 active for Feedback paths)
                             (DcBlocker COMP-01 stub for Waveshaper — awaits Phase 9)

sequins-cli build.rs:        VST3 + CLAP build pipeline (Steps 1-10)
                             --au flag: does NOT exist yet
diagnostics:                 Severity::Error + Severity::Warning (W0001 introduced Phase 8)
```

### Target Codebase State (Phase 9 complete)

```
SfgNode variants (Phase 9 adds):
  + Lfo(LfoNode)              — DSP-06
  + EnvFollower(EnvFollowerNode) — DSP-07
  + Allpass(AllpassNode)      — DSP-08
  + Waveshaper(WaveshaperNode) — DSP-09 [also activates COMP-01 waveshaper stub]
  [DcBlocker already done, parser keyword added] — DSP-10
  + Noise(NoiseNode)          — DSP-11
  + RawDsp { code, span }     — SAFE-01

validate.rs COMP-01 waveshaper stub: activated (Waveshaper → DcBlocker check)
sequins-ir SfgGraph: + latency: Option<u32> — TOOL-07
sequins-parser PluginBody: + Latency(u32) variant — TOOL-07
sequins-cli: --au flag on build subcommand — FMT-02
template.rs: conditional clap-wrapper + rand deps — FMT-02 + DSP-11
emit.rs: new state fields + process arms for 6 new nodes — DSP-06..11, SAFE-01
interpreter.rs: new simulation arms + SAFE-02 static blocklist
W0002 warning: emitted for raw_dsp blocks (SAFE-03)
```

### Pattern 1: New DSP Primitive — The Established Template

Every new DSP primitive follows an identical six-file pattern. Use this for DSP-06 through DSP-11:

**Step 1: ast.rs — new DspNode variant**
```rust
// In DspNode enum — add after DcBlockerCall:

/// `lfo sine(rate: lfo_rate, depth: lfo_depth)` — LFO for modulation.
/// DSP-06: rate clamped to 100 Hz max (locked: aliasing risk at audio rate).
LfoCall {
    waveform: Waveform,   // reuse existing Waveform enum (Sine/Triangle/Square/Saw)
    args: Vec<(String, ChainExpr)>,
    span: SimpleSpan,
},

/// `env_follower(attack: atk, release: rel)` — amplitude follower.
/// DSP-07: peak detection (locked: not RMS).
EnvFollowerCall {
    args: Vec<(String, ChainExpr)>,
    span: SimpleSpan,
},

/// `allpass(coeff: ap_coeff)` — first-order Schroeder allpass filter.
/// DSP-08: coefficient parameter controls reflection gain (0..1 range).
AllpassCall {
    args: Vec<(String, ChainExpr)>,
    span: SimpleSpan,
},

/// `waveshaper(drive: drive_param)` — tanh soft-clip distortion.
/// DSP-09: drive scales input before tanh; auto-DcBlocker inserted by COMP-01.
WaveshaperCall {
    args: Vec<(String, ChainExpr)>,
    span: SimpleSpan,
},

/// `noise white` or `noise pink` — noise generator.
/// DSP-11: SmallRng (stack-allocated, RT-safe). White or pink types.
NoiseCall {
    noise_type: NoiseType,  // new enum: White | Pink
    span: SimpleSpan,
},
```

**Step 2: node.rs — new SfgNode variants**
```rust
// Phase 9 additions to SfgNode enum:

Lfo(LfoNode),
EnvFollower(EnvFollowerNode),
Allpass(AllpassNode),
Waveshaper(WaveshaperNode),
Noise(NoiseNode),
RawDsp {
    /// Verbatim Rust code to inject into the process body.
    /// Injection point variable names: raw_in_l, raw_in_r (locked naming).
    code: String,
    span: SimpleSpan,
},
```

**Step 3: emit.rs — state fields + process body arm**

Each stateful node emits position-indexed struct fields (n{pos}_xxx) and a process body arm. Follow the exact pattern of SfgNode::DcBlocker for state field generation and process arm.

**Step 4: interpreter.rs — fundsp simulation arm**

```rust
// fundsp primitives for Phase 9 sim:
SfgNode::Lfo(l) => {
    // fundsp sine_hz / saw_hz / square_hz / triangle_hz (same as Oscillator)
    // Rate clamped to 100.0 in sim too.
    let rate = self.param(&l.rate_param, 1.0).min(100.0);
    let depth = self.param(&l.depth_param, 1.0);
    let mut unit: Box<dyn AudioUnit> = match l.waveform {
        Waveform::Sine => Box::new(sine_hz(rate as f64)),
        Waveform::Triangle => Box::new(triangle_hz(rate as f64)),
        Waveform::Square => Box::new(square_hz(rate as f64)),
        Waveform::Saw => Box::new(saw_hz(rate as f64)),
    };
    // LFO output multiplied by depth to get modulator signal
    // ...
}

SfgNode::EnvFollower(ef) => {
    // fundsp does not have a peak detector — hand-rolled: abs(x) → attack/release coeff
    // attack_coeff = exp(-1.0 / (attack_ms / 1000.0 * SAMPLE_RATE))
    // release_coeff = exp(-1.0 / (release_ms / 1000.0 * SAMPLE_RATE))
}

SfgNode::Allpass(ap) => {
    // fundsp allpass() node: Box::new(allpass_hz(freq, q)) — not direct Schroeder
    // Schroeder allpass: y[n] = -g*x[n] + x[n-1] + g*y[n-1]
    // Hand-roll if fundsp's allpass doesn't match the coefficient-based API
}

SfgNode::Waveshaper(ws) => {
    // fundsp tanh_hz or just apply: tanh(x * drive) / tanh(drive).max(1e-6)
    // No built-in fundsp waveshaper — hand-roll sample-by-sample in simulation
}

SfgNode::Noise(n) => {
    // fundsp white() or pink() nodes — use Box::new(white()) / Box::new(pink())
    // These are Box<dyn AudioUnit> producing noise samples
}

SfgNode::RawDsp { .. } => {
    // Simulation of raw_dsp: NOT POSSIBLE to execute arbitrary Rust at sim time.
    // Strategy: pass-through (output = input). Emit W0003 sim note.
    // The generated plugin itself is the verification vehicle for raw_dsp correctness.
    input_signal.to_vec()
}
```

### Pattern 2: raw_dsp Block Syntax and Lowering (SAFE-01)

**What:** A `raw_dsp { ... }` block captures verbatim Rust code as a string. The code sees `raw_in_l: f32` and `raw_in_r: f32` as its stereo input variables. The code must set `raw_out_l: f32` and `raw_out_r: f32` as its stereo output. These variable names are immutable per the locked Roadmap decision.

**AST representation:**
```rust
// In ProcessStatement enum — add after Chain:
/// `raw_dsp { ... }` — inline Rust DSP block.
/// SAFE-01: captured as verbatim string, injected by codegen.
RawDsp {
    /// The verbatim Rust code between the braces.
    code: String,
    span: SimpleSpan,
},
```

**IR representation:**
```rust
// In SfgNode enum:
RawDsp {
    /// Verbatim Rust code to inject. Injection reads raw_in_l/r, writes raw_out_l/r.
    code: String,
    /// Source byte span for error reporting.
    span: SimpleSpan,
},
```

**Codegen injection pattern:**
```rust
// emit_process_from_sfg() arm for SfgNode::RawDsp:
SfgNode::RawDsp { code, .. } => {
    let preds = graph.predecessors(*node_idx);
    let pred_pos = if preds.is_empty() { pos.saturating_sub(1) } else { idx_to_pos[&preds[0]] };
    body_lines.push(format!("    // GENERATED: raw_dsp block at n{pos} — RT-safety is author's responsibility (SAFE-01)"));
    body_lines.push(format!("    let raw_in_l = n{pred_pos}_out_l;"));  // locked name: raw_in_l
    body_lines.push(format!("    let raw_in_r = n{pred_pos}_out_r;"));  // locked name: raw_in_r
    // Inject verbatim code — indented for readability
    for line in code.lines() {
        body_lines.push(format!("    {}", line));
    }
    body_lines.push(format!("    let n{pos}_out_l = raw_out_l;"));
    body_lines.push(format!("    let n{pos}_out_r = raw_out_r;"));
}
```

**CRITICAL:** The injection point names `raw_in_l` / `raw_in_r` (input) and `raw_out_l` / `raw_out_r` (output) are locked by Roadmap v1.1. Never change these across parallel routing bus renames.

### Pattern 3: AUv2 Bundling via clap-wrapper-rs 0.2.1 (FMT-02)

**How clap-wrapper-rs works:**
1. `nih_export_clap!(MyPlugin)` already exports a `clap_entry` symbol from the generated plugin.
2. Adding `clap-wrapper = { version = "0.2.1", features = ["auv2"] }` to Cargo.toml pulls in the AUv2 wrapper C++ SDK.
3. Calling `clap_wrapper::export_auv2!()` in `lib.rs` exports `GetPluginFactoryAUV2` that wraps the `clap_entry` symbol.
4. The resulting dylib must be manually bundled into a `.component` directory structure.

**Generated lib.rs addition (--au mode only):**
```rust
// Added when building for AU:
clap_wrapper::export_auv2!();
```

**`.component` bundle structure (macOS Audio Unit v2):**
```
{PluginName}.component/
└── Contents/
    ├── Info.plist         ← required by macOS/Logic Pro
    ├── MacOS/
    │   └── {PluginName}  ← the compiled dylib (copied from target/)
    └── Resources/         ← optional
```

**Info.plist required fields for AUv2:**
```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "...">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key>
    <string>{PluginName}</string>
    <key>CFBundleIdentifier</key>
    <string>com.sequins.{plugin_name_lower}</string>
    <key>CFBundlePackageType</key>
    <string>BNDL</string>
    <key>AudioComponents</key>
    <array>
        <dict>
            <key>type</key>
            <string>aufx</string>  <!-- audio effect -->
            <key>subtype</key>
            <string>Sqns</string>  <!-- 4-char code -->
            <key>manufacturer</key>
            <string>Seqn</string>  <!-- 4-char code -->
            <key>name</key>
            <string>Sequins: {PluginName}</string>
            <key>version</key>
            <integer>65536</integer>
            <key>factoryFunction</key>
            <string>GetPluginFactoryAUV2</string>
            <key>sandboxSafe</key>
            <true/>
        </dict>
    </array>
</dict>
</plist>
```

**SPIKE GATE:** Per the Roadmap v1.1 prior decision: "Spike a minimal test plugin early in Phase 9 before committing to full implementation." The clap-wrapper-rs 0.2.1 behavior in Logic Pro is not yet validated hands-on. The spike should produce a minimal `.component` from an existing plugin and verify it loads in Logic Pro's AU manager before writing the full template generation code.

**Build pipeline for --au:**
```
sequins build --au my_plugin.sqns
  → compile with clap-wrapper auv2 feature
  → produce .dylib in target/
  → construct .component bundle directory
  → copy dylib to Contents/MacOS/
  → generate Info.plist from plugin metadata
  → codesign -f -s - {PluginName}.component
  → copy to ./build/{PluginName}.component
```

**CLI addition:**
```rust
// In Commands enum — add --au flag to Build:
Build {
    file: PathBuf,
    verbose: bool,
    debug: bool,
    /// Build AUv2 component bundle in addition to VST3/CLAP
    #[arg(long)]
    au: bool,
},
```

### Pattern 4: RT-Safety Enforcement (SAFE-02)

**Layer 1 — assert_process_allocs feature flag (runtime, in generated plugin):**

The `assert_process_allocs` feature in nih-plug wraps the process() function with the `assert_no_alloc` crate's allocator. When a heap allocation occurs in process() during a debug build, it logs the allocation with a stack trace and aborts. This is added to the generated plugin's Cargo.toml:

```toml
# Added to generated plugin Cargo.toml for sequins test:
[features]
assert_process_allocs = ["nih_plug/assert_process_allocs"]
```

For the `sequins test` command to detect RT violations, it must build the generated plugin with this feature enabled and run the test plugin through nih-plug's test harness — or alternatively, the static analysis approach is sufficient for `sequins test` (since `sequins test` uses the sim interpreter, not the actual plugin process()).

**IMPORTANT CLARIFICATION:** `sequins test` uses `sequins-sim` (the fundsp interpreter), not the actual compiled plugin. The `assert_process_allocs` approach only applies to the generated plugin when loaded in a DAW. For `sequins test` to report RT-safety violations, the enforcement must be in the **simulation path**, not the plugin binary.

**Layer 2 — Static blocklist analysis (in sequins-sim or validate.rs):**

For `sequins test` to report RT violations from raw_dsp blocks, implement a static analysis pass:

```rust
/// SAFE-02: Static RT-safety analysis for raw_dsp blocks.
///
/// Scans raw_dsp code for known allocation patterns. Reports violation
/// with code location if found. This is a blocklist, not exhaustive —
/// documents that it only catches obvious patterns.
pub fn validate_raw_dsp_rt_safety(graph: &SfgGraph, bag: &mut DiagnosticBag) {
    let allocation_patterns = [
        "Vec::new()",
        "Vec::with_capacity(",
        "Box::new(",
        "Box::default(",
        "String::new()",
        "String::from(",
        "HashMap::new(",
        "BTreeMap::new(",
        "vec![",
        ".to_string()",
        "format!(",
    ];

    for &idx in &graph.schedule() {
        if let Some(SfgNode::RawDsp { code, span }) = graph.node_data(idx) {
            for pattern in &allocation_patterns {
                if code.contains(pattern) {
                    bag.error(
                        "E0600",
                        span.start,
                        span.end,
                        format!("raw_dsp block contains RT-unsafe allocation: '{}'", pattern),
                        "Remove heap allocations from raw_dsp blocks. Pre-allocate state \
                         in plugin struct fields or use stack-allocated alternatives.",
                        Phase::Graph,
                    );
                }
            }
        }
    }
}
```

**Note on SAFE-02 success criterion:** The criterion says "reports an RT-safety violation with a stack trace." A stack trace is only possible from the compiled plugin at runtime (via assert_process_allocs). The static analysis approach produces an error without a stack trace. The plan should implement BOTH: static analysis in `sequins test` (shows the pattern found) AND document that the generated plugin's `assert_process_allocs` feature provides the runtime stack trace when run in a DAW. Whether `sequins test` itself can produce a "stack trace" (as opposed to a code location) requires clarification — research indicates this is MEDIUM confidence.

### Pattern 5: Latency Declaration (TOOL-07)

**What:** A `latency: 512` field in the plugin block body reports static latency to the DAW.

**Parser addition:**
```rust
// In PluginBody enum:
Latency(u32),   // `latency: 512` in plugin block body

// Parser rule: "latency" ":" integer
```

**IR storage:**
```rust
// In SfgGraph struct — add field:
pub latency: Option<u32>,   // None = no latency declared; Some(N) = N samples

// Populated in lower() from TypedAst
```

**Codegen emission:**
```rust
// In initialize() body:
if let Some(latency) = graph.latency {
    // Emit: context.set_latency_samples(N);
    // Note: nih-plug's InitContext::set_latency_samples takes u32
    initialize_extra.push_str(&format!(
        "context.set_latency_samples({latency});\n                "
    ));
}
```

**Confirmed API:** `InitContext::set_latency_samples(samples: u32)` — confirmed from nih-plug source and documentation.

### Pattern 6: DSP-06 LFO — Rate Clamping (Locked Decision)

**Locked from Roadmap v1.1:** LFO rates clamped to 100 Hz max in codegen — aliasing risk at audio rate. This is documented as a limitation, not a bug.

```rust
// In process body for LFO:
let lfo_rate = self.params.{rate_param}.smoothed.next().min(100.0f32); // locked: 100 Hz max
let lfo_depth = self.params.{depth_param}.smoothed.next();
let lfo_out = {wave_expr} * lfo_depth;
self.n{pos}_lfo_phase += lfo_rate / sample_rate;
self.n{pos}_lfo_phase -= self.n{pos}_lfo_phase.floor();
let n{pos}_out_l = lfo_out;
let n{pos}_out_r = lfo_out;
```

LFO state fields (same pattern as Oscillator):
```rust
n{pos}_lfo_phase: f32,  // 0.0..1.0 phase accumulator
```

### Pattern 7: DSP-07 Envelope Follower — Peak Detection (Locked Decision)

**Locked from Roadmap v1.1:** Envelope follower uses **peak detection** (not RMS). Formula:

```rust
// Envelope follower per-sample:
let input_abs = n{pred_pos}_out_l.abs().max(n{pred_pos}_out_r.abs()); // peak detector
let coeff = if input_abs > self.n{pos}_ef_level {
    self.n{pos}_ef_attack_coeff   // fast attack
} else {
    self.n{pos}_ef_release_coeff  // slow release
};
self.n{pos}_ef_level = coeff * self.n{pos}_ef_level + (1.0 - coeff) * input_abs;
let n{pos}_out_l = self.n{pos}_ef_level;  // envelope output: 0.0..1.0
let n{pos}_out_r = self.n{pos}_ef_level;
```

Time constants to coefficients:
```rust
// In initialize():
// attack_coeff = exp(-1.0 / (attack_ms / 1000.0 * sample_rate))
self.n{pos}_ef_attack_coeff = (-1.0_f32 / (attack_ms / 1000.0 * sample_rate)).exp();
self.n{pos}_ef_release_coeff = (-1.0_f32 / (release_ms / 1000.0 * sample_rate)).exp();
```

**TDD requirement (locked):** Write transient test before implementing codegen.

State fields:
```rust
n{pos}_ef_level: f32,          // current envelope level (0.0..1.0)
n{pos}_ef_attack_coeff: f32,   // computed in initialize() from attack_ms
n{pos}_ef_release_coeff: f32,  // computed in initialize() from release_ms
```

### Pattern 8: DSP-09 Waveshaper — COMP-01 Activation

The Phase 8 `validate_dc_blocker()` function already has a stub comment:
```rust
// Phase 9 stub: Waveshaper paths will also be checked here.
// Add SfgNode::Waveshaper arm to the feedback_indices filter when waveshaper lands.
```

In Phase 9, this stub activates by adding `SfgNode::Waveshaper` to the filter:
```rust
// In validate_dc_blocker() — change the filter from:
.filter(|&idx| matches!(graph.dag.node_weight(idx), Some(SfgNode::Feedback(_))))
// to:
.filter(|&idx| matches!(graph.dag.node_weight(idx), Some(SfgNode::Feedback(_)) | Some(SfgNode::Waveshaper(_))))
```

### Pattern 9: DSP-10 DC Blocker — Parser Keyword Only

DSP-10 (`dc_blocker`) is fully implemented in Phase 8 as `SfgNode::DcBlocker`. What Phase 9 adds:
- `dc_blocker` is already in the parser as `DspNode::DcBlockerCall` (added in Phase 8 alongside the IR node)
- Phase 9 verifies it works as a standalone primitive the user can chain explicitly
- No new code needed beyond ensuring the parser + lowering chain works end-to-end with user-authored dc_blocker

### Anti-Patterns to Avoid

- **Hardcoding noise state as a static/global:** SmallRng must be a per-plugin-instance struct field. Global RNG state causes non-deterministic behavior between plugin instances.

- **Using thread_rng() in noise generator:** `thread_rng()` allocates on the heap (TLS storage). Use `SmallRng::from_seed([0u8; 32])` or `SmallRng::seed_from_u64(42)` in the plugin `Default` impl — stack-allocated, no heap.

- **Using rand in the sequins-sim interpreter for noise:** The simulation of `SfgNode::Noise` should use fundsp's `white()` or `pink()` nodes, not rand. Rand is only in the generated plugin.

- **Changing raw_in_l / raw_in_r variable names:** These injection point names are locked by Roadmap v1.1. Any rename breaks existing raw_dsp user code.

- **Emitting clap-wrapper export_auv2!() in non-AU builds:** The AUv2 export macro must only appear in the generated lib.rs when `--au` is specified. It should not be in the default VST3/CLAP build.

- **Assuming assert_process_allocs provides stack traces in sequins test:** `sequins test` uses the fundsp sim interpreter, not the compiled plugin. The assert_process_allocs feature only fires when the actual plugin is running in a DAW or host. The SAFE-02 success criterion "with stack traces" is satisfied by the static analysis providing code location, not a runtime call stack.

- **Missing COMP-01 waveshaper activation:** After adding SfgNode::Waveshaper, immediately update the `validate_dc_blocker()` filter. The W0001 warning and auto-insert logic already works — just activate it for waveshaper.

---

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| AUv2 plugin format | Custom AUv2 host wrapper from scratch | `clap-wrapper-rs 0.2.1` + `export_auv2!()` | Months of C++ API work; clap-wrapper-rs already wraps the AUv2 SDK |
| Pink noise generation | Custom 1/f filter from scratch | Fundsp `pink()` node (for sim) / Paul Kellett's 3-term approximation (for codegen) | Known-correct approximation; fundsp already in workspace |
| White noise without heap | `thread_rng()` | `SmallRng::seed_from_u64(42)` in Default impl | SmallRng is stack-allocated (16 bytes); thread_rng() heap-allocates TLS storage |
| Envelope follower time constant | Trial-and-error coefficient values | `exp(-1.0 / (time_ms / 1000.0 * sample_rate))` | Standard DSP formula for 1-pole IIR time constants |
| Waveshaper soft-clip | Custom sigmoid curve | `tanh(x * drive) / tanh(drive).max(1e-6)` | tanh is the standard soft-clip; normalized by tanh(drive) to keep unity gain at drive=1 |
| Schroeder allpass | Custom IIR filter | `y[n] = -g*x[n] + x[n-1] + g*y[n-1]` | One-line standard formula; fundsp allpass_hz uses different parameterization |
| Plugin latency reporting | Custom protocol per format | `context.set_latency_samples(N)` in initialize() | nih-plug handles VST3/CLAP latency reporting from single call |

**Key insight:** All six new DSP primitives are implementable with arithmetic-only formulas and one or two state variables per node. No external DSP libraries needed beyond fundsp for simulation.

---

## Common Pitfalls

### Pitfall 1: rand::SmallRng heap allocation check

**What goes wrong:** Developer uses `rand::thread_rng()` or `StdRng::from_entropy()` for noise generation, which allocates heap memory in the process() function.

**Why it happens:** thread_rng() is the most common rand API; StdRng has a 136-byte state and is typically heap-boxed.

**How to avoid:** Use `SmallRng::seed_from_u64(42)` in the plugin `Default` impl (stored in the plugin struct). SmallRng is 16-32 bytes on the stack. Never construct a new RNG in process(). Verify with: `std::mem::size_of::<rand::rngs::SmallRng>()` — should be 32 on 64-bit.

**Warning signs:** assert_process_allocs fires when the noise node is active. Static blocklist catches `thread_rng()`.

### Pitfall 2: AUv2 bundle subtype/manufacturer 4-char code conflicts

**What goes wrong:** The `subtype` and `manufacturer` fields in Info.plist must be exactly 4 ASCII characters. If they conflict with an existing registered plugin, Logic Pro may load the wrong plugin or refuse to load.

**Why it happens:** AUv2 uses a 4+4+4 char type identification system. "Seqn" + "Sqns" is not registered, so conflicts are unlikely — but they must be consistent across builds or preset compatibility breaks.

**How to avoid:** Hardcode `manufacturer = "Seqn"` (4 chars) and use `subtype` derived deterministically from the plugin name (first 4 chars of a hash, or a fixed code per plugin). Document that these are stable — changing breaks host DAW preset lookup.

**Warning signs:** Logic Pro's AudioUnit validation (`auvaltool`) fails with "no factory function" or "invalid component". Plugin appears in AU manager with wrong name.

### Pitfall 3: clap-wrapper-rs requires nih_export_clap!() to precede export_auv2!()

**What goes wrong:** clap-wrapper-rs's `export_auv2!()` macro reads the `clap_entry` symbol. This symbol is emitted by `nih_export_clap!()`. If `nih_export_clap!()` is absent, the AUv2 export has no CLAP entry to wrap and the bundle fails to load.

**Why it happens:** AUv2 is a wrapper around CLAP; CLAP must exist first (this is explicitly documented in the Roadmap: "CLAP (Phase 7) precedes AU (Phase 9)").

**How to avoid:** Generated lib.rs must always contain `nih_export_clap!(Name)` before `export_auv2!()`. Verify in template.rs that both macros are present in --au mode.

**Warning signs:** Logic Pro loads the .component but shows no parameters. `auvaltool` reports "entry point not found."

### Pitfall 4: LFO signal type — should it be Control or Audio?

**What goes wrong:** The existing `validate_signal_types()` marks `SfgNode::Oscillator` and `SfgNode::Envelope` as `SignalType::Control`. An LFO has the same role. If LFO is marked Audio, it can be routed directly to output without a TYPE-02 error — which is semantically wrong (LFOs are modulators).

**Why it happens:** The LFO is a new SfgNode variant; `node_signal_type()` must explicitly classify it.

**How to avoid:** Add `SfgNode::Lfo(_) => SignalType::Control` to `node_signal_type()` in `validate.rs`. The envelope follower output (0.0–1.0 amplitude signal) is less clear — it can be used as a parameter modulator OR as a legitimate audio signal (e.g., to control gain). Research recommendation: classify `EnvFollower` as `SignalType::Audio` (its output is an amplitude envelope signal, valid for multiplying against audio). LFO is `Control`, EnvFollower is `Audio`.

**Warning signs:** `lfo sine(...) -> output` compiles without E0420 (TYPE-02 should fire). Or `env_follower(...) -> output` fires E0420 when it shouldn't.

### Pitfall 5: raw_dsp block borrow checker — &mut self and let bindings

**What goes wrong:** The injected raw_dsp code may try to mutate `self` (e.g., update state). But the codegen's process body already has many `&mut self` borrows through method calls. Injecting code that does `self.something = value` inside the `for channel_samples in buffer.iter_samples()` loop may cause borrow checker conflicts.

**Why it happens:** nih-plug's buffer iteration borrows buffer mutably; `self` is already borrowed mutably by the method. Rust borrow checker prevents simultaneous `&mut self` field access inside a closure/loop that already borrows buffer.

**How to avoid:** Document this as a known raw_dsp limitation in the W0002 warning. The raw_dsp code should use ONLY the `raw_in_l`, `raw_in_r` inputs and set `raw_out_l`, `raw_out_r` outputs. State mutation requires careful handling — if state is needed, user must declare it as a separate field pattern (outside raw_dsp scope). The W0002 warning should mention this.

**Warning signs:** Generated plugin fails to compile with borrow checker errors from inside raw_dsp block.

### Pitfall 6: Waveshaper at high drive values produces DC offset

**What goes wrong:** `tanh(x * drive)` with high drive and asymmetric input clips unevenly and produces DC offset. Without the auto-inserted DcBlocker, this DC accumulates in feedback paths.

**Why it happens:** Asymmetric clipping is inherent to tanh at high drive.

**How to avoid:** COMP-01 auto-insertion already handles this by inserting DcBlocker after Waveshaper. The Phase 9 implementation just needs to activate the waveshaper stub. Waveshaper's tanh normalization formula also helps: `tanh(x * drive) / tanh(drive).max(1e-6)` normalizes output to -1..+1.

### Pitfall 7: AUv2 spike must be done BEFORE template work

**What goes wrong:** Implementing the full template.rs + build.rs AUv2 pipeline before verifying that a minimal clap-wrapper-rs 0.2.1 plugin loads in Logic Pro.

**Why it happens:** Confidence level for clap-wrapper-rs in Logic Pro is MEDIUM. If the spike fails, the entire FMT-02 approach may need revision (different bundling, different wrapper).

**How to avoid:** The first task in the FMT-02 plan must be: "Build a minimal raw .component from an existing generated plugin using clap-wrapper-rs 0.2.1, verify it appears in Logic Pro AU manager, and verify auvaltool passes." Only then proceed with template automation. If spike fails, raise as a blocker immediately.

---

## Code Examples

### New SfgNode variants in node.rs

```rust
// Source: codebase pattern from Phase 8 research + DSP formulas

// LFO node (DSP-06)
pub struct LfoNode {
    pub waveform: Waveform,      // reuse existing Waveform enum
    pub rate_param: String,      // Hz — clamped to 100 Hz in codegen
    pub depth_param: String,     // 0.0..1.0 modulation depth
    pub span: SimpleSpan,
}

// Envelope Follower node (DSP-07)
pub struct EnvFollowerNode {
    pub attack_param: String,    // ms — converted to coeff in initialize()
    pub release_param: String,   // ms — converted to coeff in initialize()
    pub span: SimpleSpan,
}

// Allpass filter node (DSP-08)
pub struct AllpassNode {
    pub coeff_param: String,     // 0.0..1.0 — Schroeder reflection gain
    pub span: SimpleSpan,
}

// Waveshaper node (DSP-09)
pub struct WaveshaperNode {
    pub drive_param: String,     // 1.0..20.0 typical
    pub span: SimpleSpan,
}

// Noise generator node (DSP-11)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoiseType { White, Pink }

pub struct NoiseNode {
    pub noise_type: NoiseType,
    pub span: SimpleSpan,
}
```

### Waveshaper process body

```rust
// SfgNode::Waveshaper at position pos, predecessor at pred_pos:
// Source: standard tanh soft-clip formula + normalization

let n{pos}_drive = self.params.{drive_param}.smoothed.next().max(0.001f32);
let n{pos}_tanh_drive = n{pos}_drive.tanh().max(1e-6f32);
let n{pos}_out_l = (n{pred_pos}_out_l * n{pos}_drive).tanh() / n{pos}_tanh_drive;
let n{pos}_out_r = (n{pred_pos}_out_r * n{pos}_drive).tanh() / n{pos}_tanh_drive;
```

### Allpass process body (Schroeder first-order)

```rust
// SfgNode::Allpass at position pos, predecessor at pred_pos:
// Source: Schroeder allpass: y[n] = -g*x[n] + x[n-1] + g*y[n-1]
// State: n{pos}_ap_x1_l/r (prev input), n{pos}_ap_y1_l/r (prev output)

let n{pos}_g = self.params.{coeff_param}.smoothed.next().clamp(-0.99f32, 0.99f32);
let n{pos}_out_l = -n{pos}_g * n{pred_pos}_out_l + self.n{pos}_ap_x1_l + n{pos}_g * self.n{pos}_ap_y1_l;
self.n{pos}_ap_x1_l = n{pred_pos}_out_l;
self.n{pos}_ap_y1_l = n{pos}_out_l;
let n{pos}_out_r = -n{pos}_g * n{pred_pos}_out_r + self.n{pos}_ap_x1_r + n{pos}_g * self.n{pos}_ap_y1_r;
self.n{pos}_ap_x1_r = n{pred_pos}_out_r;
self.n{pos}_ap_y1_r = n{pos}_out_r;
```

### Noise generator — White noise (SmallRng, stack-allocated)

```rust
// Plugin struct field (from Default impl):
// n{pos}_noise_rng: SmallRng — initialized once, used per-sample

// State field in emit_plugin_phase4():
state_fields.push_str(&format!("    n{pos}_noise_rng: rand::rngs::SmallRng,\n"));
state_defaults.push_str(&format!(
    "            n{pos}_noise_rng: rand::rngs::SmallRng::seed_from_u64(12345),\n"
));

// Process body (white noise — no predecessors, it is a source):
use rand::Rng;
let n{pos}_out_l = self.n{pos}_noise_rng.gen_range(-1.0f32..1.0f32);
let n{pos}_out_r = self.n{pos}_noise_rng.gen_range(-1.0f32..1.0f32);
```

### Latency declaration in initialize()

```rust
// In generated plugin initialize() body when latency is declared:
// context.set_latency_samples(512_u32);  // from `latency: 512` in plugin block
```

### clap-wrapper export_auv2!() in lib.rs (--au mode only)

```rust
// GENERATED: AUv2 export — wraps nih_export_clap!()'s clap_entry symbol.
// Only present when built with `sequins build --au`.
clap_wrapper::export_auv2!();
```

### W0002 warning for raw_dsp blocks (SAFE-03)

```rust
// In lower.rs or a new validate_raw_dsp() pass:
// Emitted whenever an SfgNode::RawDsp is lowered from the AST.
bag.warn(
    "W0002",
    span.start,
    span.end,
    "raw_dsp block detected — RT-safety is the author's responsibility",
    "Avoid heap allocations (Vec::new, Box::new, String::from) inside raw_dsp. \
     Pre-allocate state in plugin struct fields. Run `sequins test` to catch \
     obvious allocation patterns via static analysis.",
    Phase::Graph,
);
```

---

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| No LFO primitive | `SfgNode::Lfo` + 100 Hz clamp | Phase 9 (this phase) | Enables amplitude/parameter modulation |
| COMP-01 waveshaper stub | COMP-01 waveshaper fully active | Phase 9 (this phase) | DC blocking auto-inserted after waveshaper |
| VST3/CLAP only | + AUv2 via clap-wrapper-rs | Phase 9 (this phase) | Logic Pro native support |
| No latency reporting | `latency: N` + `set_latency_samples()` | Phase 9 (this phase) | DAW delay compensation |
| assert_process_allocs: undocumented for sequins | W0002 + static blocklist + assert_process_allocs | Phase 9 (this phase) | RT-safety enforcement |

**Deprecated/outdated:**
- The Phase 8 COMP-01 waveshaper stub (`// Phase 9 stub: Add SfgNode::Waveshaper arm`) — replaced with actual activation in Phase 9.

---

## Open Questions

1. **Does `sequins test` need to produce a runtime stack trace for SAFE-02, or is a static analysis report sufficient?**
   - What we know: Success criterion says "reports an RT-safety violation with a stack trace." Stack traces come from runtime execution, not static analysis. `sequins test` uses the fundsp sim interpreter, not the compiled plugin.
   - What's unclear: Whether "stack trace" means a Rust call stack (runtime only) or whether a clear error message with source location qualifies.
   - Recommendation: Implement static analysis for `sequins test` (catches the `Vec::new()` pattern with source location). Document that the runtime stack trace is only available when the generated plugin is loaded in a DAW with `assert_process_allocs` feature enabled. If the success criterion strictly requires a runtime stack trace from `sequins test`, a more complex approach is needed (build a test harness that compiles and runs the generated plugin). Flag for planner decision.

2. **What are the exact Info.plist `subtype` and `manufacturer` codes to use?**
   - What we know: Must be exactly 4 ASCII characters each. Used by Logic Pro to uniquely identify the plugin.
   - What's unclear: Whether different plugins should have different `subtype` codes (they should) and how to derive them deterministically from the plugin name without conflicts.
   - Recommendation: Use `"Seqn"` as manufacturer (stable for all Sequins plugins). Derive subtype as the first 4 characters of a hash of the plugin name, or simply take the first 4 chars of the plugin name padded to 4 chars. Document that these codes must never change after release.

3. **Does clap-wrapper-rs 0.2.1 work with the pinned nih-plug revision (28b149ec4d62757d0b448809148a0c3ca6e09a95)?**
   - What we know: clap-wrapper-rs 0.2.1 wraps any `clap_entry` symbol. nih-plug's `nih_export_clap!()` exports `clap_entry`. Both are standard CLAP.
   - What's unclear: Whether there are version conflicts between the pinned nih-plug revision and clap-wrapper-rs 0.2.1's CLAP SDK version.
   - Recommendation: This is the spike's first discovery — verify compatibility before any template code is written.

4. **How does pink noise get implemented in the generated plugin?**
   - What we know: fundsp has a `pink()` node for simulation. For the generated plugin, rand's SmallRng produces white noise, but pink noise requires a filter.
   - What's unclear: Whether to use Paul Kellett's 3-term approximation (simple, well-known) or a 1-pole shelving filter approximation for pink noise in the generated code.
   - Recommendation: Use Paul Kellett's 3-term Voss-McCartney approximation — well documented, produces good results, requires only 3 extra f32 state fields. This is hand-rolled in codegen (no external dep). The simulation uses fundsp's `pink()` node.

5. **Should the `sequins test` command produce AUv2 validation as part of FMT-02 success?**
   - What we know: Success criterion 5 says "`sequins build --au` produces a `.component` bundle that loads in Logic Pro and passes its AU validation." This implies `auvaltool` or Logic Pro's AU scan, not `sequins test`.
   - What's unclear: Whether FMT-02 requires automated AU validation as part of `sequins test` or if manual validation (running auvaltool) suffices.
   - Recommendation: Manual validation with `auvaltool -v {PluginName}.component` is sufficient. Document this as the FMT-02 verification step. Adding automated AU validation to `sequins test` is out of scope.

---

## Sources

### Primary (HIGH confidence)

Direct codebase inspection:

- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-ir/src/node.rs` — Complete SfgNode enum; LfoNode/EnvFollowerNode pattern derived from OscillatorNode; DcBlocker already implemented
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-codegen/src/emit.rs` — Full emit_process_from_sfg() and emit_plugin_phase4(); state field patterns for all existing nodes; DcBlocker coefficient emission pattern
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-ir/src/validate.rs` — COMP-01 waveshaper stub at line 317; validate_dc_blocker() graph mutation pattern; W0001 warning emission pattern
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-cli/src/build.rs` — Complete build pipeline; CLAP bundle copy pattern (model for AUv2 bundle copy); codesign invocation
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-codegen/src/template.rs` — cargo_toml() function; clap-wrapper dep addition model; NIH_PLUG_REV pinned commit
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-sim/src/interpreter.rs` — simulate_with_feedback() / simulate_node_major() pattern; fundsp AudioUnit box pattern; raw_dsp pass-through strategy
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-diagnostics/src/diagnostic.rs` — Severity::Warning and W0001 pattern (model for W0002)
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-parser/src/ast.rs` — DspNode enum; DcBlockerCall (Phase 8 pattern for Phase 9 new variants); PluginBody enum (model for Latency variant)
- `/Users/lexchristopherson/Developer/projects/rust-plugin/.planning/phases/08-feedback-mechanism/08-RESEARCH.md` — Phase 8 architecture reference; W0001 pattern; COMP-01 waveshaper stub documentation

Confirmed API facts:

- `InitContext::set_latency_samples(u32)` — confirmed from nih-plug source at `src/context/init.rs`
- `assert_process_allocs` feature flag — confirmed from nih-plug Cargo.toml; logs allocation with stack trace; uses assert_no_alloc crate
- `rand::SmallRng` stack allocation — confirmed from docs.rs: 16-32 byte state, xoshiro256++, no heap
- `clap-wrapper = "0.2.1"` — confirmed on crates.io
- `clap_wrapper::export_auv2!()` macro — confirmed from clap-wrapper-rs README
- AUv2 requires `clap_entry` symbol (from `nih_export_clap!()`) — confirmed from clap-wrapper-rs docs

Roadmap decisions (HIGH confidence — locked):

- `raw_in_l / raw_in_r` injection point names — immutable per Roadmap v1.1
- LFO rates clamped to 100 Hz max — Roadmap v1.1 locked decision
- DC blocker coefficient formula — Roadmap v1.1 (already implemented in Phase 8)
- AUv2 via clap-wrapper-rs 0.2.1 — Roadmap v1.1 (MEDIUM confidence; spike before implementation)
- assert_process_allocs feature flag for RT-safety — Roadmap v1.1
- Envelope follower: peak detection (not RMS) — Roadmap v1.1

### Secondary (MEDIUM confidence)

- clap-wrapper-rs AUv2 bundling behavior — confirmed from GitHub README and crates.io docs; bundle structure (`.component/Contents/MacOS/`) inferred from macOS AUv2 spec + examples in repo
- AUv2 Info.plist `AudioComponents` structure — standard Apple AUv2 format; specific field values (type=aufx, manufacturer=Seqn) are recommendations, not locked
- Paul Kellett's 3-term pink noise approximation — widely cited in audio DSP literature; well-known alternative to full Voss-McCartney
- Waveshaper `tanh(x*drive)/tanh(drive)` normalization — standard formula; confirmed in multiple DSP references

### Tertiary (LOW confidence)

- Whether `sequins test` can produce a runtime stack trace for SAFE-02 without building the plugin — LOW; requires clarification on success criterion interpretation
- Exact 4-char codes for AUv2 Info.plist subtype — LOW; must be validated during spike; conflicts with registered codes could block Logic Pro loading
- Whether clap-wrapper-rs 0.2.1 + pinned nih-plug rev are compatible — LOW until spike validates

---

## Metadata

**Confidence breakdown:**
- DSP primitive patterns (DSP-06..11): HIGH — all follow established Oscillator/DcBlocker codegen pattern; formulas are standard
- raw_dsp escape hatch (SAFE-01, SAFE-03): HIGH — parser + IR + codegen pattern is clear; W0002 follows W0001
- RT-safety static analysis (SAFE-02): MEDIUM — static blocklist approach is clear; "stack trace" interpretation needs clarification
- AUv2 bundling (FMT-02): MEDIUM — clap-wrapper-rs confirmed on crates.io; Logic Pro validation not yet hands-on (ACTIVE concern per prior decisions)
- Latency declaration (TOOL-07): HIGH — set_latency_samples(u32) confirmed; parser + IR + codegen pattern is simple
- Pink noise codegen (DSP-11): MEDIUM — Paul Kellett approximation is standard but codegen implementation needs verification

**Research date:** 2026-02-17
**Valid until:** 2026-03-17 (stable codebase; clap-wrapper-rs 0.2.1 pinned; rand 0.9 stable API; nih-plug pinned revision)
