# Phase 10: Regression Hardening and Reference Plugin — Research

**Researched:** 2026-02-18
**Domain:** Snapshot regression review, DAW validation (AU + CLAP), reference plugin composition, preset round-trip
**Confidence:** HIGH — findings based on direct codebase inspection of Phases 6–9 artifacts and prior research docs

---

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| POC-02 | One complete reference plugin exercising parallel routing, feedback, and at least two new v1.1 primitives, validated in a DAW | Reference plugin must use `split`/`merge`, a `feedback()` node, an `lfo` node, and an `env_follower` node; the combination has never been compiled together — codegen and simulation need a combined fixture test; DAW load must be confirmed by Lex in Logic Pro (AU) or Ableton/Bitwig (CLAP) |
</phase_requirements>

---

## Summary

Phase 10 is an integration and validation phase — no new language features are added. The work breaks into three parallel tracks: (1) snapshot regression audit, (2) reference plugin creation and DAW validation, and (3) preset round-trip verification.

The snapshot audit is mechanical. There are 84 `.snap` files across all crates. The success criterion states "no batch-accepted diffs remain." Since `cargo test --workspace` passes with 0 failures and no `.snap.new` pending files exist, all snapshots are currently accepted and stable. The audit task is to review the content of each snapshot and confirm each diff from v1.1 phases (6–9) was intentional — not batch-accepted — and that QUAL-01 guard tests remain green on `gain.sqns` and `osc_adsr.sqns`.

The reference plugin is the most technically interesting task. No existing fixture combines `split {}`, `feedback()`, `lfo`, and `env_follower` in one `.sqns` file. The task requires authoring this fixture, verifying it compiles and passes `sequins test`, then building it with `--au` and having Lex load it in Logic Pro. The combination exercises every major codegen path from Phases 7–9 simultaneously, making it a true end-to-end integration test for the whole v1.1 codebase. The reference plugin is also the deliverable for POC-02.

Preset round-trip is a DAW-side verification: Logic Pro must recall AUv2 parameter values after a session close/open, and a CLAP host (Ableton Live is installed; no Bitwig) must do the same. nih-plug handles this via `#[derive(Params)]` and stable `#[id]` attributes — these are already emitted. The risk is not missing infrastructure but whether the generated IDs are correctly short (6-char limit), which the codebase enforces. Ableton 12 Suite is installed; CLAP is directly loadable from the `.clap` bundle produced by `sequins build`.

**Primary recommendation:** Execute in three sequential plans — (1) snapshot audit + QUAL-01 green gate, (2) reference plugin `.sqns` fixture + codegen test + `sequins test` passing, (3) DAW load + preset round-trip confirmed by Lex. Keep them separate because the snapshot audit is a gate before touching any code.

---

## Standard Stack

### Core (all already in workspace — no new dependencies)

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `insta` | `1` (workspace) | Snapshot regression review workflow | `cargo insta review` for per-snapshot diff inspection; `INSTA_UPDATE=always` for deliberate updates |
| `sequins-codegen` | workspace | Reference plugin code emission | All codegen paths for the reference plugin already implemented in Phases 6–9 |
| `sequins-sim` | workspace | Simulation for `sequins test` on reference plugin | All node types (split, feedback, lfo, env_follower) are handled in `interpreter.rs` |
| `codesign` | macOS built-in | Ad-hoc signing of `.component` and `.clap` bundles | Already used in `build.rs`; ad-hoc signing confirmed sufficient for Logic Pro in Phase 9 |

### Snapshot Review Workflow

```bash
# Review all pending snapshots one at a time:
cargo insta review

# Re-generate specific snapshot after intentional change:
INSTA_UPDATE=always cargo test -p sequins-codegen

# Verify QUAL-01 guards pass (byte-identical for gain.sqns and osc_adsr.sqns):
cargo test -p sequins-codegen test_qual01_gain_fixture_byte_identical
cargo test -p sequins-codegen test_qual01_osc_adsr_fixture_byte_identical
```

### Build and Install Workflow for DAW Validation

```bash
# Build reference plugin with AU support:
cargo run --manifest-path crates/sequins-cli/Cargo.toml -- build examples/reference_plugin.sqns --au

# Install AU component to Logic Pro's scan path:
cargo run --manifest-path crates/sequins-cli/Cargo.toml -- install examples/reference_plugin.sqns

# Validate with auval before asking Lex:
auval -v aufx Refe Seqn
```

---

## Architecture Patterns

### Reference Plugin Design

The reference plugin must satisfy POC-02: parallel routing (`split`/`merge`), a feedback path, an LFO modulating a parameter, and an envelope follower. The minimum viable composition that exercises all four:

```sqns
plugin ReferencePlugin {
    input stereo
    output stereo
}

params {
    param lfo_rate: Hz = 2 [0.1..20]
    param lfo_depth: = 0.5 [0..1]
    param ef_attack: ms = 10 [1..100]
    param ef_release: ms = 100 [1..500]
    param fb_delay: ms = 80 [10..500]
    param fb_amount: = 0.4 [0..0.99]
    param mix: = 0.5 [0..1]
}

process {
    // Parallel routing with split
    split {
        let dry = input
        let tracked = input -> env_follower(attack: ef_attack, release: ef_release)
        let wet_path = input -> delay(time: fb_delay, feedback: fb_amount)
    }

    // Feedback on the delay path
    let fb_sig = feedback(wet_path)
    let wet = add(wet_path, fb_sig) -> dc_blocker

    // LFO modulates the wet/dry mix output
    let lfo_mod = lfo sine(rate: lfo_rate, depth: lfo_depth)
    let modulated = multiply(wet, lfo_mod)

    mix(dry, modulated, mix) -> output
}

test reference_basic {
    signal impulse
    assert signal_nonzero
    assert no_denormals
}
```

**Codegen implications of this design:**
- `split {}` desugars to multiple `let` bindings — already handled by `convert_raw_process_block()` in `parser.rs`
- `env_follower` in a `split` path places it as a signal branch — the IR lowers it as a normal node from the `input` bus
- `feedback(wet_path)` uses `EdgeKind::Feedback` on the `StableDiGraph` — handled since Phase 8
- `lfo` produces a `SfgNode::Lfo` with `SignalType::Control` — already validated by `validate_signal_types()`
- `multiply(wet, lfo_mod)` with an audio and control predecessor — already classified as `Audio` output per Phase 7 decision
- `dc_blocker` is auto-inserted if missing (COMP-01) but explicit here is also valid
- All state fields in the generated struct will be position-indexed (`n{pos}_*`) — no collision risk

**Key risk:** No existing fixture exercises `env_follower` inside a `split {}` block combined with `feedback()` and `lfo` in the same process block. This combination might reveal IR lowering edge cases where split branch signals are incorrectly wired. The simulation `interpreter.rs` handles all individual node types in the sample-major loop, but the order of predecessor lookups for `multiply(wet, lfo_mod)` where `wet` crosses a `feedback` subgraph boundary needs verification.

### Snapshot Audit Process

The 84 snapshots are distributed across crates:
- `sequins-lexer/tests/snapshots/` — lexer token output (stable since Phase 1)
- `sequins-parser/tests/snapshots/` — AST parse output (stable since Phase 4)
- `sequins-types/tests/snapshots/` — type error messages (stable since Phase 4)
- `sequins-codegen/tests/snapshots/` — generated Rust source (last modified in Phases 6–9)
- `sequins-diagnostics/tests/snapshots/` — diagnostic rendering (stable since Phase 1)
- `sequins-sim/tests/snapshots/` — simulation output (if any)

The v1.1 codegen snapshots that changed are:
- `snapshots__parallel_filter_codegen.snap` — Phase 7
- `snapshots__feedback_delay_codegen.snap` — Phase 8
- `snapshots__lfo_tremolo_codegen.snap` — Phase 9
- `snapshots__cargo_toml_au_template.snap` — Phase 9 (AU flag)
- `snapshots__emit_plugin_au.snap` — Phase 9 (AU export macro)
- `snapshots__qual01_gain_fixture.snap` — Phase 6 (QUAL-01 ground truth, should be stable since)
- `snapshots__qual01_osc_adsr_fixture.snap` — Phase 6 (QUAL-01 ground truth, should be stable since)

The QUAL-01 guard tests (`test_qual01_gain_fixture_byte_identical`, `test_qual01_osc_adsr_fixture_byte_identical`) are the primary regression gate. If these pass, the v1.0 output is intact.

### Preset Round-Trip Mechanism

nih-plug handles preset save/recall automatically through `#[derive(Params)]`:
- **VST3/CLAP:** Parameter state is serialized as a JSON blob keyed by `#[id = "..."]` attribute values. The `#[id]` is the sole serialization key — the field name and display name are irrelevant to host recall.
- **AUv2:** clap-wrapper-rs bridges the CLAP state save/restore interface to the AU `AUPropertyListener` mechanism. The AU host (Logic Pro) calls the save/restore hooks provided by clap-wrapper, which then calls nih-plug's CLAP state implementation.

The current codegen already emits `#[id = "..."]` attributes (truncated to 6 characters for the 6-char limit). The codegen helper `emit_short_id()` at line ~623 of `emit.rs` handles the truncation. For the reference plugin with parameters named `lfo_rate`, `lfo_depth`, `ef_attack`, `ef_release`, `fb_delay`, `fb_amount`, `mix`, the generated IDs will be: `lfo_ra`, `lfo_de`, `ef_att`, `ef_rel`, `fb_del`, `fb_amo`, `mix` (or their 6-char truncations). These must be unique — the codegen has logic to avoid collision.

**Preset round-trip test procedure (human-required):**
1. Load the reference plugin in Logic Pro on a track
2. Set all parameters to non-default values
3. Save the project (Cmd+S)
4. Close and reopen Logic Pro and the project
5. Verify all parameters are restored to the saved values

For CLAP (Ableton Live 12 Suite is installed):
1. Load the `.clap` bundle on an audio track
2. Set parameters to non-default values
3. Save the Ableton project
4. Close and reopen Ableton + project
5. Verify parameter values are restored

---

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Preset serialization | Custom JSON serializer | `#[derive(Params)]` + nih-plug state | nih-plug handles VST3/CLAP/AU state via the `Params` trait; any custom approach breaks format compatibility |
| Snapshot review tooling | Manual diff scripts | `cargo insta review` | `insta` already in workspace; per-snapshot interactive review built-in |
| AU validation | Writing custom test harness | `auval -v aufx {type} {mfr}` | Apple's official validator; already used in Phase 9 |
| Signal type collision in split blocks | Adding special-case IR logic | Use existing `validate_signal_types()` | Already handles control vs. audio enforcement on all edge types including split branches |

---

## Common Pitfalls

### Pitfall 1: Batch-Accepting Snapshots Instead of Per-File Review

**What goes wrong:** Running `cargo insta review --accept-all` accepts every pending diff including regressions in `qual01_gain_fixture` and `qual01_osc_adsr_fixture`.

**Why it happens:** Volume of v1.1 snapshot changes (6+ codegen snapshots changed) creates pressure to approve everything at once.

**How to avoid:** Run `cargo insta review` interactively. For each snapshot, verify the diff is explained by the corresponding plan change. For QUAL-01 snapshots specifically: any change that is NOT accompanied by an explicit `gain.sqns` or `osc_adsr.sqns` change is a regression and must be reverted before acceptance.

**Warning signs:** No `.snap.new` files currently exist — all 84 snapshots are accepted. The audit task is confirming these were individually reviewed, not finding pending diffs.

### Pitfall 2: Reference Plugin env_follower in Split Branch Routing Wiring

**What goes wrong:** The `env_follower` inside a `split {}` block may receive the wrong input signal if the IR lowers the split branch predecessors incorrectly. Specifically, `env_follower` expects to track `input` amplitude, but if the predecessor lookup uses the wrong `NodeIndex`, it may receive the `dry` signal instead.

**Why it happens:** `split {}` desugars to multiple `let` bindings at convert time. Each binding creates a chain from a source node. The `env_follower` binding `let tracked = input -> env_follower(...)` must wire from the `Input` node directly, not from the previously computed `dry` binding.

**How to avoid:** Write the reference plugin fixture and run `sequins test` before attempting a DAW build. The `signal_nonzero` assertion on an impulse input verifies the env_follower is receiving signal.

**Warning signs:** `sequins test reference_plugin.sqns` passes but env_follower output is zero.

### Pitfall 3: LFO + Feedback Interaction in Sample-Major Loop

**What goes wrong:** In `simulate_with_feedback()`, the LFO node generates a control signal that is read by `multiply(wet, lfo_mod)`. If the `multiply` node's predecessor lookup looks up `wet` before its sample-major value is written (because `wet` depends on `feedback()`), the multiply sees `0.0`.

**Why it happens:** The sample-major loop processes nodes in topological order. With feedback, the `Feedback` node reads prev-cycle state. If topological ordering places `multiply` before `add(wet_path, fb_sig)`, the `wet` predecessor value isn't in `current_sample` yet.

**How to avoid:** The IR schedule from `schedule_connected_nodes_indexed()` uses `toposort()` on Signal edges only (EdgeKind::Signal filtered view). Feedback edges are excluded from toposort. This means the order is: Input → split branches → feedback reads prev-state → add → dc_blocker → multiply → output. This should be correct. Verify with `sequins test` and a `signal_nonzero` assertion.

**Warning signs:** `sequins test` passes but output is suspiciously low (near zero) when LFO is in the chain.

### Pitfall 4: CLAP Preset Recall Fails in Ableton (Not Bitwig)

**What goes wrong:** The success criterion mentions "Bitwig or Reaper" for CLAP validation, but neither is installed. Ableton Live 12 Suite is installed and supports CLAP since Ableton 11.1+.

**Why it happens:** The roadmap was written when Bitwig was the expected CLAP host. The actual installed software is Ableton 12 Suite, which has CLAP support.

**How to avoid:** Use Ableton Live 12 Suite as the CLAP validation host. The `.clap` bundle produced by `sequins build` is a macOS directory format; Ableton on macOS scans `~/Library/Audio/Plug-Ins/CLAP/` for CLAP bundles. Copy the `.clap` bundle there before opening Ableton.

**Warning signs:** Ableton doesn't show the plugin in the plugin browser — check that the `.clap` bundle is in the correct scan path and the plugin is ad-hoc codesigned.

### Pitfall 5: 6-Character ID Collision in Reference Plugin Parameters

**What goes wrong:** The reference plugin has params `lfo_rate` and `lfo_depth` — both truncate to `lfo_ra` and `lfo_de` respectively, which are unique. But if two params truncate identically (e.g., `fb_delay` → `fb_del` and `fb_depth` → `fb_dep`, unique) there's no collision. The risk is subtle: `ef_attack` → `ef_att` and `ef_attenuation` → `ef_att` would collide.

**How to avoid:** Verify the generated `#[id = "..."]` attributes in the codegen snapshot test for the reference plugin fixture. The existing codegen logic in `emit.rs` around line 623 handles uniqueness — check it's actually deduplicating.

**Warning signs:** Rust compile error in the generated plugin: "duplicate #[id] attribute value".

### Pitfall 6: AU Subtype Collision with Phase 9 GainPlugin

**What goes wrong:** The Info.plist `subtype` field is derived from the first 4 characters of the plugin name. `ReferencePlugin` → `Refe`, `GainPlugin` → `Gain`. These are distinct. But if two plugins happen to share the same first-4-char prefix and manufacturer (`Seqn`), `auval` will report a collision and Logic Pro may load the wrong one.

**How to avoid:** Choose a plugin name for the reference plugin that produces a unique 4-char prefix. `ReferencePlugin` (`Refe`) is distinct from `GainPlugin` (`Gain`), `LfoTremolo` (`LfoT`), `FeedbackDelay` (`Feed`), etc.

---

## Code Examples

### Reference Plugin Fixture (complete composition)

```sqns
// examples/reference_plugin.sqns
// POC-02: Reference plugin exercising parallel routing, feedback, LFO, and envelope follower.
// This fixture is the end-to-end validation artifact for Phase 10.
plugin ReferencePlugin {
    input stereo
    output stereo
}

params {
    param lfo_rate: Hz = 2 [0.1..20]
    param lfo_depth: = 0.5 [0..1]
    param ef_attack: ms = 10 [1..100]
    param ef_release: ms = 100 [1..500]
    param fb_delay: ms = 80 [10..500]
    param fb_amount: = 0.4 [0..0.99]
    param mix: = 0.5 [0..1]
}

process {
    split {
        let dry = input
        let envelope = input -> env_follower(attack: ef_attack, release: ef_release)
        let delayed = input -> delay(time: fb_delay, feedback: fb_amount)
    }
    let fb_sig = feedback(delayed)
    let wet = add(delayed, fb_sig) -> dc_blocker
    let lfo_mod = lfo sine(rate: lfo_rate, depth: lfo_depth)
    let modulated = multiply(wet, lfo_mod)
    mix(dry, modulated, mix) -> output
}

test reference_nonzero {
    signal impulse
    assert signal_nonzero
    assert no_denormals
}
```

### Snapshot Test for Reference Plugin

Add to `crates/sequins-codegen/tests/snapshots.rs`:

```rust
/// POC-02: Regression guard for reference_plugin.sqns codegen output.
///
/// Verifies the combined split/feedback/lfo/env_follower plugin compiles
/// to well-formed Rust source. This is the primary integration test for Phase 10.
#[test]
fn test_reference_plugin_fixture_codegen() {
    let output = emit_from_fixture("reference_plugin.sqns");
    insta::assert_snapshot!("reference_plugin_codegen", output);

    // All four v1.1 feature types must appear in generated code:
    assert!(output.contains("lfo_phase"), "reference plugin must contain LFO phase state");
    assert!(output.contains("fb_prev_l"), "reference plugin must contain feedback state");
    assert!(output.contains("ef_level"), "reference plugin must contain env_follower level state");
    assert!(output.contains("mix"), "reference plugin must contain mix parameter");
    assert!(!output.contains("Mutex"), "generated code must not contain Mutex");
}
```

### Snapshot Audit Commands

```bash
# Verify all tests pass clean:
cargo test --workspace

# Check no pending .snap.new files:
find . -name "*.snap.new" | wc -l   # must be 0

# QUAL-01 guard: byte-identical for v1.0 fixtures:
cargo test -p sequins-codegen -- test_qual01

# Interactive review if any pending:
cargo insta review
```

### CLAP Installation for Ableton

```bash
# Copy the .clap bundle to Ableton's scan path:
cp -r build/ReferencePlugin.clap ~/Library/Audio/Plug-Ins/CLAP/

# Verify codesign:
codesign --display --verbose build/ReferencePlugin.clap

# Ableton will rescan on next launch or via: Preferences > Plugins > Rescan
```

---

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Batch `cargo insta review --accept-all` | Per-snapshot review with QUAL-01 guard tests as backstop | Phase 6 (QUAL-01 established) | Regressions in gain.sqns output are caught before any batch-accept |
| Bitwig as CLAP validation host | Ableton Live 12 Suite (CLAP supported since 11.1) | Ableton 12 Suite is installed; Bitwig is not | Use Ableton for CLAP preset round-trip; document in success criteria |
| AUv2 via nih-plug directly | AUv2 via clap-wrapper-rs 0.2.1 wrapping CLAP export | Phase 9 | auval passes; Logic Pro load confirmed pending Lex's eyes |

---

## Open Questions

1. **Does `env_follower` inside a `split {}` branch compile and simulate correctly?**
   - What we know: `split {}` desugars to multiple `let` bindings; `env_follower` lowering is implemented; both are independently tested
   - What's unclear: No fixture tests the combination; split+env_follower wiring may have an IR edge case
   - Recommendation: Write the reference plugin fixture, run `sequins test`, check that `signal_nonzero` passes. If it fails, investigate the IR predecessor lookup for the env_follower node.

2. **Does Ableton Live 12 Suite support CLAP preset state recall?**
   - What we know: Ableton 12 added CLAP support; nih-plug's CLAP implementation handles state via `clap_plugin_state` extension
   - What's unclear: Ableton's implementation of the CLAP state extension may differ from Bitwig or Reaper — specific version behavior
   - Recommendation: Test it empirically. If Ableton fails preset recall, the fallback DAW criterion becomes Logic Pro AU only (which is fully tested). Document the finding.

3. **Do the 84 existing snapshots have any unexplained content changes from v1.1 phases?**
   - What we know: `cargo test --workspace` passes 0 failures; no `.snap.new` files exist; QUAL-01 guard tests are present
   - What's unclear: Whether any snapshot was batch-accepted during v1.1 development (the git log would show this via commit messages)
   - Recommendation: Check git log for commits containing `INSTA_UPDATE=always` without corresponding `.sqns` changes. If found, re-run those specific tests and compare current output against the snapshot to verify correctness.

4. **What happens to the `envelope` binding in the reference plugin if nothing reads from it?**
   - What we know: The reference plugin uses `env_follower` to track input amplitude, but the `modulated` signal doesn't use `envelope` directly
   - What's unclear: Does `schedule_connected_nodes_indexed()` include disconnected nodes (unreachable from output), and does codegen emit dead state fields?
   - Recommendation: Either connect `envelope` to the output path (e.g., use it to gate the `multiply` depth) or accept that `schedule_connected_nodes_indexed()` filters disconnected nodes via the `has_edges` predicate. Verify behavior and update the fixture design accordingly.

---

## Sources

### Primary (HIGH confidence)

- Direct codebase inspection — `crates/sequins-codegen/tests/snapshots.rs`, `crates/sequins-sim/src/interpreter.rs`, `crates/sequins-cli/src/build.rs`, `crates/sequins-codegen/src/emit.rs`
- Phase 9 Verification Report (`09-VERIFICATION.md`) — confirmed auval pass, 197 tests green, 0 `.snap.new` files
- Phase 8 Plan Summaries (`08-*.md`) — feedback EdgeKind decisions, 1-sample-delay guarantee
- Phase 7 Plan Summaries (`07-*.md`) — split/merge lowering, signal type classification

### Secondary (MEDIUM confidence)

- nih-plug Context7 docs (`/robbert-vdh/nih-plug`) — `#[derive(Params)]` + `#[id]` preset serialization mechanism confirmed
- `/Users/lexchristopherson/Developer/projects/rust-plugin/discussions/presets.md` — preset system design discussion (future roadmap, not current implementation); confirms the current implementation uses nih-plug's built-in `Params` derive
- Phase 6 Research doc (`06-RESEARCH.md`) — snapshot review workflow, QUAL-01 pattern

### Tertiary (LOW confidence — verify empirically)

- Ableton Live 12 CLAP preset recall behavior: based on Ableton's stated CLAP support since 11.1, not hands-on tested for state round-trip with nih-plug generated plugins

---

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — no new dependencies; all tooling already in workspace and validated in Phases 6–9
- Architecture: HIGH — reference plugin design derived from existing tested fixtures; open question around env_follower in split is identified and has a verification path
- Pitfalls: HIGH — derived from prior pitfalls docs and direct code inspection; Ableton CLAP behavior is MEDIUM (empirical test required)

**Research date:** 2026-02-18
**Valid until:** 2026-03-20 (stable domain; no fast-moving dependencies)
