# Phase 3: Signal Flow Graph + DSP Simulation - Context

**Gathered:** 2026-02-17
**Status:** Ready for planning

<domain>
## Phase Boundary

The SFG IR is complete and `sequins test` lets Claude validate DSP math in milliseconds without a DAW or cargo build. The graph representation models audio flow between DSP nodes, the topological scheduler orders them, cycle detection prevents invalid graphs, and the simulation backend (fundsp) validates the gain primitive against reference output. No new DSP primitives are added — that's Phase 4.

</domain>

<decisions>
## Implementation Decisions

### Test output & feedback
- Minimal summary on pass: just test count + pass/fail + timing (e.g. `3/3 tests passed (12ms)`)
- Signal-focused diagnostics on failure: show expected vs actual signal values at the divergence point with sample index
- Claude-first with human glanceability: structured output Claude can parse reliably, with enough formatting (colors, check/cross marks) that Lex can glance and know pass/fail
- `--json` flag for structured output, matching Phase 1's diagnostics JSON pattern

### Assertion language
- Focused starter set for Phase 3: `signal_nonzero`, `output_matches_reference`, `no_denormals` — expand in Phase 4 with more primitives
- Test assertions live inline in .sqns files via a `test` block
- Tolerance-based reference matching (e.g. 1e-6 epsilon), not bit-exact — accounts for float rounding between simulation and real output
- Test syntax should be elegant and consistent with the Sequins language feel — Claude's discretion on exact syntax design

### Error reporting for graph issues
- Reuse Phase 1's diagnostics system (DiagnosticBag + ariadne rendering) — error codes in the E0400-E0449 reserved range
- Cycle detection shows the full cycle path (e.g. `filter -> delay -> filter`)
- All graph errors are source-mapped back to .sqns line numbers using existing span infrastructure
- Graph validation happens at compile time (before codegen) — structural problems caught immediately, fail fast

### Simulation fidelity & scope
- Numerically close matching, not bit-exact — simulation (fundsp) and real output (nih-plug codegen) match within tolerance (1e-6)
- Test signals for Phase 3: impulse (single sample spike) and silence (all zeros) — sufficient to fully validate gain behavior
- Fixed 44100 Hz sample rate for simulation — gain is sample-rate-independent, variable rates matter for Phase 4 filters
- Target speed: under 500ms for `sequins test` — should feel instant in the edit-test loop

### Claude's Discretion
- Exact test block syntax design (must be elegant, consistent with Sequins language feel)
- fundsp integration details and DSP interpreter architecture
- Exact tolerance values for different assertion types
- Test buffer sizes and duration

</decisions>

<specifics>
## Specific Ideas

- "Whatever is most elegant and inline with what we are building — code in pure excellence" — test syntax should not feel bolted on, it should feel native to Sequins
- Output formatting should bridge the gap between machine-parseable and human-glanceable — structured enough for Claude, pretty enough for Lex to glance at

</specifics>

<deferred>
## Deferred Ideas

None — discussion stayed within phase scope

</deferred>

---

*Phase: 03-signal-flow-graph-dsp-simulation*
*Context gathered: 2026-02-17*
