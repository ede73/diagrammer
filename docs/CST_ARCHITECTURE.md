# Two-Tier CST Architecture (`CstDocument` -> Desugared CST `GraphCanvas`)

Diagrammer separates **lossless source representation** from **desugared flat graph topology** through a two-tier pipeline:

```text
Diagrammer source
     │
     ▼  CstDocument::parse()
┌────────────────────────────────────────────────────────┐
│ Tier 1: Concrete Syntax Tree (`cst::CstDocument`)      │
│ • Preserves `a > (b, c, d)`, `a, b > c, d > e`,        │
│   `b > (c > d, e > f) > z` as structured chains        │
│ • Preserves comments (`// ...`) and exact verbatim     │
│   whitespace (spaces, tabs, `\r\n`/`\n`, blank lines)  │
│ • Byte-for-byte lossless emission (`to_diagrammer()`)  │
│ • Preserves groups, `layout { ... }`, `theme { ... }`, │
│   `define`, `include`, `if`/`while`, and variables     │
│ • Direct lossless emission via `to_diagrammer()`       │
│ • Surgical edit APIs: `append_edge`, `remove_edge`,    │
│   `rename_target`                                      │
└────────────────────────────────────────────────────────┘
     │
     ▼  CstDocument::desugar_to_canvas()
┌────────────────────────────────────────────────────────┐
│ Tier 2: Desugared CST / Graph IR (`ast::GraphCanvas`)  │
│ • Splayed pairwise `EdgeRef`s                          │
│ • Resolved variables, cascaded theme/layout defaults   │
│ • Consumed unchanged by all 13 generators & engines    │
└────────────────────────────────────────────────────────┘
```

## Design Guarantees

1. **Zero Generator Breakage**: All 3rd-party backends (DOT, Mermaid, PlantUML, MSCGen, D3) and native layout engines (Layered DAG, State, Sequence, Tree, Force, Grid) consume the Tier 2 Desugared CST (`GraphCanvas`) unchanged via `CstDocument::desugar_to_canvas()`.
2. **Lossless Composition & Trivia**: Fan-outs (`a > (b, c, d)`), Cartesian lists (`a, b > c, d`), nested inner graphs (`b > (c > d, e > f) > z`), standalone & inline comments, blank lines, and indentation unit remain first-class nodes in `CstDocument` and serialize back verbatim via `to_diagrammer()`.
3. **Safe Visual Editing & Declaration Priorities**:
   - **Adding an edge (`append_edge`)** appends `a > e` at the end of the active scope rather than auto-compressing into an earlier `a > (b, c, d)` statement, ensuring nodes declared later inside groups are never hoisted into an outer scope.
   - **Removing an edge (`remove_edge`)** surgically splices `c` out of `a > (b, c, d)` to produce `a > (b, d)` or splits a chain `a > b > c` into `a > b` when removing `b > c`.
   - **Renaming (`rename_target`)** updates identifiers in-place across chains, lists, inner graphs, groups, and `layout { ... }` constraints while preserving surrounding comments and blank lines.

## Visualizer & API Entry Points

- Rust: `CstDocument::parse(code)`, `cst.to_diagrammer()`, `cst.desugar_to_canvas()`, `cst.desugar_to_canvas_with_files(...)`
- CLI / WASM:
  - `visualizer = "cst"` emits pretty-printed `CstDocument` JSON.
  - `visualizer = "cst2code"` emits byte-for-byte lossless Diagrammer code from either source or `CstDocument` JSON.
  - `visualizer = "desugared_cst"` / `"ast"` emits Tier 2 Desugared CST (`GraphCanvas`) JSON.
  - Passing `CstDocument` JSON to any generator/visualizer (`layered`, `state`, `dot`, etc.) automatically desugars via `desugar_to_canvas_with_files()`.
