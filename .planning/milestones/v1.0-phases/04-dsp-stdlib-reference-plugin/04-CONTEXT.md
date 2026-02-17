# Phase 4: DSP Stdlib + Reference Plugin - Context

**Gathered:** 2026-02-17
**Status:** Ready for planning

<domain>
## Phase Boundary

Complete the v1 DSL surface: all standard DSP primitives (biquad filter, delay line, oscillator, ADSR envelope), full parameter syntax with units and ranges, signal routing with `->` chains, and one reference plugin (SequinsPingPong) that proves the language. Sequins is primarily AI-authored (Claude writes .sqns from user direction) but should look elegant enough that musician-coders who read it think "damn, this language is excellence."

</domain>

<decisions>
## Implementation Decisions

### Parameter syntax
- Typed declaration style: `param freq: Hz = 440 [20..20000]` — type-first, value separate
- Display names auto-derived from identifier: `cutoff_freq` shows as "Cutoff Freq" in DAW; optional override with `param cutoff_freq "Cutoff": Hz = 1000`
- Implicit smart scaling by unit type: Hz gets log scaling, dB gets linear, ms gets log — no explicit `log`/`linear` annotation needed
- Parameter groups with nesting: `envelope { param attack: ms = 10 [1..1000] ... }` — groups params visually in .sqns AND in DAW UI

### DSP primitive behavior
- **Biquad filter:** Mode fixed per instance, not a runtime parameter. `filter lp(freq: 1000, q: 0.7)` — no mode-switching artifacts, AI declares intent clearly
- **Delay line:** Feedback with safety cap at 0.99. `delay(time: 500ms, feedback: 0.5)` — musically useful repeating echoes, no runaway risk
- **Oscillator:** Four waveforms in v1: sine, saw, square, triangle. `osc sine(freq: 440)` / `osc saw(freq: 440)` — mode fixed per instance like filters
- **ADSR envelope:** Fixed standard exponential curves, no configurable curve shape. `adsr(attack: 10ms, decay: 100ms, sustain: 0.7, release: 200ms)` — sounds correct out of the box

### Signal routing
- `->` chains for sequential processing: `input -> filter lp(freq: 1000) -> gain(0.8) -> output`
- Split/mix syntax for parallel chains: `input -> split { dry: gain(0.5), wet: delay(500ms) -> gain(0.5) } -> output` — explicit named branches
- Auto stereo handling: stereo by default (matches I/O declaration), mono primitives auto-expand. Explicit L/R only when needed: `channel { left: ..., right: ... }`
- Named buses with let bindings: `let compressed = input -> compressor(...)` — reusable signal references, prevents DSP duplication
- Top-to-bottom section layout: `params { ... }` then `process { input -> ... -> output }` — reads like a document, AI generates in logical order

### Reference plugin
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

</decisions>

<specifics>
## Specific Ideas

- "Damn, this language is excellence" — the aesthetic bar for syntax. Sequins is AI-authored but should impress musician-coders who read it
- Plugin named "SequinsPingPong" — brands the showcase as a Sequins product
- Feedback filter makes it sound like a real delay (EchoBoy, Valhalla Delay quality direction) — each repeat gets darker/warmer
- The .sqns file should be self-evident: a music producer reading it should understand what each section does without knowing Rust

</specifics>

<deferred>
## Deferred Ideas

None — discussion stayed within phase scope

</deferred>

---

*Phase: 04-dsp-stdlib-reference-plugin*
*Context gathered: 2026-02-17*
