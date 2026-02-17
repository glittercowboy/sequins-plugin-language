# Phase 1: Compiler Frontend - Context

**Gathered:** 2026-02-17
**Status:** Ready for planning

<domain>
## Phase Boundary

Workspace setup, lexer, parser, AST, type checker, and rich error infrastructure for the Sequins language. A valid `.sqns` file with a plugin block, stereo I/O, and sample rate access parses into a typed AST. Invalid files produce AI-actionable errors with line numbers, descriptions, and correction hints. No code generation — that's Phase 2.

</domain>

<decisions>
## Implementation Decisions

### Error message voice
- Primary audience is Claude (AI) — errors optimized for machine consumption with structured output
- Every error includes a concrete suggested fix ("did you mean X?") — Claude can apply fixes without reasoning about valid alternatives
- All errors reported in a single pass (error recovery in parser) — no fix-compile-fix cycles
- Each error has a unique error code (e.g., E0012) and supports `--format=json` structured output for tooling
- Human-readable text is still present but secondary to structured metadata

### Syntax feel
- Engineering excellence is the priority — code should impress any engineer who reads it, elegant and precise
- Curly braces for block delimiters: `plugin MyGain { ... }`
- No semicolons — newlines terminate statements (declarative DSL, one declaration per line)
- Units are type annotations in the type system: `param freq: Hz = 440` — enables type checker to catch unit mismatches
- The language should read as beautifully engineered, not dumbed-down

### File conventions
- `.sqns` file extension confirmed
- Minimal valid file: a named plugin block with I/O declarations only (`plugin Gain { input stereo\n output stereo }`)
- One plugin per file — file name matches plugin name, unambiguous for build system
- Reserve keywords now for all known future features (import, route, test, param, filter, delay, osc, env, etc.) — prevents naming collisions across phases
- `//` line comments supported (no block comments)

### Strictness level
- No warnings tier — everything is either a hard error or silently accepted. No ambiguity for AI.
- Accept minimal valid files — a plugin with just I/O and no processing logic is valid (codegen can generate passthrough)
- Reserved-but-unimplemented keywords produce specific "not yet" errors: `'param' is recognized Sequins syntax but not supported until Phase 4` — tells Claude exactly when the feature lands
- Naming conventions enforced: PascalCase for plugin names, snake_case for future params — error with suggestion if wrong. One canonical form.

### Claude's Discretion
- Exact error code numbering scheme
- Parser error recovery strategy (which tokens to synchronize on)
- AST node structure and internal representations
- Span propagation implementation details
- Exact set of reserved keywords beyond the obvious ones

</decisions>

<specifics>
## Specific Ideas

- "If you CAN read code and you look at it you should go 'wow — this is excellent'" — the language design should reflect engineering craft, not simplification
- Error messages are a first-class product surface — they're what Claude interacts with most during development
- The compiler's strictness philosophy: binary valid/invalid, no gray zone. This makes AI interaction deterministic.

</specifics>

<deferred>
## Deferred Ideas

None — discussion stayed within phase scope

</deferred>

---

*Phase: 01-compiler-frontend*
*Context gathered: 2026-02-17*
