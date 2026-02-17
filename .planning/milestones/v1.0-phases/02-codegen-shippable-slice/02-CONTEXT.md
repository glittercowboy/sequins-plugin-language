# Phase 2: Codegen + Shippable Slice - Context

**Gathered:** 2026-02-17
**Status:** Ready for planning

<domain>
## Phase Boundary

A minimal Sequins file compiles to a VST3 bundle that loads in Logic Pro and processes audio. This phase delivers: code generation from AST to nih-plug Rust, the `sequins build` CLI command, a gain plugin as proof-of-life, and VST3 validation in Logic Pro. The SFG IR is a minimal stub (gain→output only) — full SFG is Phase 3.

</domain>

<decisions>
## Implementation Decisions

### CLI experience
- Minimal output on success: `✓ Built GainPlugin.vst3 (1.2s)` — silence means success
- Verbose mode (`-v`) for stage-by-stage details
- Sequins-level errors only — if cargo/rustc fails internally, wrap it: "Internal compiler error — this is a Sequins bug, not yours" with `--debug` flag for raw output
- No auto-actions post-build (no Finder reveal, no auto-install) — just report the output path
- Build output lands in `./build/GainPlugin.vst3` — stays in project directory
- `sequins install` as separate convenience command — copies .vst3 to `~/Library/Audio/Plug-Ins/VST3/`

### Generated code style
- One file per plugin — single generated .rs with clear top-to-bottom flow: imports, params, plugin struct, process fn
- Origin-mapping comments: `// GENERATED: from gain.sqns line 5 — gain parameter` — maps Rust back to Sequins source, no verbose explanations
- Identifiers mirror .sqns names directly — `plugin GainPlugin` → struct `GainPlugin`, param `gain` → field `gain`
- Machine-owned code — overwritten on every build, never edited by hand

### Gain plugin behavior
- dB scale: -inf to +12 dB, default 0 dB (unity). Knob displays dB, internal math uses linear gain
- Standard VST3 hard bypass — output = input with zero processing when engaged
- Parameter smoothing enabled (~5-10ms) to prevent zipper artifacts during automation
- Plugin identity derived from .sqns: `plugin GainPlugin` → name "GainPlugin", vendor "Sequins" — no manual metadata block required

### Build pipeline
- `sequins build` runs `cargo build --release` on generated Rust project — user never sees cargo directly
- Build artifacts in `./build/`, cargo internals in `./target/`
- Always regenerate Rust on every build — cargo's own incremental compilation handles the rest
- Ad-hoc code signing (`codesign --force --sign -`) on the .vst3 bundle — no Apple Developer account needed, sufficient for local Logic Pro testing on Apple Silicon

### Claude's Discretion
- Exact parameter smoothing implementation (nih-plug's built-in smoother vs manual)
- Generated code internal structure (how nih-plug boilerplate is organized)
- Cargo project template structure (Cargo.toml generation, dependency management)
- Error message wording for internal compiler failures
- `sequins install` exact behavior (overwrite policy, symlink vs copy)

</decisions>

<specifics>
## Specific Ideas

- Success output should feel like Go's compiler — silence means success, one clean line on completion
- Generated Rust should read like a recipe: top-to-bottom, one file, anyone can follow the flow
- The gain plugin is proof-of-life, not a showcase — minimal but correct

</specifics>

<deferred>
## Deferred Ideas

None — discussion stayed within phase scope

</deferred>

---

*Phase: 02-codegen-shippable-slice*
*Context gathered: 2026-02-17*
