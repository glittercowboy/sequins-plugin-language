# Sequins

## What This Is

Sequins is the first AI-native audio programming language — a new language built on Rust, designed from the ground up for AI (Claude) to write high-quality real-time audio plugins that compile to sellable, production-ready formats. It's a two-layer system: a high-level declarative DSL for 90% of plugin development (signal chains, parameters, UI), with the ability to drop into raw Rust for custom DSP when needed. Think SwiftUI meets Faust, built for the era where producers direct AI to build their tools.

## Core Value

A music producer with no coding knowledge can direct Claude to build a professional, sellable audio plugin using Sequins — and the result is correct, performant, and production-ready on the first try.

## Requirements

### Validated

(None yet — ship to validate)

### Active

- [ ] AI-native language design — one idiomatic way to do everything, self-documenting syntax, structurally prevents common audio bugs
- [ ] Declarative signal flow — code reads like a patch cable diagram (osc -> filter -> output)
- [ ] Two-layer architecture — high-level DSL for most work, raw Rust escape hatch for custom DSP
- [ ] Compiles to VST3 on macOS
- [ ] Real-time safe by design — the language prevents allocation in audio threads, denormals, buffer overflows at the type system level
- [ ] Declarative parameter system — knobs, sliders, switches with ranges, defaults, and units built into the language
- [ ] Rich compiler errors — Elm/Rust-quality messages that tell AI exactly what's wrong and how to fix it
- [ ] Near-instant compilation for fast AI feedback loops
- [ ] DSP simulation mode — test audio algorithms without full plugin build
- [ ] Prove the concept — build one complete, real plugin (effect or synth) in Sequins

### Out of Scope

- AU (Audio Unit) format — deferred to milestone 2
- CLAP format — deferred to milestone 2
- Windows / Linux targets — macOS first, cross-platform in milestone 2+
- Declarative GUI system — deferred to milestone 2 (use auto-generated default UI for v1)
- Commercial build pipeline (signing, notarization, installers) — deferred to milestone 2
- Plugin marketplace / ecosystem — future vision
- LSP (Language Server Protocol) — IDE support (autocomplete, inline errors, go-to-definition). Deferred to milestone 2+
- AAX (Pro Tools) format — low priority, future consideration

## Context

- Creator is a music producer who builds plugins by directing Claude Code, not by writing code directly
- Has successfully built VST/AU/CLAP plugins using JUCE + Claude Code — proven the AI-directed workflow works
- Existing Rust audio ecosystem includes `nih-plug`, `baseplug`, `vst-rs` — these are frameworks, not languages. Sequins goes a level above
- The "vibe coder" movement (AI-directed development) is growing rapidly — no audio language is designed for this workflow
- Faust and SuperCollider proved that audio-specific languages work — but they predate the AI era and aren't optimized for AI generation
- SwiftUI's declarative philosophy and Elixir/Ruby's emphasis on developer happiness are key design inspirations
- Language should feel minimal and expressive — maximum signal, zero ceremony

## Constraints

- **Language**: Built on Rust — compiles to native Rust code for performance and safety guarantees
- **Target**: macOS first (Apple Silicon + Intel)
- **Performance**: Real-time audio safe — no allocations, no locks, no unbounded operations in the audio path
- **AI-first**: Every design decision should ask "does this make AI-generated code more reliable?"
- **Opinionated**: One right way to do things. No flexibility for flexibility's sake
- **Plugin format**: VST3 for v1 (industry standard, widest compatibility)
- **Methodology**: Strict TDD — every compiler layer (lexer, parser, type checker, codegen) has clear input/output contracts, making test-first development the natural approach. Tests are the safety net that lets us move fast without breaking earlier layers

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| New language, not just a framework | Frameworks inherit host language complexity. A new language controls the entire developer (and AI) experience | — Pending |
| Two-layer design (DSL + Rust escape hatch) | Pure DSL would limit advanced DSP. Pure Rust defeats the purpose. Two layers gives simplicity by default, power when needed | — Pending |
| Rust as compilation target | Memory safety without GC, real-time safe, growing audio ecosystem, Cargo for dependency management | — Pending |
| AI-native as core design principle | First-mover in a real market gap. No audio language is designed for AI generation | — Pending |
| VST3 only for v1 | Prove the language works with one format before spreading across AU/CLAP | — Pending |
| macOS only for v1 | Creator's platform, most plugin producers on Mac, simplifies initial scope | — Pending |
| Declarative signal flow syntax | Code should read like a patch cable diagram — mirrors how producers think about audio | — Pending |
| Opinionated single-path design | Eliminates AI guesswork. One way to declare a parameter, one way to route audio, one way to structure a plugin | — Pending |
| Strict TDD throughout | Compiler layers have perfect input/output contracts — ideal TDD candidates. Tests prevent regression as language evolves, and give Claude instant verification that changes are correct | — Pending |

---
*Last updated: 2026-02-17 after initialization*
