# Architecture Research: Sequins — AI-Native Audio Programming Language

**Domain:** Programming language compiler targeting audio plugins (VST3/CLAP via nih-plug)
**Researched:** 2026-02-17
**Confidence:** HIGH (compiler pipeline), HIGH (nih-plug target structure), MEDIUM (real-time type enforcement), MEDIUM (signal flow graph IR)

---

## Standard Architecture

### System Overview

```
┌─────────────────────────────────────────────────────────────────┐
│                    SEQUINS SOURCE (.sqns)                        │
├─────────────────────────────────────────────────────────────────┤
│                       COMPILER FRONT-END                         │
│  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌──────────────┐   │
│  │  Lexer   │→ │  Parser  │→ │   AST    │→ │ Type Checker │   │
│  │(tokens)  │  │(grammar) │  │(tree)    │  │ + RT Safety  │   │
│  └──────────┘  └──────────┘  └──────────┘  └──────┬───────┘   │
│                                                     │           │
│                                Diagnostics ─────────┘           │
├─────────────────────────────────────────────────────────────────┤
│                    COMPILER MIDDLE-END (IR)                      │
│  ┌────────────────────────────────────────────────────────┐    │
│  │  Signal Flow Graph (SFG) — Typed, Schedulable IR        │    │
│  │  Nodes: osc → filter → effect → output                  │    │
│  │  Topological sort determines evaluation order           │    │
│  └────────────────────────────────────────────────────────┘    │
├─────────────────────────────────────────────────────────────────┤
│                    COMPILER BACK-END                             │
│  ┌────────────────┐  ┌──────────────────┐                      │
│  │  Rust Codegen  │  │  DSP Sim Mode    │                      │
│  │  (nih-plug out)│  │  (no-plugin test) │                      │
│  └───────┬────────┘  └──────────────────┘                      │
│          │                                                       │
│  ┌───────▼────────┐                                             │
│  │  Emitted .rs   │  → cargo → VST3 bundle                     │
│  └────────────────┘                                             │
└─────────────────────────────────────────────────────────────────┘
```

### Component Responsibilities

| Component | Responsibility | Communicates With |
|-----------|----------------|-------------------|
| Lexer | Source text → token stream. Tracks spans for diagnostics. | Parser (produces `Token` stream) |
| Parser | Token stream → Concrete Syntax Tree → AST. Error recovery. | AST (produces), Diagnostics |
| AST | Typed syntax tree. Nodes carry source spans. | Type Checker (consumes), Codegen (consumes) |
| Type Checker | Resolves types, enforces RT-safety constraints, validates signal connections | AST (reads), SFG (produces), Diagnostics |
| Signal Flow Graph (SFG) | Language-level IR: nodes are DSP units, edges are signal paths, cycles disallowed (except explicit delay nodes) | Codegen (consumes) |
| Rust Codegen | SFG → nih-plug Rust source code. One plugin struct per Sequins file. | SFG (reads), Rust output |
| DSP Sim Mode | SFG → standalone test harness (no plugin host required). Processes WAV/buffers. | SFG (reads), test output |
| Diagnostics | Collects errors/warnings across all phases. Renders Elm-quality messages with spans. | All phases write; CLI reads at end |

---

## Recommended Project Structure

```
sequins/                         # workspace root
├── Cargo.toml                   # workspace members
├── crates/
│   ├── sequins-lexer/           # Lexer only — pure function: str → Vec<Token>
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── token.rs         # Token enum + Span
│   │   │   └── lexer.rs
│   │   └── tests/               # TDD: every token kind, edge cases
│   │
│   ├── sequins-parser/          # Parser — tokens → AST
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── ast.rs           # AST node definitions (derive Debug, Clone)
│   │   │   ├── parser.rs        # Recursive descent, Pratt for expressions
│   │   │   └── error.rs         # ParseError with Span
│   │   └── tests/
│   │
│   ├── sequins-types/           # Type system + RT-safety checker
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── types.rs         # Type enum: Sample, Control, Audio, Midi...
│   │   │   ├── checker.rs       # Walk AST, resolve types, enforce RT rules
│   │   │   ├── rt_rules.rs      # RT-forbidden operation registry
│   │   │   └── scope.rs         # Symbol table / environment
│   │   └── tests/
│   │
│   ├── sequins-ir/              # Signal Flow Graph (middle IR)
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── graph.rs         # SFG: NodeId, Edge, Graph (petgraph-backed)
│   │   │   ├── node.rs          # Node kinds: Oscillator, Filter, Param, Output...
│   │   │   ├── lower.rs         # AST → SFG lowering
│   │   │   └── schedule.rs      # Topological sort → evaluation order
│   │   └── tests/
│   │
│   ├── sequins-codegen/         # Back-end: SFG → Rust source
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── nihplug.rs       # Emit nih-plug Plugin impl
│   │   │   ├── params.rs        # Emit Params struct from Sequins param declarations
│   │   │   ├── process.rs       # Emit process() body from SFG schedule
│   │   │   └── template.rs      # Static boilerplate (Cargo.toml, exports)
│   │   └── tests/
│   │
│   ├── sequins-sim/             # DSP simulation (no plugin host)
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── interpreter.rs   # Walk SFG, compute samples with real f32 math
│   │   │   └── runner.rs        # Feed WAV/test buffers, capture output
│   │   └── tests/
│   │
│   ├── sequins-diagnostics/     # Error collection + rendering
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── diagnostic.rs    # Diagnostic { severity, span, message, hints }
│   │   │   ├── renderer.rs      # codespan-reporting integration
│   │   │   └── source.rs        # SourceMap: file ID → source text
│   │   └── tests/
│   │
│   └── sequins-cli/             # Binary: entry point
│       ├── src/
│       │   ├── main.rs
│       │   ├── compile.rs       # Orchestrates full pipeline
│       │   └── watch.rs         # File-watch mode for AI feedback loops
│       └── tests/
│
└── examples/
    ├── basic_gain.sqns
    └── oscillator_filter.sqns
```

### Structure Rationale

- **One crate per compiler phase:** Each phase is independently testable. The lexer crate has no parser dependency. The parser crate has no codegen dependency. This is how rustc itself is structured and is the right pattern for TDD at every layer.
- **sequins-ir/ as the pivot:** Everything before it is language-facing; everything after it is target-facing. Adding a CLAP or AU target later means a new codegen crate, not touching the front-end.
- **sequins-sim/ separate from sequins-codegen/:** Simulation walks the SFG directly with real arithmetic. Codegen emits Rust text. They both read SFG but serve different consumers (tests vs. plugin hosts).
- **sequins-diagnostics/ as a shared dep:** Every phase writes to a shared `DiagnosticBag`. Nothing throws early — the pipeline collects all errors and reports them together.

---

## Architectural Patterns

### Pattern 1: Multi-Phase Pipeline with Shared Diagnostics

**What:** Each phase transforms one representation into the next and writes errors to a shared `DiagnosticBag`. Phases do not panic or hard-abort on first error.

**When to use:** Always. This is what makes Elm/Rust-quality error messages possible — you can report multiple errors in a single pass.

**Trade-offs:** Slightly more complex state passing; pays off immediately with usability.

**Example:**
```rust
// sequins-diagnostics/src/lib.rs
pub struct DiagnosticBag {
    diagnostics: Vec<Diagnostic>,
}

impl DiagnosticBag {
    pub fn error(&mut self, span: Span, msg: impl Into<String>) { ... }
    pub fn warning(&mut self, span: Span, msg: impl Into<String>) { ... }
    pub fn has_errors(&self) -> bool { ... }
    pub fn render(&self, source_map: &SourceMap) -> String { ... }
}

// Each phase takes &mut DiagnosticBag, returns Option<Output>:
fn type_check(ast: &Ast, diag: &mut DiagnosticBag) -> Option<TypedAst> { ... }
```

### Pattern 2: Pratt Parser for Operator Expressions

**What:** Recursive descent for statements and declarations; Pratt (top-down operator precedence) for expressions.

**When to use:** The Sequins DSL has infix operators for signal routing (`osc -> filter -> out`). Pratt handles operator precedence cleanly and is easy to extend.

**Trade-offs:** Pratt is slightly less obvious than a grammar table, but eliminates left-recursion problems in recursive descent.

**Example:**
```rust
// parser.rs — expression parsing
fn parse_expr(&mut self, min_bp: u8) -> AstNode {
    let mut lhs = self.parse_primary();
    loop {
        let op = self.peek_op();
        let (l_bp, r_bp) = infix_binding_power(op);
        if l_bp < min_bp { break; }
        self.advance();
        let rhs = self.parse_expr(r_bp);
        lhs = AstNode::BinOp { op, lhs: Box::new(lhs), rhs: Box::new(rhs) };
    }
    lhs
}
```

### Pattern 3: Signal Flow Graph as Typed IR (not raw AST)

**What:** After type checking, lower the AST into a Signal Flow Graph (SFG) — a directed acyclic graph where nodes are DSP units (oscillators, filters, params) and edges are typed signal paths. Topological sort produces the evaluation order for codegen.

**When to use:** Always — for an audio language this is the core IR. Faust, SignalFlow, and SOUL all use this model.

**Trade-offs:** More work upfront than emitting code directly from AST, but required for: detecting signal routing errors, optimizing the schedule, and enabling the sim interpreter to walk the same structure as the codegen.

**Key principle:** The SFG must be schedulable at compile time (Synchronous Dataflow model). Cycles are only allowed at explicit `delay()` nodes which introduce a one-sample latency. This enables static scheduling — no runtime dispatch overhead in the generated audio callback.

```rust
// sequins-ir/src/graph.rs
pub struct SfgNode {
    pub kind: NodeKind,
    pub inputs: Vec<Signal>,   // typed: Sample, Audio, Control
    pub outputs: Vec<Signal>,
    pub span: Span,            // for error traceability
}

pub enum NodeKind {
    Oscillator { waveform: Waveform },
    Filter { topology: FilterTopology },
    Param { name: String, default: f32, range: (f32, f32) },
    Output,
    RustEscape { code: String },  // raw Rust block
    Delay { samples: usize },     // allowed cycle point
}
```

### Pattern 4: Rust Codegen via String Template (not `quote!`)

**What:** The Sequins codegen emits Rust source as formatted strings, not via proc-macro `quote!`. The output is then compiled by cargo as a normal Rust file.

**When to use:** Always, for a DSL-to-language transpiler. `quote!` is for proc macros running inside the Rust compiler — not for external code generators.

**Trade-offs:** String generation is less type-safe than `quote!` but simpler, debuggable (you can inspect emitted files), and avoids proc_macro API complexities. The emitted Rust files are the debug artifact.

**Key implementation point:** Emit nicely formatted Rust. The user (and AI) will read these files. `rustfmt` the output automatically.

```rust
// sequins-codegen/src/nihplug.rs
pub fn emit_plugin(graph: &Sfg, metadata: &PluginMeta) -> String {
    let params_struct = emit_params_struct(graph);
    let process_body = emit_process_body(graph);
    formatdoc! {"
        use nih_plug::prelude::*;
        use std::sync::Arc;

        pub struct {name} {{
            params: Arc<{name}Params>,
        }}

        {params_struct}

        impl Plugin for {name} {{
            const NAME: &'static str = \"{name}\";
            const VENDOR: &'static str = \"{vendor}\";
            // ... constants from metadata

            fn process(
                &mut self,
                buffer: &mut Buffer<'_>,
                _aux: &mut AuxiliaryBuffers<'_>,
                _context: &mut impl ProcessContext<Self>,
            ) -> ProcessStatus {{
                {process_body}
                ProcessStatus::Normal
            }}
        }}

        nih_export_vst3!({name});
    ",
        name = metadata.name,
        vendor = metadata.vendor,
        params_struct = params_struct,
        process_body = process_body,
    }
}
```

### Pattern 5: Real-Time Safety Enforcement via Type Checker (not Runtime)

**What:** The type checker (sequins-types) maintains a registry of RT-forbidden operations. When the type checker encounters a call or construct in the signal processing path, it looks it up against the RT rules table.

**When to use:** Always in the type checking phase. Do NOT attempt to enforce this at the Rust level through marker traits on generated code — that creates complexity in codegen. Enforce it where the Sequins programmer works: in the Sequins type checker.

**What the RT-safety rules reject:**
- Dynamic memory allocation (calling standard allocator)
- Mutex/lock acquisition
- File I/O
- Network calls
- Unbounded loops without known iteration count
- Blocking system calls

**What the Rust escape hatch allows:** Arbitrary Rust — RT-safety is NOT enforced inside `rust { }` blocks. This is an explicit opt-out. Document it clearly.

**Implementation:**
```rust
// sequins-types/src/rt_rules.rs
pub struct RtRuleSet {
    // Operations forbidden in the audio-thread path
    forbidden: HashSet<BuiltinOp>,
}

impl RtRuleSet {
    pub fn default_audio_thread() -> Self {
        let mut forbidden = HashSet::new();
        forbidden.insert(BuiltinOp::Allocate);
        forbidden.insert(BuiltinOp::Lock);
        forbidden.insert(BuiltinOp::FileRead);
        forbidden.insert(BuiltinOp::FileWrite);
        // ...
        Self { forbidden }
    }

    pub fn check(&self, op: &BuiltinOp, span: Span, diag: &mut DiagnosticBag) {
        if self.forbidden.contains(op) {
            diag.error(span, format!(
                "`{}` is not real-time safe and cannot be used in the audio path. \
                 Move this into an `init()` block or use message-passing.",
                op.display_name()
            ));
        }
    }
}
```

---

## Data Flow

### Compilation Flow

```
Source text (.sqns)
    │
    ▼ Lexer
Vec<Token> (with Spans)
    │
    ▼ Parser
Ast (untyped, source-mapped)
    │
    ▼ Type Checker  ←──── DiagnosticBag (errors accumulate)
TypedAst + symbol table
    │
    ▼ SFG Lowering
SignalFlowGraph (typed nodes + edges)
    │
    ├──── ▼ Rust Codegen → generated/*.rs → cargo build → plugin.vst3
    │
    └──── ▼ DSP Sim Mode → process(test_buffer) → output samples
```

### Key Data Flows

1. **Span propagation:** Every AST node carries a `Span` (byte range into source). Lowering to SFG preserves spans on SFG nodes. Codegen annotations in emitted Rust carry `// span:N-M` comments for traceability.

2. **Parameter flow:** Sequins `param` declarations → SFG `Param` nodes → codegen emits `FloatParam` / `IntParam` fields in the `#[derive(Params)]` struct → nih-plug wires automation automatically.

3. **Signal routing:** `osc -> filter -> output` parses as `BinOp(Arrow, BinOp(Arrow, osc, filter), output)` → SFG edges: `osc.output → filter.input`, `filter.output → Output.input` → codegen emits sequential calls in the evaluation order from topological sort.

4. **Rust escape hatch:** `rust { ... }` blocks are parsed as opaque string nodes in the AST → pass through type checker (RT-safety not enforced) → appear as `RustEscape` nodes in SFG → emitted verbatim into the generated process body at the scheduled position.

---

## Component Boundaries

| Boundary | Communication | Notes |
|----------|---------------|-------|
| Lexer → Parser | `Vec<Token>` where `Token` has `kind: TokenKind` and `span: Span` | Pure data, no callbacks |
| Parser → Type Checker | `Ast` (tree of `AstNode`, all source-mapped) | Immutable borrow; type checker does not mutate AST |
| Type Checker → SFG Lowering | `TypedAst` (AST nodes annotated with resolved types) | Lowering may fail if graph has cycles without delay nodes |
| SFG → Codegen | `&SignalFlowGraph` + `PluginMetadata` | Codegen is read-only access to graph |
| SFG → Sim | `&SignalFlowGraph` + `f32` sample buffer | Sim walks graph in topological order, fills output buffer |
| All phases → Diagnostics | `&mut DiagnosticBag` | Write-only from phases, rendered only by CLI |

---

## Suggested Build Order (Phase Dependencies)

```
Phase 1: sequins-diagnostics + sequins-lexer
    ↓  (lexer tests prove tokenization before parser exists)
Phase 2: sequins-parser + sequins-ir (graph + node types, no lowering yet)
    ↓  (parser tests prove grammar; IR types are defined)
Phase 3: sequins-types (type checker walks AST, RT rules)
    ↓  (type checker tests prove type correctness)
Phase 4: sequins-ir lowering (AST → SFG, topological sort)
    ↓  (lowering tests prove graph construction)
Phase 5: sequins-sim (walk SFG with real math, no Rust generation)
    ↓  (sim validates algorithms without cargo round-trip)
Phase 6: sequins-codegen (emit nih-plug Rust, cargo integration)
    ↓  (integration test: .sqns → compile → load in host)
Phase 7: sequins-cli (watch mode, AI feedback loop, error rendering)
```

**Rationale for this order:**
- Phases 1-4 are the compiler "spine" — nothing in Phase 5 or 6 works without them
- Phase 5 (sim) comes before Phase 6 (codegen) because it validates the SFG semantics with real DSP math in milliseconds, without the 5-30 second cargo compile round-trip. This is essential for AI feedback loops.
- Phase 7 (CLI) is last because all its dependencies must exist to be useful

---

## Anti-Patterns

### Anti-Pattern 1: Emitting Code Directly from AST

**What people do:** Skip the IR (SFG) and emit Rust code directly from the parsed AST.

**Why it's wrong:** You lose the ability to detect signal routing errors (e.g., cycles without delays, incompatible signal types on connected nodes), optimize evaluation order, and reuse the same structure for simulation. Every language that does this eventually adds an IR and regrets not doing it first.

**Do this instead:** Always lower to the SFG IR. The SFG is the semantic heart of an audio language.

### Anti-Pattern 2: Monolithic Compiler Crate

**What people do:** Put lexer, parser, type checker, and codegen all in one crate.

**Why it's wrong:** Kills the ability to unit-test each phase independently. You cannot test the type checker without parsing, and you cannot test parsing without the type checker. This violates TDD at every layer.

**Do this instead:** One crate per phase. Each phase is independently testable with `cargo test -p sequins-lexer`.

### Anti-Pattern 3: RT-Safety via Rust Type System in Generated Code

**What people do:** Try to use Rust marker traits or `no_std` constraints on the generated code to enforce real-time safety.

**Why it's wrong:** nih-plug plugins require `std` (it uses `Arc`, threads, etc.). Trying to restrict the generated code to `no_alloc` or `no_std` breaks compatibility with the plugin framework. The nih-plug `process()` callback itself uses `std` internally.

**Do this instead:** Enforce RT-safety in the Sequins type checker, not in the generated Rust. The Sequins compiler is the safety boundary. Explicitly document that `rust { }` escape blocks opt out of this guarantee.

### Anti-Pattern 4: String-Matching for Error Spans

**What people do:** Compute span information after the fact by searching for strings in source.

**Why it's wrong:** Fragile, breaks with whitespace differences, slow, impossible to make accurate.

**Do this instead:** The lexer must track spans from the beginning. Every `Token` carries `start: usize, end: usize` byte offsets. These offsets flow through every phase. This is non-negotiable for Elm-quality error messages.

### Anti-Pattern 5: Blocking on Cargo for Every Compilation Check

**What people do:** Run the full `cargo build` pipeline to validate Sequins source code.

**Why it's wrong:** Cargo compile is 5-30 seconds. AI feedback loops require sub-second validation. Most errors are catchable in the Sequins front-end (lexer → type checker) without cargo.

**Do this instead:** The Sequins compiler (Phases 1-4) should run in <100ms on typical files. Cargo is only invoked for the final plugin bundle. The DSP sim (Phase 5) validates DSP logic without cargo. Only trigger `cargo xtask bundle` when the user explicitly requests a plugin build.

---

## Integration Points

### External Services

| Service | Integration Pattern | Notes |
|---------|---------------------|-------|
| nih-plug | Emitted Rust source code + `Cargo.toml` dep | Codegen must track nih-plug API version; generated code must compile against it |
| cargo / nih-plug xtask | `std::process::Command` from CLI | Bundle command: `cargo xtask bundle <name> --release` |
| rustfmt | Post-process emitted Rust via `rustfmt` before writing | Ensures readable output for debugging |

### Internal Boundaries

| Boundary | Communication | Notes |
|----------|---------------|-------|
| sequins-ir ↔ sequins-codegen | `&SignalFlowGraph` (read-only reference) | Codegen never mutates graph |
| sequins-ir ↔ sequins-sim | `&SignalFlowGraph` + `&mut [f32]` buffer | Sim writes output samples in-place |
| sequins-types ↔ sequins-ir | `TypedAst` → SFG lowering | Types must be fully resolved before lowering; no lazy resolution |
| sequins-diagnostics ↔ all phases | `&mut DiagnosticBag` | Each phase appends diagnostics; the bag is rendered once at the end |

---

## Scalability Considerations

This is a developer tool, not a web service. "Scale" here means: handles large Sequins files and AI generation of many files in sequence.

| Concern | Reality | Approach |
|---------|---------|----------|
| Compilation speed | AI loops need <100ms per check | Keep front-end phases free of heap allocation where possible; profile early |
| Parallel compilation | Not needed for MVP | Single-threaded pipeline is correct; parallelize later if needed |
| Large SFG graphs | AI may generate 50+ node graphs | petgraph handles this trivially; topological sort is O(V+E) |
| Watch mode | Recompile on file change for AI | Incremental: only re-run phases whose inputs changed |

---

## Sources

- nih-plug Plugin trait docs: https://nih-plug.robbertvanderhelm.nl/nih_plug/plugin/trait.Plugin.html (HIGH confidence — official docs)
- nih-plug README/architecture: https://github.com/robbert-vdh/nih-plug (HIGH confidence — official repo)
- Faust compiler (reference for SFG-based audio DSL compiler): https://faustdoc.grame.fr/manual/compiler/ (HIGH confidence — official docs)
- Faust GitHub (reference implementation): https://github.com/grame-cncm/faust (HIGH confidence — official repo)
- rustc-dev-guide (compiler pipeline reference): https://rustc-dev-guide.rust-lang.org/the-parser.html (HIGH confidence — official docs)
- Pratt parsing: https://matklad.github.io/2020/04/13/simple-but-powerful-pratt-parsing.html (MEDIUM confidence — widely cited, author is core rustc dev)
- SDF static scheduling theory: https://ptolemy.berkeley.edu/publications/papers/87/staticscheduling/ (HIGH confidence — foundational published paper)
- codespan-reporting (diagnostics library): https://github.com/brendanzab/codespan (MEDIUM confidence — widely used, multiple sources confirm)
- Rust audio ecosystem 2025: https://andrewodendaal.com/rust-audio-programming-ecosystem/ (MEDIUM confidence — comprehensive but single source)
- assert_no_alloc: https://docs.rs/assert_no_alloc (MEDIUM confidence — useful for testing RT safety in sim mode)

---

*Architecture research for: Sequins — AI-native audio programming language compiler*
*Researched: 2026-02-17*
