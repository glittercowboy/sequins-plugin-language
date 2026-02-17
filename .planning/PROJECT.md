# Sequins

## What This Is

Sequins is the first AI-native audio programming language — a complete compiler that transforms `.sqns` source files into production-ready VST3 audio plugins. Built on Rust, designed for AI (Claude) to write. The compiler pipeline covers lexing, parsing, type checking, signal flow graph IR, code generation (to nih-plug Rust), and bundling. Includes a DSP simulation mode (`sequins test`) for validating signal math without a DAW.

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

### Active

#### v1.1: Ship-Ready Language

**Formats:**
- [ ] AU (Audio Unit) format output
- [ ] CLAP format output

**Language routing:**
- [ ] Parallel signal paths (split/merge for dry/wet, parallel processing)
- [ ] Feedback mechanism (controlled feedback for delay, reverb)
- [ ] Signal math operations (mix, add, multiply on signals)

**DSP primitives:**
- [ ] Multi-waveform LFO (sine, triangle, saw, square)
- [ ] Envelope follower (input amplitude tracking for compressors, gates)
- [ ] Allpass filter (phaser/reverb building block)
- [ ] Waveshaper (distortion, saturation, soft clipping)
- [ ] DC blocker (prevents DC offset in feedback paths)
- [ ] Noise generator (white/pink noise)

**Safety & escape hatch:**
- [ ] `raw_dsp {}` escape hatch — drop to safe Rust for custom DSP
- [ ] RT-safety enforcement — allocation in signal path = compile error

**Toolchain:**
- [ ] Latency declaration (`latency: N samples`) for lookahead effects

**Quality fixes:**
- [ ] Fix dry/wet mix (parallel dry path, 0% = fully dry)
- [ ] Oscillator/ADSR end-to-end .vst3 build test
- [ ] Rebuild release binary

### Out of Scope

- Windows / Linux targets — macOS first, cross-platform later
- Declarative GUI system — use nih-plug auto-generated UI
- Commercial build pipeline (signing, notarization, installers) — dev mode only
- Plugin marketplace / ecosystem — future vision
- LSP / IDE integration — CLI-only
- AAX (Pro Tools) format — low priority
- MIDI instrument support (polyphony, note events) — effects-first, synths in v2.0
- Full modulation routing system — v2.0 (v1.1 adds LFO + envelope follower as primitives)
- Multi-bus / sidechain — stereo main I/O only
- Hot-reload / live coding — fast recompile is sufficient
- Visual / dataflow patching — text-first (AI generates text)

## Context

Shipped v1.0 with 9,100 lines of Rust across 7 crates + 71 lines of Sequins fixtures.

**Tech stack:** Rust, logos (lexer), chumsky (parser), petgraph (SFG IR), indoc (codegen templates), fundsp (DSP simulation), nih-plug (plugin framework)

**Crate structure:**
- `sequins-diagnostics` — error infrastructure (DiagnosticBag, ariadne rendering, JSON output)
- `sequins-lexer` — tokenizer (logos-based, newline-as-token)
- `sequins-parser` — parser + AST (chumsky, error recovery)
- `sequins-types` — type checker (AudioContext, canonical form, param validation)
- `sequins-ir` — Signal Flow Graph IR (petgraph DAG, topological scheduling)
- `sequins-codegen` — code generation (nih-plug Rust templates, auto-bypass, param serialization)
- `sequins-sim` — DSP simulation (fundsp interpreter, signal assertions)
- `sequins-cli` — CLI (`sequins build`, `sequins test`, `sequins install`)

**v1.0 validation:**
- pluginval strictness 5 passes (all 15 test suites)
- Logic Pro on Apple Silicon — GainPlugin and SequinsDelay both load and process audio
- Ad-hoc codesign sufficient for Logic Pro (no developer certificate needed)

**Known v1.0 limitations:**
- mix param is not true dry/wet (0% = muted, no parallel dry path)
- RT-safety zones annotated in AST but not enforced (by design for v1.x)
- Oscillator and ADSR codegen tested via fixture but no musically useful plugin uses them yet

## Constraints

- **Language**: Built on Rust — compiles to native Rust code for performance and safety guarantees
- **Target**: macOS first (Apple Silicon + Intel)
- **Performance**: Real-time audio safe — no allocations, no locks, no unbounded operations in the audio path
- **AI-first**: Every design decision should ask "does this make AI-generated code more reliable?"
- **Opinionated**: One right way to do things. No flexibility for flexibility's sake
- **Plugin format**: VST3 + AU + CLAP for v1.1 (covers 95%+ of DAWs)
- **Methodology**: Strict TDD — every compiler layer has clear input/output contracts with snapshot tests

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| New language, not just a framework | Frameworks inherit host language complexity. A new language controls the entire developer (and AI) experience | ✓ Good — DSL surface is dramatically simpler than raw nih-plug |
| Two-layer design (DSL + Rust escape hatch) | Pure DSL would limit advanced DSP. Pure Rust defeats the purpose | ⚠️ Revisit — raw_dsp escape hatch not yet implemented (v1.x) |
| Rust as compilation target | Memory safety without GC, real-time safe, growing audio ecosystem, Cargo for dependency management | ✓ Good — nih-plug + cargo build produces working VST3 reliably |
| AI-native as core design principle | First-mover in a real market gap. No audio language is designed for AI generation | ✓ Good — canonical forms and rich errors make AI generation reliable |
| VST3 only for v1 | Prove the language works with one format before spreading across AU/CLAP | ✓ Good — simplified scope, validated in Logic Pro |
| macOS only for v1 | Creator's platform, most plugin producers on Mac, simplifies initial scope | ✓ Good — CI also runs on Linux for cross-platform readiness |
| Declarative signal flow syntax | Code should read like a patch cable diagram — mirrors how producers think about audio | ✓ Good — `->` chains are readable and compile correctly |
| Opinionated single-path design | Eliminates AI guesswork. One way to declare a parameter, one way to route audio | ✓ Good — type checker enforces canonical form (E0300 series) |
| Strict TDD throughout | Compiler layers have perfect input/output contracts — ideal TDD candidates | ✓ Good — 100% of changes verified by snapshot + integration tests |
| String template codegen over quote!/syn | formatdoc! preserves // GENERATED: comments which prettyplease strips | ✓ Good — human-readable output, easy to debug |
| SFG IR built twice (stub then full) | Phase 2 ships without waiting for full IR; Phase 3 replaces internals | ✓ Good — shippable slice gate cleared quickly |
| fundsp for DSP simulation | Mature Rust DSP library, f32 throughout, AudioUnit trait | ✓ Good — reference tests validate signal math in <2s |
| Generated projects in ~/.sequins/ | Avoids nih-plug chdir_workspace_root conflict with Sequins source tree | ✓ Good — clean workspace isolation |

## Current Milestone: v1.1 Ship-Ready Language

**Goal:** Make Sequins a complete effects programming language — parallel routing, feedback, LFO/envelope primitives, AU+CLAP formats, RT-safety enforcement, and raw Rust escape hatch.

**Target features:**
- Parallel signal paths and feedback mechanism (unlocks dry/wet, reverb, chorus, etc.)
- Multi-waveform LFO + envelope follower (unlocks tremolo, compressor, gate, phaser)
- AU + CLAP format output (triples DAW coverage)
- `raw_dsp {}` escape hatch + RT-safety enforcement (delivers on two-layer architecture promise)
- Additional DSP primitives: allpass, waveshaper, DC blocker, noise generator
- Latency declaration for lookahead effects

---
*Last updated: 2026-02-17 after v1.1 milestone start*
