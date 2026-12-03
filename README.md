# Diagrammer

> **One concise graph language. Every diagram you need — 100% pure Rust + WebAssembly, pure standalone SVG output.**
>
> **[Try Live in Browser (Zero Install)](https://ede73.github.io/diagrammer/)** · **[Language Reference (Auto-Generated EBNF)](docs/LANGUAGE_REFERENCE.md)** · **[Visualizer Handbook](docs/VISUALIZERS.md)** · **[Visual Gallery (27 Live SVGs)](docs/GALLERY.md)** · **[Declarative Layout Hints](docs/DECLARATIVE_LAYOUT_HINTS.md)** · **[CST Architecture](docs/CST_ARCHITECTURE.md)**

<p align="center">
  <a href="docs/GALLERY.md#1-iso-5807-flowchart-if--else-while-do--until"><img src="docs/images/generated/flowchart_deploy.svg" alt="ISO 5807 Flowchart" height="230" /></a>
  <a href="docs/GALLERY.md#2-native-sequence-diagram-full-feature-showcase"><img src="docs/images/generated/sequence_showcase.svg" alt="Native Sequence Diagram" height="230" /></a>
  <a href="docs/GALLERY.md#4-uml-class-diagrams--scoped-namespaces-class--classmember"><img src="docs/images/generated/umlclass_scoped.svg" alt="UML Class with Scoped Namespaces" height="220" /></a>
</p>
<p align="center">
  <a href="docs/GALLERY.md#14-4-set--area-proportional-2-set-venn-diagrams-zero-new-syntax"><img src="docs/images/generated/venn_4set.svg" alt="4-Set Venn Diagram" height="210" /></a>
  <a href="docs/GALLERY.md#15-weighted-chord--grouped-circular-ecosystem-hierarchical-edge-bundling"><img src="docs/images/generated/chord_ecosystem.svg" alt="Grouped Circular Ecosystem" height="210" /></a>
  <a href="docs/GALLERY.md#16-polymorphic-multi-engine-composition-multiple-visualizers-in-one-render"><img src="docs/images/generated/poly_diagram.svg" alt="Polymorphic Multi-Engine Composition" height="230" /></a>
</p>

## Why Diagrammer Exists

Every diagram describes relations between vertices and edges — yet most diagramming tools lock you into one rigid syntax per chart type, force manual exports that go stale in docs, or send private architecture to third-party cloud servers.

Diagrammer solves all three in **100% pure Rust + WebAssembly**:

- **Polymorphic Multi-Engine Composition in One Render**: Run **multiple interconnected visualizers inside a single diagram** — e.g., a Layered DAG embedding a live Sequence diagram and a Tree/Dendrogram — and draw edges directly between them.
- **100% Pure Standalone SVG & Extreme Portability**: Every native layout engine emits clean, resolution-independent vector SVG with **zero runtime JavaScript**. Drop it straight into GitHub Markdown, wikis, slides, docs, PDFs, or print.
- **100% Local & Privacy-First**: Runs identically as a native CLI binary or in-browser WebAssembly — your architecture never leaves your machine, and your diagrams regenerate automatically alongside your docs.

## 10-Second Taste

<table>
<tr>
<td width="48%">

```diagrammer
visualizer layered

gw[API Gateway] #2563eb > "HTTPS" (
    auth[Auth Service],
    cache[Redis] #38bdf8
)

Order "1" > "0..*" LineItem; contains
```

</td>
<td width="52%" align="center">
  <img src="docs/images/generated/readme_taste.svg" alt="10-Second Taste Live Render" width="420" />
</td>
</tr>
</table>

- **Concise**: chains, fan-outs (`a > (b, c)`), fan-ins (`(a, b) > c`), freeform `[Visual Nodes]`, multi-line `[...]` labels, scoped namespaces (`{!Class}` & `Class!member`), and bare numeric weights (`a 10 > (b 60%, c)`).
- **16+ Pure-Rust Native Visualizers (Zero External Runtimes)**: **Layered DAG**, **ISO 5807 Flowchart**, **Native Sequence**, **State Machine**, **Swimlane**, **Tree & Radial Dendrogram**, **Network Bus Grid**, **Force Physics**, **Pie / Donut / Multi-level Sunburst**, **Matrix / RACI / Heatmap**, **2/3/4-Set Venn**, **Chord / Circular Bundling**, and **Native Sankey** — plus optional CLI text transpilation to DOT, Mermaid, and PlantUML.
- **Self-Extensible**: define runtime custom inline SVG shapes (`define`), custom operators (`define operator`), themes (`theme {}` with `#RRGGBBAA` & `transparent`), spatial hints (`layout {}`), and declarative CSV / JSON / XML data projections (`data {}`).

See the full **[Language Reference](docs/LANGUAGE_REFERENCE.md)**, **[Visualizer Handbook](docs/VISUALIZERS.md)**, and **[Visual Gallery](docs/GALLERY.md)**.

## Interactive Web UI — Zero Server Required (`file://`)

**No backend server is needed.** Run `make standalone` to bundle the entire Rust WebAssembly engine, Ace editor, Visual Editor, toolbar icons, and all 100+ examples into a **single self-contained `dist/diagrammer.html`** file — open it directly via `file://` in any browser, even completely offline:

- **100% Serverless & Zero CDNs**: embeds the compiled Rust WASM core synchronously with zero external scripts, zero network requests, and offline JSON file Export/Import (`localStorage` + browser download/upload).
- **Live Code Editing**: Ace editor with custom Diagrammer syntax highlighting, instant in-browser WASM rendering, snippet & shape palettes, light/dark theme toggle, contextual Help links, and 100+ built-in examples.
- **Two-Way Visual Editing (Verbatim CST)**: edit node/edge labels, shapes, and colors directly on the rendered SVG; add nodes, edges, and groups; drag to reorder or reparent — every visual edit surgically rewrites the source code while preserving your comments, indentation, and layout structure ([CST Architecture](docs/CST_ARCHITECTURE.md)).
- *(An optional local dev/test server is still available via `./diagrammer serve 8000` for live development and browser regression tests.)*

## Architecture & Project Layout

- `crates/diagrammer-core/` — Pure Rust library: Pest PEG grammar (`src/diagrammer.pest`), lossless verbatim CST (`src/cst.rs`), AST/desugarer (`src/builder.rs`), declarative CSV/JSON/XML data engine (`src/data.rs`), all 16+ native SVG layout engines (`src/layout/`), and transpilers (`src/generators/`) — zero CLI, WASM, or Chrome dependencies.
- `crates/diagrammer-wasm/` — Thin `cdylib` crate (`wasm-bindgen` bindings only) compiling `diagrammer-core` to WebAssembly (`build/wasm/`).
- `crates/diagrammer-cli/` — Native Rust CLI binary (`./diagrammer`: stdin/file parse, SVG/PNG export, and optional `serve` dev server).
- `crates/diagrammer-browser-tests/` — Isolated pure-Rust headless Chrome CDP E2E test suite (`make browsertests`).
- `web/` — Zero-build ES module web frontend with Ace editor, interactive CST Visual Editor, and local storage (`make standalone` bundles everything into `dist/diagrammer.html`).
- `tests/test_inputs/` — 100+ runnable example & regression fixtures (auto-populated into the web UI dropdown).
- `docs/` — Auto-generated Language Reference (`make docs`), Visual Gallery (`GALLERY.template.md` → `GALLERY.md`), and architecture guides.
- `diagrammer` — Symlink to the compiled native Rust CLI binary (`target/release/diagrammer`).

## Try It Now / Install

### 1. Instant Browser App (Zero Install)
Open **[https://ede73.github.io/diagrammer/](https://ede73.github.io/diagrammer/)** — runs 100% client-side in WebAssembly with all 16+ layout engines and 100+ built-in examples. Nothing leaves your browser.

### 2. Homebrew (`ede73/homebrew-tap`)
```bash
# CLI only (pure native Rust binary)
brew install ede73/tap/diagrammer-cli

# Standalone offline WASM web app (opens directly in your browser — no server)
brew install ede73/tap/diagrammer-web
diagrammer-web

# Both CLI + Web
brew install ede73/tap/diagrammer

# Native macOS Desktop IDE (.app)
brew install --cask ede73/tap/diagrammer-desktop
```

### 3. Debian / Ubuntu / Raspberry Pi (`ede73/apt-repo`, `arm64` & `amd64`)
```bash
# Add GPG-signed repository (static musl binaries — works on Debian Bookworm / Raspberry Pi OS)
sudo curl -fsSL https://ede73.github.io/apt-repo/ede73-archive-keyring.gpg \
  -o /usr/share/keyrings/ede73-archive-keyring.gpg

echo 'deb [signed-by=/usr/share/keyrings/ede73-archive-keyring.gpg] https://ede73.github.io/apt-repo stable main' \
  | sudo tee /etc/apt/sources.list.d/ede73.list

sudo apt update
sudo apt install diagrammer       # CLI + offline WASM web app (or diagrammer-cli / diagrammer-web)
```

### 4. Cargo (Rust)
```bash
cargo install --git https://github.com/ede73/diagrammer diagrammer-cli
```

*(Direct downloads for macOS `.dmg`, Android `.apk`, offline `diagrammer.html`, and CLI tarballs are also on [GitHub Releases](https://github.com/ede73/diagrammer/releases/latest).)*

## Quick Start (Build from Source)

### 1. Build (Zero Node.js Required)
Requires Rust 1.70+ and `wasm-pack`:
```bash
make all
```

### 2. Launch the Interactive Web Editor (Zero Server Required!)
```bash
# Primary: 100% Serverless Single-File HTML (embeds Rust WASM + Ace + all 100 examples)
make standalone
# Open dist/diagrammer.html directly via file:// in any browser — zero server, zero internet!

# Optional: Local dev/test server (for live editing web/ files & running browser tests)
./diagrammer serve 8000
# Open http://localhost:8000/index.html
```

### 3. Command Line Usage
```bash
# Output pure standalone SVG directly from any native visualizer
./diagrammer flowchart tests/test_inputs/flowchart_deploy.txt > deploy.svg
./diagrammer multipie tests/test_inputs/pie_budget.txt > budget.svg
./diagrammer venn tests/test_inputs/venn_4set.txt > venn.svg
echo 'a > (b, c)' | ./diagrammer layered > out.svg
```

### 4. Tests & Auto-Generated Docs
```bash
# Core Rust unit, 100-fixture CST parity, generator parity, and native layout tests
cargo test --manifest-path crates/diagrammer-core/Cargo.toml

# Pure-Rust headless Chrome CDP E2E browser tests
make browsertests

# Regenerate LANGUAGE_REFERENCE.md (from diagrammer.pest) and GALLERY.md + SVGs
make docs
```

## Documentation

- **[`docs/LANGUAGE_REFERENCE.md`](docs/LANGUAGE_REFERENCE.md)** — Auto-generated ISO EBNF language reference (sourced directly from `diagrammer.pest`)
- **[`docs/VISUALIZERS.md`](docs/VISUALIZERS.md)** — Copy-paste-ready Visualizer Handbook (side-by-side examples, syntax cheat-sheets, and quirks for every native visualizer)
- **[`docs/GALLERY.md`](docs/GALLERY.md)** — Visual showcase of all diagram types with live-rendered standalone SVGs and source code
- **[`docs/LAYOUT_ENGINES.md`](docs/LAYOUT_ENGINES.md)** — Native pure-Rust layout & routing engines overview
- **[`docs/DECLARATIVE_LAYOUT_HINTS.md`](docs/DECLARATIVE_LAYOUT_HINTS.md)** — Spatial ordering, alignment, and compass constraints
- **[`docs/CST_ARCHITECTURE.md`](docs/CST_ARCHITECTURE.md)** — Two-tier verbatim CST + desugared AST pipeline
- **[`AGENTS.md`](AGENTS.md)** — Build, run, and test quick reference for contributors and coding agents
