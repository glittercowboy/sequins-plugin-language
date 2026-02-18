# Sequins

## What This Is

Sequins is the first AI-native audio programming language — a complete compiler that transforms `.sqns` source files into production-ready VST3, CLAP, and AU audio plugins. Built on Rust, designed for AI (Claude) to write. The compiler pipeline covers lexing, parsing, type checking, signal flow graph IR, code generation (to nih-plug Rust), and bundling. Includes parallel signal routing, feedback paths, six DSP primitives, a raw Rust escape hatch, and DSP simulation mode (`sequins test`) for validating signal math without a DAW.

## Core Value

A music producer with no coding knowledge can direct Claude to build a professional, sellable audio plugin using Sequins — and the result is correct, performant, and production-ready on the first try.

## Requirements

### Validated

- ✓ AI-native language design — one canonical way per construct, self-documenting syntax — v1.0
- ✓ Declarative signal flow — `input -> filter -> gain -> output` compiles to working audio — v1.0
- ✓ Compiles to VST3 on macOS (Apple Silicon + Intel) — v1.0
- ✓ Declarative parameter system — `param freq: Hz = 440 [20..20000]` with ranges, defaults, units — v1.0
- ✓ Rich compiler errors — Elm-quality messages with line numbers, correction hints, AI-comprehensible — v1.0
- ✓ DSP simulation mode — `sequins test` validates signal math in <2s without a DAW — v1.0
- ✓ Proof of concept — SequinsDelay reference plugin loads and processes audio in Logic Pro — v1.0
- ✓ Parallel signal paths — split/merge for dry/wet, parallel processing — v1.1
- ✓ Feedback mechanism — controlled feedback with compiler-enforced 1-sample delay — v1.1
- ✓ Signal math operations — mix, add, multiply on signals with correct dry/wet behavior — v1.1
- ✓ Multi-waveform LFO — sine, triangle, saw, square with rate clamping — v1.1
- ✓ Envelope follower — input amplitude tracking (peak detection, 0.0–1.0 output) — v1.1
- ✓ Allpass filter — Schroeder first-order formula for phaser/reverb building blocks — v1.1
- ✓ Waveshaper — tanh soft-clip distortion/saturation with auto DC blocker — v1.1
- ✓ DC blocker — automatic sample-rate-derived coefficient — v1.1
- ✓ Noise generator — white and pink noise with stack-allocated RNG — v1.1
- ✓ `raw_dsp {}` escape hatch — drop to safe Rust for custom DSP — v1.1
- ✓ RT-safety static analysis — allocation in raw_dsp = compile error (E0600) — v1.1
- ✓ CLAP format output alongside VST3 — v1.1
- ✓ AU (Audio Unit) format output via clap-wrapper-rs — v1.1
- ✓ Latency declaration — `latency: N` reports static latency to DAW — v1.1
- ✓ Control signal type system — LFO/envelope typed as control, direct-to-output blocked (E0420) — v1.1
- ✓ Algebraic loop detection — feedback without delay = compile error (E0321) — v1.1
- ✓ Auto DC blocker insertion — compiler auto-inserts after feedback/waveshaper with warning (W0001) — v1.1
- ✓ Multiple same-type DSP primitives — position-indexed state fields prevent collision — v1.1
- ✓ Reference plugin — split/feedback/LFO/envelope follower validated in Logic Pro + Ableton — v1.1

### Active

(No active requirements — define next milestone with `/gsd:new-milestone`)

### Out of Scope

- Windows / Linux targets — macOS first, cross-platform later
- Declarative GUI system — use nih-plug auto-generated UI
- Commercial build pipeline (signing, notarization, installers) — dev mode only
- Plugin marketplace / ecosystem — future vision
- LSP / IDE integration — CLI-only
- AAX (Pro Tools) format — Avid SDK complexity, commercial license required
- MIDI instrument support (polyphony, note events) — effects-first, synths in v2.0
- Full modulation routing system (CV matrix) — v2.0 (v1.1 adds LFO + envelope follower as primitives)
- Multi-bus / sidechain — stereo main I/O only
- Hot-reload / live coding — fast recompile is sufficient
- Visual / dataflow patching — text-first (AI generates text)
- Stereo-independent processing — requires per-channel routing graph, v2.0
- Dynamic latency changes — known CLAP wrapper crash bug (nih-plug issue #177), static only
- LFO rates > 100 Hz — aliasing risk at audio rate, clamped in codegen

## Context

Shipped v1.1 with 14,528 lines of Rust across 8 crates + 395 lines of Sequins fixtures.

**Tech stack:** Rust, logos (lexer), chumsky (parser), petgraph (SFG IR), indoc (codegen templates), fundsp (DSP simulation), nih-plug (plugin framework, glittercowboy fork), clap-wrapper-rs (AUv2 wrapping), rand (noise RNG)

**Crate structure:**
- `sequins-diagnostics` — error infrastructure (DiagnosticBag, ariadne rendering, JSON output, Severity::Warning)
- `sequins-lexer` — tokenizer (logos-based, newline-as-token)
- `sequins-parser` — parser + AST (chumsky, error recovery, split/feedback/raw_dsp syntax)
- `sequins-types` — type checker (AudioContext, canonical form, param validation)
- `sequins-ir` — Signal Flow Graph IR (petgraph DAG, EdgeKind::Signal/Feedback, topological scheduling, validation passes)
- `sequins-codegen` — code generation (nih-plug Rust templates, named-bus model, VST3+CLAP+AU export)
- `sequins-sim` — DSP simulation (fundsp interpreter, signal assertions, sample-major feedback loop)
- `sequins-cli` — CLI (`sequins build`, `sequins test`, `sequins install`, `--au` flag)

**v1.1 validation:**
- 197 tests pass across all crates, 0 failures
- pluginval strictness 5 passes (VST3)
- auval passes (AUv2)
- Logic Pro + Ableton — ReferencePlugin loads and processes audio
- Preset save/recall round-trips correctly (VST3 state UI refresh fixed via nih-plug fork)

**Known v1.1 tech debt:**
- `sequins test` missing 3 validation passes present in `sequins build` (test/build parity gap)
- W0001/W0002 warnings only visible in `--verbose` mode
- SAFE-02 provides source-location spans instead of runtime stack traces

## Constraints

- **Language**: Built on Rust — compiles to native Rust code for performance and safety guarantees
- **Target**: macOS first (Apple Silicon + Intel)
- **Performance**: Real-time audio safe — no allocations, no locks, no unbounded operations in the audio path
- **AI-first**: Every design decision should ask "does this make AI-generated code more reliable?"
- **Opinionated**: One right way to do things. No flexibility for flexibility's sake
- **Plugin format**: VST3 + CLAP + AU (covers 95%+ of DAWs)
- **Methodology**: Strict TDD — every compiler layer has clear input/output contracts with snapshot tests
- **nih-plug**: Using glittercowboy fork (rev fe4ad2b) for state UI refresh fix — re-sync when upstream fixes land

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| New language, not just a framework | Frameworks inherit host language complexity. A new language controls the entire developer (and AI) experience | ✓ Good — DSL surface is dramatically simpler than raw nih-plug |
| Two-layer design (DSL + Rust escape hatch) | Pure DSL would limit advanced DSP. Pure Rust defeats the purpose | ✓ Good — raw_dsp {} implemented in v1.1, locked injection points (raw_in_l/r, raw_out_l/r) |
| Rust as compilation target | Memory safety without GC, real-time safe, growing audio ecosystem, Cargo for dependency management | ✓ Good — nih-plug + cargo build produces working VST3/CLAP/AU reliably |
| AI-native as core design principle | First-mover in a real market gap. No audio language is designed for AI generation | ✓ Good — canonical forms and rich errors make AI generation reliable |
| VST3 only for v1, tri-format for v1.1 | Prove the language works with one format before spreading across AU/CLAP | ✓ Good — CLAP via nih_export_clap!(), AU via clap-wrapper-rs |
| macOS only | Creator's platform, most plugin producers on Mac, simplifies initial scope | ✓ Good — CI also runs on Linux for cross-platform readiness |
| Declarative signal flow syntax | Code should read like a patch cable diagram — mirrors how producers think about audio | ✓ Good — `->` chains + split/merge readable and compile correctly |
| Opinionated single-path design | Eliminates AI guesswork. One way to declare a parameter, one way to route audio | ✓ Good — type checker enforces canonical form (E0300 series) |
| Strict TDD throughout | Compiler layers have perfect input/output contracts — ideal TDD candidates | ✓ Good — 197 tests, 85 snapshots, all green |
| String template codegen over quote!/syn | formatdoc! preserves // GENERATED: comments which prettyplease strips | ✓ Good — human-readable output, easy to debug |
| fundsp for DSP simulation | Mature Rust DSP library, f32 throughout, AudioUnit trait | ✓ Good — reference tests validate signal math in <2s |
| Generated projects in ~/.sequins/ | Avoids nih-plug chdir_workspace_root conflict with Sequins source tree | ✓ Good — clean workspace isolation |
| EdgeKind enum for feedback | Feedback edges excluded from toposort, feedback state in plugin struct fields | ✓ Good — 1-sample delay enforced by write-back ordering |
| Named-bus codegen (n{pos}_out_l/r) | Position-indexed output variables enable parallel routing without variable collision | ✓ Good — foundation for split/merge, multi-filter plugins |
| nih-plug fork for state UI refresh | Upstream doesn't notify host after IComponent::set_state(); no generated-code workaround | ✓ Good — minimal patch, re-sync when upstream fixes |
| Static RT-safety analysis | Source-location spans more useful than runtime stack traces for .sqns authors | ✓ Good — E0600 with file:line:column; nih-plug assert_process_allocs as runtime backstop |
| LFO rate clamped to 100 Hz | Aliasing risk at audio rate; control-rate modulation is the v1.x scope | ✓ Good — documented limitation, prevents bad-sounding plugins |

---
*Last updated: 2026-02-18 after v1.1 milestone completion*
