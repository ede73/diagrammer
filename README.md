# Diagrammer

> **One concise graph language. Every diagram you need — 100% pure Rust + WebAssembly.**
>
> **[Language Reference (Auto-Generated EBNF)](docs/LANGUAGE_REFERENCE.md)** · **[Visual Gallery (13 Live SVGs)](docs/GALLERY.md)** · **[Layout Engines](docs/LAYOUT_ENGINES.md)** · **[Declarative Layout Hints](docs/DECLARATIVE_LAYOUT_HINTS.md)** · **[CST Architecture](docs/CST_ARCHITECTURE.md)**

<p align="center">
  <img src="docs/images/generated/pie_budget.svg" alt="Multi-level Pie / Sunburst" width="260" />
  <img src="docs/images/generated/venn_4set.svg" alt="4-Set Venn Diagram" width="290" />
  <img src="docs/images/generated/chord_ecosystem.svg" alt="Grouped Circular Ecosystem" width="290" />
</p>

## Why Diagrammer Exists

I'm a visual learner and system architect who has always preferred crisp diagrams over walls of text — especially when documenting living systems.

Early on, great tools already existed ([mscgen](https://www.mcternan.me.uk/mscgen/), [PlantUML](https://plantuml.com/), [Graphviz](https://graphviz.org/), [blockdiag](http://blockdiag.com/en/index.html), [D3.js](https://d3js.org/)), so I wrote wiki modules to keep diagram code as text right alongside docs. That was super handy, yet every tool still shared the same trap: **no single diagram fits all**, every engine had its own awkward syntax, and once you wrote a graph for one tool, you couldn't reuse it in another.

When **Node.js & Jison** arrived, Diagrammer was born — a single, clean diagram language that could transpile to any engine across browser, server, and CLI. **Emscripten** and **D3.js** brought Graphviz and MSCGen directly into the browser with zero server required (keeping private architecture diagrams 100% local). Over time, maintaining a patchwork of external runtimes proved heavier than owning the stack — so Diagrammer evolved into a **100% pure-Rust + WebAssembly** core with its own verbatim Concrete Syntax Tree (CST), native zero-dependency layout & routing engines, declarative `theme {}` / `layout {}` / `data {}` blocks, and live in-browser visual editing.

## 10-Second Taste

```diagrammer
visualizer layered

gw[API Gateway] #2563eb > "HTTPS" (
    auth[Auth Service],
    cache[Redis] #38bdf8
)

Order "1" > "0..*" LineItem; contains
```

- **Concise**: chains, fan-outs (`a > (b, c)`), fan-ins (`(a, b) > c`), freeform `[Visual Nodes]`, multi-line `[...]` labels, and bare numeric weights (`a 10 > (b 60%, c)`).
- **Engine-Agnostic**: switch between **Layered DAG**, **State Machine**, **Sequence**, **Swimlane**, **Tree**, **Network Grid**, **Force**, **Pie / Donut / Multi-level Pie**, **Matrix / RACI / Heatmap**, **2/3/4-Set Venn**, **Chord / Circular Bundling**, **Sankey**, **Graphviz DOT**, **Mermaid**, and **PlantUML** without rewriting your graph.
- **Self-Extensible**: define runtime custom shapes (`define`), custom operators (`define operator`), themes (`theme {}` with `#RRGGBBAA` & `transparent`), spatial hints (`layout {}`), and declarative CSV / JSON / XML data projections (`data {}`).

See the full **[Language Reference](docs/LANGUAGE_REFERENCE.md)** and **[Visual Gallery](docs/GALLERY.md)**.

## Architecture & Project Layout

- `crates/diagrammer-core/` — 100% Rust core: Pest PEG grammar (`src/diagrammer.pest`), lossless verbatim CST (`src/cst.rs`), AST/desugarer (`src/builder.rs`), declarative CSV/JSON/XML data engine (`src/data.rs`), native SVG layout engines (`src/layout/`), transpilers (`src/generators/`), and native CLI binary.
- `build/wasm/` — WebAssembly package compiled from `diagrammer-core` for zero-server, privacy-first browser execution.
- `web/` — Zero-build ES module web frontend with Ace editor, interactive Visual Editor, drag-to-layout/reparenting, and local storage.
- `tests/test_inputs/` — 97+ runnable example & regression fixtures (auto-populated into the web UI dropdown).
- `docs/` — Auto-generated Language Reference (`make docs`), Visual Gallery (`GALLERY.template.md` → `GALLERY.md`), and architecture guides.
- `diagrammer` — Symlink to the compiled native Rust CLI binary (`target/release/diagrammer`).

## Quick Start

### 1. Build (Zero Node.js Required)
Requires Rust 1.70+ and `wasm-pack`:
```bash
make all
```

### 2. Launch the Interactive Web Editor
```bash
./diagrammer serve 8000
```
Open `http://localhost:8000/index.html` in your browser.

### 3. Command Line Usage
```bash
# Output native SVG directly from any visualizer
./diagrammer multipie tests/test_inputs/pie_budget.txt > budget.svg
./diagrammer venn tests/test_inputs/venn_4set.txt > venn.svg
./diagrammer dot tests/test_inputs/state.txt -o out.png
echo 'a > (b, c)' | ./diagrammer layered > out.svg
```

### 4. Tests & Auto-Generated Docs
```bash
# Core Rust unit, 97-fixture CST parity, generator parity, and native layout tests
cargo test --manifest-path crates/diagrammer-core/Cargo.toml

# Pure-Rust headless Chrome CDP E2E browser tests
make browsertests

# Regenerate LANGUAGE_REFERENCE.md (from diagrammer.pest) and GALLERY.md + SVGs
make docs
```

## Documentation

- **[`docs/LANGUAGE_REFERENCE.md`](docs/LANGUAGE_REFERENCE.md)** — Auto-generated ISO EBNF language reference (sourced directly from `diagrammer.pest`)
- **[`docs/GALLERY.md`](docs/GALLERY.md)** — Visual showcase of all diagram types with live-rendered SVGs and source code
- **[`docs/LAYOUT_ENGINES.md`](docs/LAYOUT_ENGINES.md)** — Native pure-Rust layout & routing engines overview
- **[`docs/DECLARATIVE_LAYOUT_HINTS.md`](docs/DECLARATIVE_LAYOUT_HINTS.md)** — Spatial ordering, alignment, and compass constraints
- **[`docs/CST_ARCHITECTURE.md`](docs/CST_ARCHITECTURE.md)** — Two-tier verbatim CST + desugared AST pipeline
- **[`AGENTS.md`](AGENTS.md)** — Build, run, and test quick reference for contributors and coding agents
