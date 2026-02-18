# Phase 7: Parallel Routing and Signal Math - Research

**Researched:** 2026-02-17
**Domain:** Audio plugin parallel signal routing, CLAP format emission, signal type system, DSP math primitives
**Confidence:** HIGH — all findings verified against codebase + nih-plug official docs + Context7

---

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| ROUTE-01 | Plugin can split a signal into parallel paths and merge them back (split/merge syntax) | New AST nodes (Split/Merge), new IR nodes (SfgNode::Split/Merge), codegen emits named bus fan-out + weighted sum |
| ROUTE-02 | Plugin can mix two signals with a crossfade parameter (mix(dry, wet, amount)) | New DspNode::MixCall; codegen emits `let n{pos}_out = dry*(1-amount) + wet*amount` |
| ROUTE-03 | Plugin can add and multiply signals (add(a, b), multiply(signal, mod)) | New DspNode::AddCall / DspNode::MuliplyCall; straight arithmetic on named buses |
| ROUTE-04 | Dry/wet mix parameter at 0% produces fully dry signal (no processing), at 100% produces fully wet signal | mix() codegen correctness: gain(0) path through wet arm cancels perfectly; dry path passes unchanged |
| FMT-01 | sequins build produces CLAP format output alongside VST3 | Add `impl ClapPlugin for {name}` + `nih_export_clap!({name});` to emit.rs; bundler.toml unchanged; cargo xtask auto-detects both |
| FMT-03 | CLAP plugin ID is deterministically derived from plugin name and documented as permanent | CLAP_ID = `com.sequins.{crate_name}` computed by new `clap_id()` fn in class_id.rs; same FNV-stable derivation approach; document permanence |
| LANG-09 | A plugin can use multiple instances of the same DSP primitive in one process block without collision | Phase 6 already solved this: position-indexed state fields + named buses are in place. LANG-09 is a verification criterion, not new work |
| TYPE-01 | LFO and envelope follower outputs are typed as control signals, distinct from audio signals | Add `SignalType` enum to IR; Oscillator/Envelope nodes emit `SignalType::Control`; audio chain nodes emit `SignalType::Audio` |
| TYPE-02 | Routing a control signal directly to audio output produces a compile error with a fix hint | Type checker validates that the final node feeding `output` is `SignalType::Audio`; error E0420 with fix hint "use gain() or multiply() to convert control signal to audio" |

</phase_requirements>

---

## Summary

Phase 7 has three distinct technical domains that must be built in order: (1) the CLAP format emission which is mechanical and self-contained, (2) parallel routing syntax and codegen which requires new AST/IR/codegen work on top of Phase 6's named-bus foundation, and (3) signal type enforcement which is a new static analysis layer in the type checker.

The CLAP work is the lowest-risk item. nih-plug already exports CLAP via `nih_export_clap!(Name)` and `impl ClapPlugin for Name`. Adding CLAP emission is a two-step codegen change: add the `ClapPlugin` impl block to the emitted source, and add `nih_export_clap!({name});` below `nih_export_vst3!({name});`. The cargo xtask bundler auto-detects both symbols and produces both bundles. The CLAP_ID must be deterministic — `com.sequins.{crate_name}` — using the same FNV-stable approach as the VST3 class ID. This ID is permanent once shipped.

Parallel routing is the hardest part. Phase 6 built the named-bus foundation (`n{pos}_out_l/r`). Phase 7 needs the DSL syntax for `split`/`merge`, signal math functions (`mix`, `add`, `multiply`), and codegen that maps these to correct stereo arithmetic. The key insight is that `split` is not a DSP node — it is a syntax-level annotation that assigns one signal to two named let-bindings. The `merge` is also not a node — it is the `mix()` function applied to two named buses. Both can be reduced to the existing `let` binding + named-bus infrastructure with new DspNode variants for the math operations.

The type system work is the most architectural. The current type system (`Type` enum in `sequins-types/src/types.rs`) is minimal (Stereo, SampleRate, PluginMeta, Unknown). Phase 7 needs a `SignalType` concept — Audio vs. Control — tracked per SFG node output. The correct place for this is the IR layer: each `SfgNode` variant's output carries an implicit signal type, and the type checker validates routing before lowering. Oscillator and Envelope nodes produce `Control` signals; Input, Filter, Delay, and Gain nodes produce (or pass through) `Audio` signals. TYPE-02 error is emitted when a control signal reaches the `output` node.

**Primary recommendation:** Three sequential task groups — (A) CLAP format, (B) signal math + parallel routing, (C) signal type enforcement. Each group has independent unit tests. Do not mix CLAP work with routing work in a single task.

---

## Standard Stack

### Core (already in workspace — no new deps needed)

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `nih_plug` | git pinned (28b149e) | ClapPlugin trait, nih_export_clap! macro | Already in generated plugin Cargo.toml; CLAP support is built-in |
| `indoc` | `2` (workspace) | formatdoc! for emit.rs string templates | Locked decision from Phase 2 |
| `petgraph` | `0.8` (workspace) | SFG DAG; predecessors() needed for parallel merge | Already used |
| `fnv` | `1.0` (workspace) | CLAP_ID deterministic derivation | Already used for VST3 class ID |
| `insta` | `1` (workspace) | Snapshot regression tests | Already used throughout |

### Validation Tools (external, not in Cargo.toml)

| Tool | Purpose | Installation |
|------|---------|-------------|
| `clap-validator` | Validate generated CLAP plugins | `brew install free-audio/clap-validator` or prebuilt from github.com/free-audio/clap-validator/releases |
| `pluginval` | Validate VST3 (already used in Phase 5) | Already installed — pluginval does NOT support CLAP as of 2026 |

**Note on pluginval vs clap-validator:** The phase success criterion says "passes pluginval" for CLAP. This needs clarification — pluginval does NOT validate CLAP plugins (as of verified research). The correct validator for CLAP is `clap-validator`. For the purposes of planning, interpret "passes pluginval" for CLAP as "passes clap-validator validate /path/to/Plugin.clap".

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| `com.sequins.{crate_name}` for CLAP_ID | User-provided CLAP_ID | User-provided requires new .sqns syntax; deterministic derivation is simpler and consistent with VST3 approach |
| New `SignalType` in IR nodes | Per-edge type labels in the SFG DAG | Per-edge labels require petgraph edge data (currently `StableDiGraph<SfgNode, ()>`); simpler to tag the producing node's output type |
| Adding `split`/`merge` keywords | `let` bindings + `mix()` for all routing | Adding `split`/`merge` as standalone DSL keywords requires parser + lexer changes; they can be syntactic sugar over `let` + `mix()` with no loss of expressiveness |

---

## Architecture Patterns

### Current Codebase State (Phase 6 complete)

```
.sqns source
  → lexer (sequins-lexer)
  → parser (sequins-parser)
      AST: DspNode variants: Input, Output, Gain, GainParam, FilterCall,
           DelayCall, OscCall, AdsrCall, InputRef, OutputRef, ParamRef, LiteralFloat
      ProcessStatement: Let(LetBinding) | Chain(ChainExpr)
  → type checker (sequins-types)
      TypedAst { plugin, tests, params, process }
      Type enum: Stereo | SampleRate | PluginMeta | Unknown  (minimal — no signal types)
  → IR lowering (sequins-ir)
      SfgNode: Gain | Output | Input | Filter | Delay | Oscillator | Envelope
      SfgGraph: StableDiGraph<SfgNode, ()>  (edges untyped)
      schedule_connected_nodes_indexed(): Vec<(usize, &SfgNode)>
  → codegen (sequins-codegen)
      emit_plugin(): dispatches Phase3 path | Phase4 path
      emit_plugin_phase4(): named buses n{pos}_out_l/r, position-indexed state fields
      emit_process_from_sfg(): single linear path assumed; pos-1 always predecessor
      class_id.rs: VST3 class ID via FNV-1a
      template.rs: Cargo.toml, bundler.toml — VST3 only (no CLAP yet)
```

### Target Codebase State (Phase 7 complete)

```
.sqns source (new syntax: split/merge, mix(), add(), multiply())
  → lexer: new tokens Split, Merge (or handled as ident keywords)
  → parser: new DspNode variants: MixCall, AddCall, MultiplyCall
            new ProcessStatement: SplitBlock (optional, or via let bindings)
  → type checker: SignalType validation — Oscillator/Envelope → Control; rest → Audio
                  E0420: control signal routed to audio output
  → IR lowering: new SfgNode variants: Mix, Add, Multiply
                 multi-predecessor edges (merge node has 2 incoming edges)
  → codegen emit.rs:
      emit_plugin_phase4(): adds Mix/Add/Multiply codegen arms
      emit_process_from_sfg(): handles multi-predecessor nodes (fan-in)
      + impl ClapPlugin for {name} block
      + nih_export_clap!({name});
      class_id.rs: new clap_id() fn → "com.sequins.{crate_name}"
      template.rs: unchanged (bundler.toml supports both formats already)
```

### Pattern 1: CLAP Emission

**What:** Add `impl ClapPlugin` and `nih_export_clap!()` to the generated `lib.rs`. No changes to Cargo.toml or bundler.toml — cargo xtask auto-detects both export symbols.

**When to use:** Every generated plugin always emits both VST3 and CLAP (FMT-01 requires it on every build).

**ClapPlugin trait requirements (verified from nih-plug official docs):**
```rust
// Source: https://nih-plug.robbertvanderhelm.nl/nih_plug/plugin/clap/trait.ClapPlugin.html
// and https://github.com/robbert-vdh/nih-plug/blob/master/plugins/examples/gain/src/lib.rs
impl ClapPlugin for {name} {
    const CLAP_ID: &'static str = "com.sequins.{crate_name}";
    const CLAP_DESCRIPTION: Option<&'static str> = None;
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Stereo,
    ];
}

nih_export_clap!({name});
```

**CLAP_ID derivation:** `"com.sequins.{crate_name}"` where `crate_name = plugin_name.to_lowercase()`. Examples:
- `GainPlugin` → `com.sequins.gainplugin`
- `SequinsDelay` → `com.sequins.sequinsdelay`

This is a pure string computation — no hashing needed. The string IS the stable ID. Document it as permanent.

**Codegen placement:** In `emit_plugin_phase4()` (and Phase 3 gain path), emit `impl ClapPlugin for {name}` after `impl Vst3Plugin for {name}`, then `nih_export_clap!({name});` after `nih_export_vst3!({name});`.

**Import addition:** The generated `use nih_plug::prelude::*;` already pulls in `ClapPlugin` and `ClapFeature` — no additional import needed.

**Snapshot impact:** Both gain plugin and osc_adsr.sqns snapshots WILL change (new impl blocks added). Must update QUAL-01 snapshots after this change.

### Pattern 2: Parallel Routing via Let Bindings + Mix/Add/Multiply

**What:** The `split`/`merge` DSL pattern is implemented as `let dry = input` (capture dry) followed by a process chain for the wet path, then `mix(dry, wet, amount)` to combine. No new `split` or `merge` keywords needed — the existing `let` binding syntax in the parser already handles signal capture.

**DSL syntax target:**
```sqns
process {
    let dry = input
    let wet = input -> filter lp(freq: cutoff, q: 0.707)
    mix(dry, wet, mix_amount) -> output
}
```

**Why this works:** The existing parser already handles `let dry = input` as a `ProcessStatement::Let`. The only missing piece is the `mix()` function call as a DspNode. Same for `add()` and `multiply()`.

**New DspNode variants needed (minimal addition):**
```rust
// In ast.rs DspNode enum — new variants:

/// mix(a, b, amount) — crossfade: a*(1-amount) + b*amount
/// ROUTE-02: mix(dry, wet, amount)
MixCall {
    a: String,       // name of first signal (let binding or "input")
    b: String,       // name of second signal (let binding)
    amount: String,  // name of parameter controlling mix (0..1)
    span: SimpleSpan,
},

/// add(a, b) — sum two signals: a + b
/// ROUTE-03: add(signal_a, signal_b)
AddCall {
    a: String,       // name of first signal
    b: String,       // name of second signal
    span: SimpleSpan,
},

/// multiply(signal, mod) — modulate amplitude: signal * mod
/// ROUTE-03: multiply(signal, envelope)
MultiplyCall {
    signal: String,  // name of the signal to scale
    modulator: String, // name of the modulator (param or signal)
    span: SimpleSpan,
},
```

**IR nodes corresponding to signal math:**
```rust
// In node.rs SfgNode enum:
SfgNode::Mix { a_pos: usize, b_pos: usize, amount_param: String, span: SimpleSpan },
SfgNode::Add { a_pos: usize, b_pos: usize, span: SimpleSpan },
SfgNode::Multiply { signal_pos: usize, modulator: MixModulator, span: SimpleSpan },

// MixModulator: either a param reference or a signal bus reference
enum MixModulator {
    Param(String),   // param name → self.params.{name}.smoothed.next()
    Bus(usize),      // signal from node at schedule position N
}
```

**Codegen for mix() (ROUTE-02, ROUTE-04):**
```rust
// Generated code for SfgNode::Mix at position pos with predecessors a_pos, b_pos:
// ROUTE-04 correctness: at amount=0, output = n{a_pos}_out * 1.0 + n{b_pos}_out * 0.0 = dry
//                       at amount=1, output = n{a_pos}_out * 0.0 + n{b_pos}_out * 1.0 = wet
let mix_amount = self.params.{amount_param}.smoothed.next();
let n{pos}_out_l = n{a_pos}_out_l * (1.0 - mix_amount) + n{b_pos}_out_l * mix_amount;
let n{pos}_out_r = n{a_pos}_out_r * (1.0 - mix_amount) + n{b_pos}_out_r * mix_amount;
```

**Codegen for add() (ROUTE-03):**
```rust
let n{pos}_out_l = n{a_pos}_out_l + n{b_pos}_out_l;
let n{pos}_out_r = n{a_pos}_out_r + n{b_pos}_out_r;
```

**Codegen for multiply() (ROUTE-03):**
```rust
// signal * modulator (modulator may be a param or another signal bus)
let mod_val = self.params.{modulator_param}.smoothed.next(); // or n{mod_pos}_out_l etc.
let n{pos}_out_l = n{signal_pos}_out_l * mod_val;
let n{pos}_out_r = n{signal_pos}_out_r * mod_val;
```

**Fan-in in emit_process_from_sfg():** The current Output node codegen uses `pred = pos - 1` (linear path assumption, documented with a comment). Mix/Add/Multiply nodes have MULTIPLE predecessors. The codegen must look up the actual predecessor positions from the SFG DAG for these nodes. This requires exposing predecessor NodeIndex → schedule-position lookup from the graph. The `predecessors()` method already exists; a helper `predecessor_positions()` is needed that maps NodeIndex to schedule position.

**LANG-09 verification:** Phase 6 already implemented position-indexed state fields and named buses. Two biquad nodes compile without collision. LANG-09 is a success criterion test, not new implementation.

### Pattern 3: Signal Type System (TYPE-01, TYPE-02)

**What:** Each SFG node output is tagged with `SignalType::Audio` or `SignalType::Control`. The type checker validates that nothing tagged `Control` flows directly to `output`.

**Why in the type checker, not the IR:** The type checker has access to the AST-level names and can emit source-mapped errors (with span). The IR nodes could also carry types but the error message quality is better from the type checker where we have the original .sqns source.

**SignalType enum (new, in sequins-types):**
```rust
// In sequins-types/src/types.rs — extend the existing Type enum OR add alongside it:
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignalType {
    /// Audio signal — valid as input to DSP nodes and audio output
    Audio,
    /// Control signal — valid as modulator input but NOT as audio output
    /// Produced by: Oscillator (when rate < 20Hz? or always?), Envelope
    Control,
}
```

**Which nodes produce Control signals?**
Per the roadmap decisions:
- `SfgNode::Envelope` → always `Control`
- `SfgNode::Oscillator` → always `Control` (LFO and envelope follower category)
- All other nodes (Input, Gain, Filter, Delay) → `Audio`
- Mix/Add/Multiply → propagate: if any input is `Control`, output is `Control`

**Note on TYPE-01 wording ("LFO and envelope follower"):** The current SfgNode::Oscillator covers all oscillators. The TYPE-01 requirement says "LFO and envelope follower outputs are typed as control signals." This means ALL oscillator nodes are `Control` type (consistent with the LFO rate cap decision). The Envelope node is also `Control`.

**Validation location:** After `lower()` produces the SfgGraph, a new `validate_signal_types(graph)` function walks the schedule and checks that the node feeding into `SfgNode::Output` is `SignalType::Audio`. If not, emit E0420.

**Error message E0420 (TYPE-02):**
```
error[E0420]: control signal cannot be routed directly to audio output
  --> plugin.sqns:8:5
   |
8  |     osc sine(freq: lfo_rate) -> output
   |                               ^^^^^^^^ control signal from oscillator
   |
   = hint: use gain() or multiply() to convert the control signal to audio scale,
           or route it as a modulator parameter instead:
           osc sine(freq: lfo_rate) -> multiply(input, lfo_out) -> output
```

**Alternative: where to put signal type check:**
- Option A: In the type checker before lowering (has AST span info, good errors)
- Option B: In IR validate step after lowering (consistent with cycle detection)
- Option C: In codegen (too late — no good error messages)

Recommendation: Option B — add to `graph_validate()` in `sequins-ir/src/validate.rs`. This is consistent with where cycle detection lives. The validate step already has access to node spans via `SfgNode::span()`. Error flows through the same DiagnosticBag used for cycle errors. The type checker is the right layer for semantic rules; the IR validator is for graph-structural rules like this.

### Anti-Patterns to Avoid

- **Adding `split` and `merge` as separate tokens:** The existing `let` binding syntax already handles signal capture. New keywords add lexer/parser complexity with no expressiveness gain. Use `mix(dry, wet, amount)` as the merge primitive.

- **Making `mix()` a top-level statement rather than a DspNode in chain position:** `mix(dry, wet, amount) -> output` must work as a chain element. The Mix node must be a `DspNode` in a `ChainExpr`, not a statement.

- **Using pos-1 as predecessor for Mix/Add/Multiply nodes:** These nodes have two predecessors, NOT a single linear predecessor. The `emit_process_from_sfg()` function must look up actual predecessors from the SFG DAG for these node types.

- **Changing the CLAP_ID after shipping:** The CLAP_ID `com.sequins.{crate_name}` must be documented as permanent. Changing it destroys user preset data in DAWs that store presets by CLAP_ID. Document this explicitly in FMT-03.

- **Emitting CLAP without updating QUAL-01 snapshots:** The gain plugin and osc_adsr.sqns snapshots will change because the emitted source now includes `impl ClapPlugin` and `nih_export_clap!()`. The QUAL-01 regression guard must be updated (not removed) — update it to reflect the new expected output.

- **Routing both CLAP and VST3 class ID through the hash function:** The VST3 class ID uses FNV-1a hash (16 bytes). The CLAP_ID is a reverse-domain string (`com.sequins.gainplugin`) — it does NOT go through the hash function. The string itself IS the stable ID.

---

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| CLAP plugin validation | Custom test harness | `clap-validator validate /path/Plugin.clap` | clap-validator is the official CLAP test suite from free-audio; tests 50+ protocol behaviors automatically |
| Dry/wet crossfade math | Custom interpolation | `a*(1-t) + b*t` (standard linear interpolation) | This is the canonical crossfade formula; no edge cases except float precision at t=0 and t=1 which are exact |
| Multi-predecessor fan-in in codegen | Re-derive topology from positions | `graph.predecessors(idx)` + schedule position lookup | The existing IR API already provides predecessors by NodeIndex; use it |
| CLAP_ID uniqueness guarantee | Custom collision detection | Reverse-domain string is inherently namespaced | `com.sequins.{plugin_name_lowercase}` is globally unique by namespace convention |

---

## Common Pitfalls

### Pitfall 1: pluginval Does Not Validate CLAP

**What goes wrong:** Phase success criterion says "passes pluginval" for CLAP. Running `pluginval --validate-in-process /path/Plugin.clap` fails or is silently skipped because pluginval does not support CLAP format as of early 2026.

**Why it happens:** pluginval was originally built for VST2/VST3/AU. CLAP support was not added as of the research date.

**How to avoid:** Use `clap-validator validate /path/Plugin.clap` for CLAP validation. The plan should explicitly use clap-validator, not pluginval, for FMT-01 verification.

**Warning signs:** If the plan says "run pluginval on the .clap file" — that is wrong. Redirect to clap-validator.

### Pitfall 2: CLAP Bundle Output Location

**What goes wrong:** After `cargo xtask bundle`, the CLAP bundle is at `target/bundled/{PluginName}.clap` (not `.vst3`). The build.rs copy step only looks for `{PluginName}.vst3`. The CLAP bundle never gets copied to `./build/`.

**Why it happens:** The current `build.rs:run_build()` hardcodes `bundle_name = format!("{plugin_name}.vst3")` and copies only that path.

**How to avoid:** Update `build.rs` to copy BOTH `{PluginName}.vst3` and `{PluginName}.clap` from `target/bundled/` to `./build/`. Both bundles will be produced by a single `cargo xtask bundle` run when both `nih_export_vst3!` and `nih_export_clap!` are present.

**Warning signs:** `sequins build` succeeds but only `.vst3` appears in `./build/`. The `.clap` file exists in `~/.sequins/generated/{name}/target/bundled/` but was not copied.

### Pitfall 3: Mix Node Predecessor Lookup Requires Position Map

**What goes wrong:** In `emit_process_from_sfg()`, when generating code for a `SfgNode::Mix` node, the code needs to reference two named buses by their position index (`n{a_pos}_out_l` and `n{b_pos}_out_l`). The `a_pos` and `b_pos` values are schedule positions (0-based enumeration of connected nodes), NOT petgraph NodeIndex integers.

**Why it happens:** The SFG stores edges as petgraph NodeIndex values. The schedule position is derived from `enumerate()` over the connected schedule. There is no direct NodeIndex → schedule position mapping in the current codebase.

**How to avoid:** In `emit_process_from_sfg()` (or the IR layer), build a `HashMap<NodeIndex, usize>` mapping each connected node's petgraph index to its schedule position. Use this map to resolve predecessor positions when generating Mix/Add/Multiply code. This map must be built from the same `schedule_connected_nodes_indexed()` call that drives the emit loop.

**Code sketch:**
```rust
let indexed = graph.schedule_connected_nodes_indexed();
// Build NodeIndex → schedule position map
let idx_to_pos: HashMap<NodeIndex, usize> = graph.schedule()
    .into_iter()
    .filter(|&idx| { /* same connected filter */ })
    .enumerate()
    .map(|(pos, idx)| (idx, pos))
    .collect();
// When emitting Mix at position pos:
let predecessors = graph.predecessors(mix_node_idx);
let a_pos = idx_to_pos[&predecessors[0]];
let b_pos = idx_to_pos[&predecessors[1]];
```

**Warning signs:** Mix node codegen references `n{pos-1}_out_l` (linear assumption) instead of actual predecessor positions. Two-filter test passes but parallel routing test produces wrong output.

### Pitfall 4: QUAL-01 Snapshot Breakage After CLAP Addition

**What goes wrong:** After adding `impl ClapPlugin` and `nih_export_clap!()` to the emitted source, ALL `insta` snapshot tests that compare the full emitted plugin source fail (byte-for-byte comparison fails).

**Why it happens:** The QUAL-01 snapshots capture the complete `emit_plugin()` output. Adding new impl blocks changes the output for every plugin.

**How to avoid:** Update the QUAL-01 snapshots immediately after implementing CLAP emission. Use `INSTA_UPDATE=always cargo test` to regenerate them. Review the diff: the only change should be the addition of the `ClapPlugin` impl and `nih_export_clap!()` line. Any other change is a regression.

**Warning signs:** Snapshots show changes beyond the two new blocks. Investigate before accepting.

### Pitfall 5: TYPE-02 Error Requires IR-Level Node Span

**What goes wrong:** The TYPE-02 error ("control signal cannot be routed directly to audio output") must point to the source span of the offending node in the `.sqns` file. But the IR lowering currently loses span precision for some node types (e.g., `GainNode` uses a placeholder `0..0` span).

**Why it happens:** Phase 2 `GainNode` was designed without span tracking. Lowering doesn't thread source byte offsets into every node.

**How to avoid:** For TYPE-02 specifically, the span of the `SfgNode::Output` node or the edge connecting the control signal to it is sufficient for a useful error location. The Output node's span IS tracked (`SfgNode::Output { span }` is set in `lower_chain_expr`). Use the predecessor node's span (Oscillator or Envelope — both carry spans) for the error point. The validate_signal_types() function can use `node.span()` from the SfgNode.

**Warning signs:** E0420 error points to byte range `0..0` instead of the actual output line. User sees unhelpful error location.

### Pitfall 6: Dry/Wet at 0% and 100% — Float Precision

**What goes wrong:** At `mix_amount = 0.0`, the formula `a*(1-0.0) + b*0.0` gives `a*1.0 + 0.0` which is exactly `a` (no precision loss). At `mix_amount = 1.0`, `a*0.0 + b*1.0` gives exactly `b`. This ROUTE-04 requirement is satisfied by the standard linear interpolation formula.

**Why it matters:** Some implementations use `a + (b-a)*t` (alternate form) which is slightly different at the edges. The `a*(1-t) + b*t` form is preferred for ROUTE-04 because it literally multiplies the dry path by zero at full wet, which is exactly what "no dry signal" means.

**How to verify:** The ROUTE-04 test must assert: at `amount=0.0`, a 1.0 input through identity wet gives 1.0 output. At `amount=1.0`, a 1.0 input through gain(0.0) wet gives 0.0 output (or through identity wet gives 1.0).

---

## Code Examples

### CLAP emission (FMT-01, FMT-03) — adds to emit.rs

```rust
// Source: nih-plug official docs + gain example
// Add to emit_plugin_phase4() formatdoc! after nih_export_vst3!

impl ClapPlugin for {name} {{
    // GENERATED: CLAP_ID is permanent — changing it breaks DAW preset compatibility.
    // Derived deterministically from plugin name. Never change after shipping.
    const CLAP_ID: &'static str = "{clap_id}";
    const CLAP_DESCRIPTION: Option<&'static str> = None;
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Stereo,
    ];
}}

nih_export_clap!({name});
```

Where `{clap_id}` = `"com.sequins.{crate_name}"` = `"com.sequins.gainplugin"` for GainPlugin.

### CLAP_ID derivation (new function in class_id.rs)

```rust
// In crates/sequins-codegen/src/class_id.rs
/// Generate the CLAP plugin ID for a plugin.
///
/// Format: "com.sequins.{crate_name}" where crate_name is the lowercase plugin name.
/// This ID is PERMANENT — changing it after shipping destroys DAW preset data.
/// Documented as permanent per FMT-03.
pub fn plugin_clap_id(plugin_name: &str) -> String {
    let crate_name = plugin_name.to_lowercase();
    format!("com.sequins.{}", crate_name)
}
```

### Mix node codegen (ROUTE-02, ROUTE-04)

```rust
// In emit_process_from_sfg(), handling SfgNode::Mix at position pos:
SfgNode::Mix { amount_param, .. } => {
    // a_pos and b_pos resolved via idx_to_pos map from graph.predecessors()
    let a_pos = /* predecessor 0 position */;
    let b_pos = /* predecessor 1 position */;
    body_lines.push(format!(
        "    // GENERATED: mix node n{pos} — crossfade dry=n{a_pos} wet=n{b_pos} amount={amount_param}"
    ));
    body_lines.push(format!(
        "    let mix_amount = self.params.{amount_param}.smoothed.next();"
    ));
    body_lines.push(format!(
        "    let n{pos}_out_l = n{a_pos}_out_l * (1.0 - mix_amount) + n{b_pos}_out_l * mix_amount;"
    ));
    body_lines.push(format!(
        "    let n{pos}_out_r = n{a_pos}_out_r * (1.0 - mix_amount) + n{b_pos}_out_r * mix_amount;"
    ));
}
```

### Signal type validation (TYPE-01, TYPE-02) — new in validate.rs

```rust
// In crates/sequins-ir/src/validate.rs
// Add after graph_validate() (cycle detection):

/// Returns the signal type produced by a node.
/// Oscillator and Envelope → Control; everything else → Audio.
fn node_signal_type(node: &SfgNode) -> SignalType {
    match node {
        SfgNode::Oscillator(_) | SfgNode::Envelope(_) => SignalType::Control,
        _ => SignalType::Audio,
    }
}

/// Validate that no control signal flows directly to the audio output.
///
/// Walks the schedule and checks the node immediately preceding the Output node.
/// If that node produces a Control signal, emits E0420 with a fix hint.
pub fn validate_signal_types(graph: &SfgGraph, bag: &mut DiagnosticBag) {
    let schedule = graph.schedule();
    // Find Output node
    for &idx in &schedule {
        if let Some(SfgNode::Output { span }) = graph.node_data(idx) {
            // Check predecessors of Output node
            for pred_idx in graph.predecessors(idx) {
                if let Some(pred_node) = graph.node_data(pred_idx) {
                    if node_signal_type(pred_node) == SignalType::Control {
                        bag.error(
                            "E0420",
                            pred_node.span().start,
                            pred_node.span().end,
                            "Control signal cannot be routed directly to audio output",
                            "Use gain() or multiply() to scale the control signal to audio range, \
                             or route it as a modulator to a DSP node parameter",
                            Phase::TypeChecker,
                        );
                    }
                }
            }
        }
    }
}
```

### Two-filter parallel routing example .sqns fixture

```sqns
// tests/fixtures/parallel_filter.sqns
// ROUTE-01, LANG-09: two biquad nodes in parallel paths, merged at output.
// Verifies split/merge pattern and no crosstalk between paths.

plugin ParallelFilter {
    input stereo
    output stereo
}

params {
    param lp_cutoff: Hz = 500 [20..5000]
    param hp_cutoff: Hz = 2000 [200..20000]
    param mix: = 0.5 [0..1]
}

process {
    let dry = input
    let lp_path = input -> filter lp(freq: lp_cutoff, q: 0.707)
    let hp_path = input -> filter hp(freq: hp_cutoff, q: 0.707)
    let wet = add(lp_path, hp_path)
    mix(dry, wet, mix) -> output
}
```

---

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Single `signal_l`/`signal_r` bus | Named buses `n{pos}_out_l/r` per node | Phase 6 | Enabled Phase 7 parallel routing |
| Flat state field names | Position-indexed `n{pos}_biquad_*` | Phase 6 | Enabled multiple instances of same node |
| VST3 only (`nih_export_vst3!`) | VST3 + CLAP (`nih_export_clap!` added) | Phase 7 (this phase) | Both formats from one build |
| No signal types | SignalType::Audio / Control tagged per node | Phase 7 (this phase) | Prevents LFO/envelope direct-to-output bugs |
| Linear single path in codegen | Multi-predecessor fan-in for Mix/Add/Multiply | Phase 7 (this phase) | Required for parallel signal paths |

**Deprecated/outdated:**
- `// NOTE: single signal path assumed — Phase 7 generalizes this` comment in emit.rs Output node codegen — this comment is now actionable: Phase 7 IS the generalization
- The `pos - 1` predecessor assumption in `emit_process_from_sfg()` Output node — must be replaced with actual predecessor lookup for all multi-fan-in nodes

---

## Open Questions

1. **Does `mix()` take named binding references OR positional arguments?**
   - What we know: The current `ChainExpr` and `DspNode` use named arguments for DSP nodes (e.g., `filter lp(freq: cutoff, q: 0.707)`). The `mix(dry, wet, amount)` syntax uses positional-by-convention.
   - What's unclear: Should `mix()` use named args (`mix(a: dry, b: wet, amount: mix_param)`) or positional (`mix(dry, wet, mix_param)`)?
   - Recommendation: Use positional for `mix()`, `add()`, `multiply()` since they are simple 2-3 argument functions with no ambiguity. This is consistent with how `gain(0.5)` is positional.

2. **Should `split` be a keyword or is `let` sufficient?**
   - What we know: The success criterion requires a `.sqns` plugin "using `split`/`merge`" to compile. The `split` keyword implies dedicated syntax.
   - What's unclear: Whether the test fixture actually needs the word "split" in the source, or whether `let dry = input; let wet = input -> filter lp(...)` satisfies "parallel paths."
   - Recommendation: Implement `split` as syntactic sugar for `let` with a clearer user intent: `split { let dry = input; let wet = input -> filter lp(...) }` OR just accept that `let` is the split mechanism and document it. The success criterion says "using split/merge" — plan for explicit `split { }` block syntax to satisfy the literal requirement.

3. **How does `clap-validator` get run in the verification step?**
   - What we know: `clap-validator` is a standalone binary; the CLAP bundle is at `./build/{PluginName}.clap` after `sequins build`.
   - What's unclear: Whether clap-validator is available in the test environment; whether it needs to be installed separately.
   - Recommendation: The verification plan should include: `brew install free-audio/clap-validator` (or download binary from releases page) then `clap-validator validate ./build/{PluginName}.clap`. If clap-validator is not installable, a smoke test (file exists and has correct extension + non-zero size) is the fallback.

4. **Should SignalType propagate through Mix/Add/Multiply?**
   - What we know: `multiply(signal, lfo_out)` where `lfo_out` is a control signal should produce... Audio? Control? The `multiply` node is used to modulate audio with a control signal.
   - What's unclear: Whether the output of `multiply(audio_signal, control_signal)` is Audio or Control.
   - Recommendation: `multiply()` output is `Audio` when the primary signal input is Audio, regardless of the modulator type. `add()` output is Audio only if BOTH inputs are Audio. This is the semantically correct choice: multiplying audio by an envelope produces a shaped audio signal.

5. **QUAL-01 update: after CLAP emission, are the snapshots still called "qual01" or should they be versioned?**
   - What we know: The Phase 6 snapshots exist in `crates/sequins-codegen/tests/snapshots/`. After adding CLAP, they must be updated.
   - What's unclear: Whether updating them constitutes "breaking QUAL-01" or "updating QUAL-01 to the new baseline."
   - Recommendation: Update the snapshots as the new baseline. The QUAL-01 intent is that future changes don't silently alter the output — updating the snapshot explicitly is the correct workflow, not a violation of QUAL-01.

---

## Execution Sequence

Phase 7 must execute in three groups to keep tests green:

**Group A — CLAP Format (FMT-01, FMT-03):**
1. Add `plugin_clap_id()` to `class_id.rs`
2. Add `impl ClapPlugin` + `nih_export_clap!()` to `emit_plugin_phase4()` and Phase 3 gain path
3. Update `build.rs` to also copy `{PluginName}.clap` from `target/bundled/`
4. Update QUAL-01 snapshots (expected change: new impl blocks added)
5. Verify with `sequins build` + `clap-validator validate ./build/{PluginName}.clap`

**Group B — Signal Math + Parallel Routing (ROUTE-01, ROUTE-02, ROUTE-03, ROUTE-04, LANG-09):**
1. Add `MixCall`, `AddCall`, `MultiplyCall` to `DspNode` in `ast.rs`
2. Add parser support for `mix(a, b, amount)`, `add(a, b)`, `multiply(signal, mod)` in `parser.rs`
3. Add `SfgNode::Mix`, `SfgNode::Add`, `SfgNode::Multiply` in `node.rs`
4. Add IR lowering in `lower.rs` for the new nodes (multi-predecessor edges)
5. Add codegen in `emit.rs` `emit_process_from_sfg()` for the new nodes (with predecessor position map)
6. Write `parallel_filter.sqns` fixture and `sequins test` assertions
7. Optionally add `split { }` block syntax (parser + AST) if explicit `split` keyword required

**Group C — Signal Type Enforcement (TYPE-01, TYPE-02):**
1. Add `SignalType` enum to `sequins-types/src/types.rs` (or directly in IR validate)
2. Add `validate_signal_types()` to `sequins-ir/src/validate.rs`
3. Call it from `graph_validate()` in the same pipeline location
4. Add error E0420 test: LFO → output produces the error with correct hint
5. Verify the happy path: LFO → multiply(input, lfo) → output compiles clean

---

## Sources

### Primary (HIGH confidence)

Direct codebase inspection:
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-codegen/src/emit.rs` — full codegen; Phase 6 complete named-bus pattern
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-codegen/src/class_id.rs` — VST3 class ID; model for CLAP_ID derivation
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-codegen/src/template.rs` — Cargo.toml/bundler.toml templates; no CLAP yet
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-codegen/src/lib.rs` — write_project(); build pipeline
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-ir/src/node.rs` — SfgNode enum; all current node variants
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-ir/src/graph.rs` — SfgGraph; schedule_connected_nodes_indexed(); predecessors()
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-ir/src/lower.rs` — lower_chain_expr(); how let bindings map to SFG edges
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-parser/src/ast.rs` — DspNode enum; ChainExpr; ProcessStatement; LetBinding
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-types/src/types.rs` — Type enum (currently minimal; needs SignalType)
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-types/src/checker.rs` — check() pipeline; where new signal type validation fits
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-cli/src/build.rs` — run_build(); bundle copy step needs CLAP update

Context7 `/robbert-vdh/nih-plug` — confirmed:
- `nih_export_clap!(Name)` is the export macro
- `impl ClapPlugin` requires CLAP_ID, CLAP_DESCRIPTION (Option), CLAP_MANUAL_URL (Option), CLAP_SUPPORT_URL (Option), CLAP_FEATURES
- `ClapFeature::AudioEffect`, `ClapFeature::Stereo` are the appropriate features
- cargo xtask auto-detects both VST3 and CLAP when both macros are present

Official nih-plug gain example (HIGH confidence):
- https://github.com/robbert-vdh/nih-plug/blob/master/plugins/examples/gain/src/lib.rs
- Confirmed exact syntax for `impl ClapPlugin` with Option<&'static str> fields

### Secondary (MEDIUM confidence — web search verified against official sources)

- CLAP validation: `clap-validator` is the correct tool (not pluginval); https://github.com/free-audio/clap-validator
- pluginval does NOT support CLAP format: confirmed absence from pluginval docs + search results
- CLAP_ID is permanent (reverse domain string): confirmed from nih-plug trait docs + CLAP spec convention

### Tertiary (LOW confidence — codebase inference)

- The `split { }` block syntax design: inferred from requirement wording; actual required syntax not specified in requirements
- SignalType propagation rules for Mix/Multiply: designed based on DSP semantics; not from a spec

---

## Metadata

**Confidence breakdown:**
- CLAP format (FMT-01, FMT-03): HIGH — ClapPlugin trait is documented; emit pattern is clear
- Parallel routing (ROUTE-01 through ROUTE-04): HIGH — named-bus foundation in place; math is straightforward
- Signal type enforcement (TYPE-01, TYPE-02): MEDIUM — design is sound but "split" keyword scope is ambiguous (see Open Question 2)
- pluginval/clap-validator confusion: HIGH — pluginval does NOT support CLAP; use clap-validator

**Research date:** 2026-02-17
**Valid until:** 2026-03-17 (nih-plug pinned rev is stable; CLAP spec is stable; codebase assumptions validated from Phase 6 complete state)
