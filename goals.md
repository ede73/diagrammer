# Project Goals & Architectural Vision

This document captures the long-term vision, component architecture, and active milestone roadmap for the `diagrammer` project.

---

## 1. Primary Objectives

### 1.1 Eliminate Node.js & TypeScript Bloat
- **Problem**: The project historically relied on TypeScript transpilation (`tsc`), which pulls in Node.js, `npm`, large `node_modules` trees (Jest, Puppeteer, ts-node), and build-step friction.
- **Goal**: Because Diagrammer is a 100% Rust core compiled to WebAssembly and native binaries, Node.js is no longer a mandatory dependency. We have eliminated all TypeScript and Node runtime requirements from the build and web application.
- **Active Step (Complete Node Elimination)**: Purge leftover vendored package metadata (`web/js/mscgen/package.json`) to permanently stop false Dependabot alerts. All tests are 100% pure Rust (`cargo test` and `make browsertests`).

### 1.2 Modularize Deliverables: Core Language Library vs. Web Consumer (FamilyTree / Kotlin Integration)
- **Vision**: Enable external applications—such as a Kotlin familytree program—to embed and leverage Diagrammer's expressive syntax without pulling in web interfaces, JavaScript, MSCGen, or external visualization tools.
- **Single Monorepo with Multiple Clean Deliverables**:
  We do **NOT** need to split into multiple Git repositories. Cargo workspaces handle multiple distinct deliverables from the same repository:
  1. **Core Language Deliverable (`diagrammer-lang` / `diagrammer-core`)**:
     - 100% pure Rust library containing the grammar (`diagrammer.pest`), parser, and typed AST (`GraphCanvas`, `GraphVertex`, `GraphEdge`, `TypeRegistry`, custom shapes/operators).
     - Zero dependencies on web, JavaScript, DOM, or third-party visualizers.
     - Fast compilation, usable as a Rust `rlib`, C-ABI/JNI shared library (`cdylib`), or CLI AST emitter.
  2. **External Consumer Workflow (Kotlin / Custom Generators / Pure Layout Engine)**:
     - **Mode 1: Text DSL $\to$ AST**: If the user or app works with text diagram files, parse Diagrammer syntax into structured AST (via `diagrammer ast --json` or direct FFI/JNI bindings), allowing the app to act as its own custom domain generator.
     - **Mode 2: Pure Layout Engine (Geometry-Only, Zero Text Round-Trip)**: If the app already has programmatic domain objects in memory (e.g. `Person` nodes with dimensions and parent-child edges in a Kotlin app), it does not need the graphing text language at all. It can feed the raw graph topology `{ nodes: [{ id, width, height }], edges: [{ from, to }] }` directly into `diagrammer-layout` (Tree or Layered DAG) and receive computed `(x, y)` positions and edge routing splines to render natively in its own UI framework (Jetpack Compose, JavaFX, Canvas).
  3. **Visualizer & Generator Layer**:
     - Optional transpilers (DOT, PlantUML, Mermaid) and native layout engines (DAG, Sequence, Force, Tree) available when needed, but completely decoupled from the core grammar.
  4. **Web Deliverable (`web/` + WASM)**:
     - The interactive browser playground and Ace editor package consuming the compiled WebAssembly output (`build/wasm`), completely isolated as a consumer of the core language.
Restructure the project so that parsing, AST modeling, code generation, layout engines, and UI bindings are cleanly isolated library components with clear API boundaries:
1. **`diagrammer-parser`**: Grammar (Pest PEG) and lexing into CST/AST. Standalone parser library.
2. **`diagrammer-ast`**: Central graph model (`GraphCanvas`, `GraphVertex`, `GraphEdge`, `GraphGroup`).
3. **`diagrammer-generators`**: Target code transpilers (Graphviz DOT, MSCGen, PlantUML, Mermaid, JSON, etc.).
4. **`diagrammer-layout`**: First-party layout engines (Sequence, Hierarchical DAG, Tree, Force) producing vector SVG directly without external binaries.
5. **`diagrammer-cli`**: Native CLI application consuming the library for command-line parsing, generation, and direct SVG/image rendering.
6. **`diagrammer-wasm`**: Clean WebAssembly bindings (`wasm-bindgen`) for zero-build in-browser execution.

### 1.3 Unified Visualizer Pipeline (CLI & Web Parity)
- Visualizers operate identically across CLI and Web environments.
- Zero behavioral divergence between what is parsed/generated on the command line versus in the browser.
- **Piping Capabilities**:
  - The CLI supports piping raw intermediate output to stdout:
    ```bash
    echo 'a>b>c' | ./diagrammer dot
    echo 'a>b>c' | ./diagrammer mscgen
    ```
  - And piping directly into host visualizers or files:
    ```bash
    echo 'a>b>c' | ./diagrammer dot -o out.png
    echo 'a>b>c' | ./diagrammer sequence -o out.svg
    ```

### 1.4 Web UI Modernization & Decoupling
- Lightweight, zero-build frontend using browser ES modules.
- Assets served using the native Rust HTTP dev server (`./diagrammer serve`).
- Frontend connected directly to the WebAssembly engine (`build/wasm`).
- Responsive, dark-mode/light-mode theme-adaptive UI with crisp vector typography and SVG icon sets.

### 1.5 Generator vs. Visualizer Architecture & Runtime Metadata
- **Separation of Concerns**: Clarify the distinction between **Generator** (target code representation) and **Visualizer** (rendering engine):
  - *Graphviz*: Generator is DOT language; visualizer engines include `dot`, `neato`, `fdp`, `osage`, `twopi`, `sfdp`.
  - *AST*: Generators include JSON AST and Record Visualizer.
  - *D3*: Generator is hierarchical JSON; visualizers include Reingold-Tilford, Radial Dendrogram, CirclePacked, Sankey.
  - *Mermaid & PlantUML*: Domain-specific sequence generators rendered by external or in-browser engines.
- **Visualizer Hints as Presentation Subtypes for Native Archetype Engines**:
  - Rather than creating $N$ separate generators and $M$ layout engines, Diagrammer maintains a concise set of **Core Topology Archetypes** (Layered DAG, Sequence, Tree, Force, Timeline).
  - The `visualizer <hint>` directive acts as a polymorphic **presentation and styling subtype hint** passed into the archetype engine:
    - `visualizer uml`: Layered DAG engine uses UML class cards, member compartments, orthogonal elbow routing, and hollow triangle inheritance markers.
    - `visualizer network`: Layered DAG engine uses network topology iconography, multi-drop bus lines, IP/port tags, and router/switch node skins.
    - `visualizer er`: Layered DAG engine uses relational entity tables and crow's foot cardinality connectors (`||--|{`).
    - `visualizer flowchart`: Layered DAG engine uses rounded flow nodes, diamond decision splits, and smooth Bézier connectors.
    - `visualizer <unrecognized>`: Gracefully falls back to the default general-purpose layered DAG layout.
  - This completely avoids code explosion while empowering users to guide diagram styling and routing nuances directly via `visualizer <hint>`.
- **Unified Global AST Configuration & Canonical Invariants**:
  - **Theme & Layout as Global Cascading State**: `theme { ... }` and `layout { ... }` blocks (whether included via `include` or written inline) are parsed into global canvas properties.
  - **The "Last Replaces" Principle**: Later declarations overwrite previous declarations for overlapping keys, while non-overlapping properties cascade forward.
  - **Single Unambiguous AST Contract for Generators**: Generators consume an AST containing at most ONE canonical `Theme` and ONE canonical `Layout` object. Generators are completely decoupled from provenance (they do not need to know whether settings came from 0, 1, or 5 includes or in-line blocks). Visualizers and generators that lack theme/layout support (e.g. basic mscgen) safely and completely ignore them.
  - **Declarative Graph Theming on Preceding Nodes**: Theme colors (`vertex-color`, `edge-color`, etc.) apply globally to all uncolored nodes and edges across the graph regardless of whether the theme block is placed at the top or bottom of the document. Explicit element-level colors (`a#ff0000`, `rect d#000000`) strictly override ambient theme defaults.
  - **Web UI Theme Preset Dropdown (`Theme: [ (None) v ]`)**: Provides an ambient theme selector in the web toolbar prepending `include "<theme>"\n` dynamically upon parse, keeping diagram source code 100% clean and allowing diagrams to effortlessly override any theme settings with in-graph blocks.
- **Runtime Metadata**: Every visualizer exposes its execution runtime in the UI:
  - ⚡ **Browser (WASM/JS)**: Runs locally and privately in the browser with zero network or backend dependencies.
  - 🖥️ **CLI (Backend)**: Requires native host CLI binaries (`plantuml.jar`, `blockdiag`, etc.).
- **Graceful Group Degradation**: When projecting a graph with groups onto a visualizer that has no concept of groups (analogous to projecting 3D onto 1D, e.g., Sequence Diagrams), some structural container information is naturally lost:
  - **Flatten Groups**: Unwrap all groups (including nested groups) so all inner vertices (`a, b, c` in `GROUP`, `d, e, f` in `AnotherGroup`) are preserved as first-class vertices/participants.
  - **Preserve Vertex-to-Vertex Edges**: All vertex-to-vertex connections (both within a group and across groups, such as `b > e`) are rendered normally.
  - **Ignore Group-Level Links**: Edges connected directly to or from a group container (`GROUP --> AnotherGroup` or `node --> GROUP`) are ignored/omitted in group-less visualizers.

### 1.6 In-Browser WebAssembly Everywhere (Zero CLI Tools)
- Eliminate all backend CLI requirements for browser users:
  - **Mermaid**: Migrate from backend Node `mmdc` CLI to client-side `mermaid.js` rendering (`mermaid.render()`), making Mermaid diagrams 100% in-browser.
  - **Mermaid Generator Architecture**: Group Mermaid engines by semantic language families (Flowchart/Graph vs State vs Sequence vs ER) rather than string hacks:
    - *Flowchart / Graph (`dagre-d3`)*: 1:1 match for general DAGs, vertices, shapes, and subgraphs. [Implemented]
    - *State Diagram (`stateDiagram-v2`)*: 95% native match for state charts, mapping `beginpoint`/`endpoint` to `[*]`, and nested groups to `state Composite { ... }`. [Implemented]
    - *Sequence Diagram (`sequenceDiagram`)*: Chronological interaction model with Graceful Group Degradation. [Implemented]
    - *Class Diagram (`classDiagram`)*: UML object model with properties, methods, generics `~T~`, and relationships (`<|--`, `*--`, `o--`, `-->`, `..>`). [Implemented]
    - *Mindmap (`mindmap`)*: Pure hierarchical DFS spanning-tree projection from root with indentation and node shapes. [Implemented]
    - *Entity Relationship (`erDiagram`)*: Relational models with entities, attributes, and cardinality specifications (`||--|{`, `||--o{`, `}|--||`). [Implemented]
    - *CLI Generator Test Suite*: Native Rust tests in `crates/diagrammer-core/tests/mermaid_generators.rs` run syntax and sanitization invariants across diagram fixtures in ~0.05s via `cargo test`, bypassing heavy headless browser test runners for fast generator verification. [Implemented]
    - *Excluded Non-Graph Languages*: Pie charts (`pie`), quadrant charts (`quadrantChart`), XY charts (`xychart`), Git commit logs (`gitGraph`), user journeys (`journey`), Gantt calendars (`gantt`), and packet headers (`packet`) do not represent topological graphs and are excluded by design.
  - **Mermaid Source Analysis (`/Users/ede/src/mermaid`)**:
    - Inspection of Jison grammars (`packages/mermaid/src/diagrams/`) reveals that while Mermaid shares surface lexer conventions across diagrams (copy-pasting `%lex`, `%x acc_title`, `%x acc_descr`, `%%` comments, and arrow tokens from Andrew Brampton's `js-sequence-diagrams`), their AST models and grammar productions are distinct and strictly incompatible.
    - Diagrammer's unified grammar (`diagrammer.pest`) serves as the universal adapter, allowing a single expressive model to project cleanly into any of Mermaid's specialized target sub-languages without syntax hacks.
  - **External Python tools** (`blockdiag`, `actdiag`, `nwdiag`, `seqdiag`) & **Java tools** (`plantuml.jar`): Rather than running heavy multi-megabyte Pyodide or JVM WASM emulators, replace them directly with Diagrammer's native Rust layout engines.

### 1.7 First-Party Native Rust Layout Engines (Surpassing Graphviz & Mermaid)
Diagrammer's end goal is to provide its own native, beautifully styled layout engines in `crates/diagrammer-core/src/layout/` that render directly to vector SVG with zero external dependencies:
1. **Sequence Layout Engine (`layout/sequence.rs`)**:
   - Outperforms MSCGen and SeqDiag with modern vector aesthetics, theme awareness, and drop shadows.
   - Lifeline timeline geometry, message routing, self-referential loopbacks.
   - Lifeline activations (execution spans `[` and `]`).
   - Notes anchored to lifelines (`note right of A`, `note over A, B`).
   - Group frames (`loop`, `alt`, `opt`, `par`).
2. **Hierarchical Layered DAG Engine (`layout/layered.rs`)**:
   - Replaces Graphviz `dot` with a pure Rust Sugiyama layout:
     - Phase 1: Cycle removal (greedy feedback arc set).
     - Phase 2: Rank assignment (longest path / network simplex).
     - Phase 3: Crossing minimization (barycenter / median heuristic).
     - Phase 4: Coordinate assignment (Brandes-Köpf algorithm).
     - Phase 5: Advanced Orthogonal & Spline Routing:
       * **Channel Routing & Track Assignment**: Allocate distinct horizontal/vertical lanes in inter-rank channels so parallel edge trunks do not collapse onto the exact same coordinate.
       * **Port Distribution**: Distribute multiple edge connections evenly across node perimeter rather than collapsing all onto a single center anchor.
       * **Non-Occluding Edge Labels**: Render labels borderless with subtle text halos or offset toward ports (head/tail anchors) to prevent occlusion of adjacent paths.
       * **Compound / Container Routing**: Partition edges into container-internal routes (confined inside a cluster) vs inter-container highways traversing cluster boundaries.
3. **Graph Archetypes & Routing Topologies**:
   - **Type A: Hierarchical Layered DAG** (UML, ER, Flowcharts, State machines): Topological rank dictates layers; channel routing handles connectors.
   - **Type B: Monotonic Timeline / Lifeline** (Sequence diagrams, MSC, Gantt): 1D entities on one axis, strictly monotonic time progression on the other.
   - **Type C: Constrained Radial / Dendrogram Trees** (Reingold-Tilford, Sunburst, Mindmap): Parent-child radial or branching projection where routes follow fixed geometry.
   - **Type D: Temporal / Genealogical Graphs** (Family trees, Git branching DAGs): Dual-axis constraints where generational rank can either collapse inline or map to continuous temporal coordinates.
4. **Tree & Force Engines (`layout/tree.rs`, `layout/force.rs`)**:
   - Standalone Reingold-Tilford tree layout and physics spring-electrical layouts in pure Rust.

### 1.8 Diagrammer Language & Grammar Evolution
- **Universal Representation Philosophy**:
  "A graph language that allows describing anything, visualizable with anything else."
  - Diagrammer's container/group syntax (`{Person;Person ...}`) acts as an expressive, polymorphic structural representation without requiring language-specific keywords.
  - The same unified construct projects seamlessly as a UML Class diagram (with members, methods, visibility, and inheritance), as a Graphviz cluster, as a Record Visualizer table, or as a nested state/loop container depending on the target visualizer.
- **Participant Declarations & Stereotypes**:
  ```diagrammer
  participant "API Gateway" as api [color=#3b82f6, shape=actor]
  database "User DB" as db [color=#10b981, shape=cylinder]
  ```
- **Flow Control & Container Blocks**:
  - `loop "Retry 3 times" { ... }`
  - `alt "Success" { ... } else { ... }`
  - `while condition { ... }`
- **Rich Edge Heads & Multi-exit Subgraphs**:
  - Arrow types: `|->`, `<<->`, `|-|`, `..>`.
  - Subgraph entrance/exit auto-linking: `b > (c > d, e > f) > z`.

### 1.9 Complete Variable Interpolation & Full Label Semantics in Rust Core
- **Problem**: Variable substitution (`$(var)`) was only hooked into direct property assignments in `AstBuilder`, leaving `$(var)` unexpanded in labels, strings, and URLs. Crucial label destructuring pipeline logic (`setLabel` from legacy TypeScript) was missed during migration: leading colors (`;#ff0000...` or `;$(darkviolet)...`) were not extracted to `textcolor`, URLs (`[http://...]`) were not extracted to `url`, and contextual defaults (`VERTEX COLOR`, `VERTEX TEXTCOLOR`, `EDGE COLOR`, etc.) did not propagate to rendered elements.
- **Goal**:
  1. Port the full `setLabel` destructuring pipeline into `crates/diagrammer-core/src/builder.rs`.
  2. Perform variable expansion across all labels, quoted strings, and attribute positions using `ParsingContext.variables`.
  3. Extract leading text colors and bracketed URLs from labels into dedicated AST fields (`textcolor`, `url`) across vertices, edges, and groups.
  4. Expand golden parity test fixtures to include `colors.txt` and `url.txt` to guarantee zero regressions against legacy reference outputs.

### 1.10 Adaptive Diagram Theming & Perceptual Dark Mode Engine
- **Problem**: Graphs created with light-mode colors (e.g., `#FF0000`, dark text on light backgrounds, saturated fills) appear harsh, illegible, or "crusted" when viewed on dark canvases in modern dark-mode interfaces.
- **Immediate Solution (Automatic Perceptual Color Adaptation)**:
  - Implement a perceptual color adjustment algorithm (similar to browser dark-mode engines like Dark Reader) in OKLab/CIELAB color space.
  - Dynamically invert/compress luminance and tone down chroma so that:
    - Saturated reds like `#FF0000` shift to softer, contrast-safe dark-mode hues (e.g. `#ff6b6b`).
    - Dark text and borders automatically scale lightness against dark backgrounds to satisfy WCAG contrast ($\ge 4.5:1$).
- **Language & DSL Architecture Roadmap**:
  1. **`theme { ... }` block**: Declarative styling block for graph-wide and element styles (fonts, font sizes, palette tokens, stroke colors, dark/light variants).
  2. **`layout { ... }` block**: Engine-agnostic geometry tuning (padding, rank/node separation, edge weight/thickness, margins).
  3. **`include "..."` directive**: Modular preset loading for CLI and Web (e.g., `include "theme.diag"`, `include "layouts/compact.diag"`):
     - **CLI**: Resolves files relative to the script itself via `AstBuilder::with_base_dir()`.
     - **Web**: Standalone in-browser Theme / Logical Files editor tab storing logical files in localStorage, dynamically passed into WASM via `wasm_parse_and_generate_with_files`.
     - Diagrams remain clean and focused on logical graph connectivity without style boilerplate.

### 1.11 Core Language Design Principles: Graph Essence First, In-Place Augmentation & Position-Forward State
- **Fluency, Expressiveness & Terseness**: Diagrammer allows defining the core essence of a diagram in-place with minimal ceremonial syntax.
- **Global Existence & In-Place Augmentation**:
  - Referencing a vertex anywhere (e.g. `a > b`) immediately creates it globally.
  - In-place augmentation (e.g. `a;My Label`) enriches attributes without having to restate edges or forward-declare nodes.
  - Multiple references to the same edge (e.g. `a > "xxx" b` followed by `a > "yyy" b`) additively increments the edge text rather than duplicating edges.
- **Position-Forward Cascading Defaults (Flowing State)**:
  - Declarations like `edge color #ff0000`, `vertex color #...`, and `shape circle` apply strictly from their declaration position onward.
  - Previous declarations remain unaffected, while subsequent declarations inherit the active flowing defaults.
  - Explicit per-node attributes (e.g. `rect d` amidst `shape ellipse`) always override the ambient default baseline.

### 1.12 Rich Arrowhead Lines and Multi-Entrance / Multi-Exit Subgraph Auto-Linking
- **Rich Arrow Syntax**: Multi-character edge declarations (`-->`, `..>`, `==>`, `|->`, `|-->`, `|-|`, `|--|`, `<-->`, `<<-->>`) supported directly in the Pest grammar and AST builder without requiring artificial spacing or escaping.
- **Multi-Entrance / Multi-Exit Subgraph Chains**:
  - When nesting subgraphs in event chains (e.g., `start > (a > b, c > d) > end` or `(a > b \n c > d) > "merged" z`):
    - Entrances (`start -> a`, `start -> c`) are automatically linked from the preceding element.
    - Exits (`b -> end`, `d -> end` or `b -> z`, `d -> z`) are automatically linked to the succeeding element, preserving labels, colors, and line types.
    - Internal chain terminals are accurately tracked via `GraphGroup.chain_terminals`, ensuring cyclic chains (e.g. `(A > B > C > B > A)`) cleanly resolve their true terminal without corrupting sequence diagrams or golden generators.

### 1.13 First-Party Native Sequence Layout Engine: Activations, Anchored Notes, Dividers & Interaction Frames
- **Pure Vector Output**: Zero external JavaScript or Java dependencies; 100% Rust engine generating modern dark/light SVG sequence diagrams directly in WASM and CLI.
- **Lifeline Activations**: Automatically computes active intervals on lifelines when messages arrive at participants, rendering crisp `.ds-activation` bars.
- **Anchored Notes & Dividers**:
  - `label :: note` syntax splits into an interaction label on the message line and an anchored `.ds-note-box` callout next to the target lifeline.
  - Arrowless dotted self-edges (`A.A ; "delay"`) render centered time delay divider lines (`.ds-divider-line`).
  - Arrowless dashed self-edges (`A-A ; "phase"`) render full-width section headers (`.ds-divider-rect`).
- **Interaction Frames**:
  - Groups (`{ loop_retry; "loop Retry 3 times" ... }` or `{ alt_success; "alt ..." ... }`) render dashed container boxes (`.ds-frame-box`) with tagged corner labels (`.ds-frame-tag-text`).
- **Fixture**: Showcased in `tests/test_inputs/native_sequence.txt`.

### 1.14 Dynamic & Aspect-Oriented Meta-Graph Language (User-Defined Node Types, Operators & Self-Hosting SVG Shapes)
- **Problem & Motivation**: Currently, node shapes (`circle`, `diamond`, `database`, `actor`, etc.) and operators (`>`, `-->`, `..>`) are intrinsically hardcoded within the Pest grammar (`diagrammer.pest`) and layout engine Rust match statements (`shapes.rs`). Adding a new domain-specific shape (e.g. `auto` for a car, or custom cloud icons) requires modifying compiler internals and recompiling native/WASM binaries. Furthermore, image nodes currently rely on hardcoded local disk files (`ImageNode/actor2.png`).
- **Core Vision**: Make the Diagrammer graph language **dynamic and aspect-oriented**, enabling users to define custom shapes, vector geometry, remote assets, and edge operators directly within the diagram text:
  1. **User-Defined Node Types (`define <typename> { ... }`)**:
     - **Direct SVG Template Injection**:
       ```diagrammer
       define dude(width=80, height=60) {
         <svg viewBox="0 0 80 60">
           <circle cx="40" cy="20" r="15" fill="#38bdf8" />
           <path d="M 20 50 Q 40 30 60 50" stroke="#38bdf8" stroke-width="3" fill="none" />
         </svg>
       }
       dude Alice > dude Bob
       ```
       Renders arbitrary user-defined vector shapes directly in native layout engines without altering Rust core code.
     - **Simplified Geometry Primitives DSL (Logo/CSS-style)**:
       ```diagrammer
       define auto {
         rectangle(width=40, height=20, rx=4)
         circle(cx=10, cy=20, radius=6)
         circle(cx=30, cy=20, radius=6)
       }
       auto car1 > auto car2
       ```
       Enables rapid procedural shape creation without needing raw SVG markup.
     - **Decoupled Asset & URI Binding (Freeing the Disk)**:
       ```diagrammer
       define server {
         image = "https://cdn.example.com/icons/server.svg"
         # fallback = "file://assets/server.png"
       }
       server db1 > server db2
       ```
       Frees diagram authors from having local file paths on disk.
  2. **Self-Hosting Standard Prelude Architecture**:
     - Instead of maintaining a 300-line hardcoded `match shape` switch in Rust (`shapes.rs`), the entire built-in shape catalog (all 29 Graphviz shapes) will be declared directly in the language itself via a standard prelude (`std/shapes.diag` or built-in virtual include):
       ```diagrammer
       # std/shapes.diag
       define circle { ... }
       define diamond { ... }
       define database { ... }
       ```
     - The Rust layout engine shrinks to a clean, universal template-instantiating SVG engine.
  3. **Custom Operator Redefinitions & Shape-as-Arrowhead (`define operator <op> { ... }`)**:
     - Strongly-typed enum attributes in grammar (unquoted keywords: `type: bidirectional`, `style: dashed`, NOT loose quoted strings).
     - **Polymorphic Shape Arrowheads (`arrowhead: <shape>`)**: Any user-defined shape (e.g. `dude`, `auto`) can serve as an edge arrowhead marker:
       ```diagrammer
       define dude(width=80, height=60) {
         circle(cx=40, cy=20, r=15)
       }

       define operator <> {
         type: bidirectional
         style: dashed
         arrowhead(width=12, height=12, rotation=0): dude()
         action: start-sequence-block
       }

       client <> server; "mTLS handshake with dude arrowheads"
       ```
     - **Clean Responsibility Separation**:
       - `arrowhead(width=12, height=12, rotation=0)` defines the **viewport / terminal frame container** (marker size, rotation, offset) governed by the host edge layout.
       - `: dude(...)` defines the **shape content filler** (the vector graphics template being projected into that frame, receiving any template-specific arguments).
       - Decouples terminal frame constraints from template internal parameters completely.
  4. **Aspect-Oriented Compilation (Two-Pass Type Environment)**:
     - **Pass 1 (Pre-Scan & Macro Expansion)**: Gathers all `define` blocks and `include` directives to construct the document's dynamic `TypeRegistry` (shapes, operators, aliases).
     - **Pass 2 (AST Construction)**: Parses the topology using the populated `TypeRegistry`, eliminating grammar ambiguities while supporting arbitrary user extensions.

### 1.15 Native Network Architecture Layout
- **Vision**: First-party layout engine support for network topologies, horizontal subnet bus rails, and multi-homed bridging nodes (e.g. firewalls, routers, multi-NIC servers connecting multiple subnets), completely eliminating reliance on legacy external network graphing tools.

### 1.16 Web UI Workspace Ergonomics
- **Splitter & Inspector**: Draggable horizontal splitter between the code/AST tabs and the canvas for flexible screen utilization; full vertical and horizontal scrollbars for inspecting deeply nested AST trees.

### 1.17 Two-Tier CST & Lossless Roundtrip Architecture
- **Vision**: Formalize a clean separation between lossless Concrete Syntax Tree (CST) and Desugared CST:
  - **Tier 1 Concrete Syntax Tree (CST)**: Retains full verbatim author syntax without premature desugaring—including multiplexed edge statements (`a,b,c > d,e,f`), fan-outs (`a > (b, c, d)`), explicit control-flow loop discriminators (`while` / `do..until`), conditional branches (`if`/`elseif`/`else`/`endif`), variable definitions (`$(name:val)`), comments, and exact verbatim whitespace (spaces, tabs, CRLF/LF, blank lines).
  - **Tier 2 Desugared CST (`GraphCanvas`)**: Provides splayed binary edge pairs `(u, v)`, resolved variables/includes, and flat vertex lists on demand via `desugar_to_canvas()`, feeding all 13 backend layout engines and 3rd-party generators without polluting the author's source syntax.
  - **Lossless CST2CODE Roundtripping**: Guarantees byte-for-byte preservation of untouched source across `Code -> CST -> Code` and surgical visual edits.

### 1.18 Declarative Abstract Layout Hints (`layout { ... }`) & Modular Theming
- **Vision**: Provide user-directed layout hints inspired by modern composable and constraint systems (Jetpack Compose, ConstraintLayout, RelativeLayout) using orientation-invariant relational terms:
  - **Abstract Spatial Relations**: `before(A, B)` / `after(A, B)` (along the active flow axis), `side_by_side(A, B)` (perpendicular to active flow axis), and `adjacent(A, B)` / `together(A, B, C)` (clustering / co-location).
  - **Orientation Invariance**: Hints apply consistently whether the diagram layout is top-to-bottom, bottom-to-top, left-to-right, portrait, or landscape, giving users precise composition control without forcing layout engines into brittle, hardcoded $(x, y)$ coordinate assignments.
  - **Modular Theme & Layout Blocks**: Enable decoupled, reusable stylesheets and layout configurations via `layout { ... }`, `theme { ... }`, and modular `include "file.diag"` statements.

### 1.19 Interactive Web UI Visual-to-Code Bi-directional Editing
- **Vision**: Transform the web environment from a passive viewer into a full interactive visual diagram editor:
  - Direct manipulation on the SVG canvas (node dragging, edge connection, alignment adjustments, and property panels).
  - Continuous bidirectional synchronization where graphical actions immediately update the underlying AST and serialize cleanly into canonical Diagrammer DSL code in real time.

---

## 2. Target Component Architecture

```text
               +----------------------------------+
               |        diagrammer-parser         |  (Pest PEG grammar)
               +----------------------------------+
                                |
                                v
               +----------------------------------+
               |          diagrammer-ast          |  (GraphCanvas model)
               +----------------------------------+
                                |
                +---------------+---------------+
                |                               |
                v                               v
    +-----------------------+       +-----------------------+
    | diagrammer-generators |       |   diagrammer-layout   |
    | (DOT, MSCGen, etc.)   |       | (Sequence, DAG, Tree) |
    +-----------------------+       +-----------------------+
                |                               |
                +---------------+---------------+
                                |
                +---------------+---------------+
                |                               |
                v                               v
    +-----------------------+       +-----------------------+
    |    diagrammer-cli     |       |    diagrammer-wasm    |
    |   (Native binary)     |       |  (In-browser engine)  |
    +-----------------------+       +-----------------------+
         |             |                        |
      [stdout]     [render]                     v
    Raw code text   SVG/PNG            [Web UI / DOM Canvas]
```

---

## 3. Incremental Milestones

| Milestone | Scope | Status | Outcome |
| :--- | :--- | :---: | :--- |
| **M1: Legacy JS Elimination** | Delete `js/`, `export/`, decouple web configs, update build rules. | **Done** | Zero legacy JS CLI tools; pure Rust core. |
| **M2: Rust CLI Pipelining** | Native `diagrammer` binary supporting text stdout and image rendering. | **Done** | `echo 'a>b' \| ./diagrammer dot -o out.png`. |
| **M3: Web UI Modernization** | Replace TypeScript with zero-build ES modules; vector icons and dark theme. | **Done** | Modern theme-adaptive UI, vector SVG nodes, zero-build ES modules. |
| **M4: Native Rust Dev Server** | Built-in HTTP static dev server in the CLI. | **Done** | `./diagrammer serve [port]`. |
| **M5: Generator & Visualizer UI Reorganization** | Enriched metadata (`family`, `engine`, `runtime`), clean dropdowns, runtime status badge. | **Done** | Real-time ⚡ Browser vs 🖥️ CLI indicator; clean menu layout. |
| **M6: Native Sequence Layout Engine (Prototype)** | First-party Rust sequence layout in `crates/diagrammer-core/src/layout/sequence.rs`. | **Done** | Standalone vector SVG directly in CLI (`-o out.svg`) and WASM browser UI without external tools. |
| **M7: In-Browser Mermaid Client** | Embed `mermaid.min.js` in `web/` to execute `mermaid_sequence` client-side. | **Done** | Eliminates Node `mmdc` CLI requirement; runs 100% in browser. |
| **M8: Advanced Sequence Engine Features** | Activations (`[`/`]`), notes (`note right of A`), and container frames (`loop`/`alt`). | **Done** | Completely supersedes MSCGen and SeqDiag feature sets. |
| **M9: First-Party Hierarchical DAG Engine** | Implement Sugiyama layered layout in pure Rust (`layout/layered.rs`). | **Done** | Zero-dependency hierarchical DAG & UML layout engine compiling to CLI and WebAssembly. |
| **M10: Grammar & DSL Extensions** | Control flow blocks (`alt`, `loop`, `while`), rich arrowheads, subgraph linking. | **In Progress** | Rich arrowheads & subgraph linking landed; control flow next. |
| **M11: Rust Crate Splitting** | Split `diagrammer-core` into modular workspace crates (`parser`, `ast`, `generators`, `layout`). | **Planned** | Standalone library usage and crisp crate boundaries. |
| **M12: Pure Rust Headless Browser Tests** | Implement 100% Rust browser test suite via Chrome DevTools Protocol (`headless_chrome`), eliminating Node.js test harness. | **Done** | Native Cargo browser integration tests (`make browsertests`) executing in under 5 seconds with zero Node/Puppeteer dependencies. |
| **M13: Icon & Type Asset Modernization** | Re-render all repository PNG icon and type assets from modern vector SVGs using `rsvg-convert`. | **Done** | Eliminates legacy 2023 pixelated clip-art from Graphviz and web visualizations (PR #78). |
| **M14: Native Layout Node Shapes, Styles & Icons** | Implement full shape catalog (`circle`, `diamond`, `database`, `actor`, etc.), stroke styles (`bold`, `dashed`, `dotted`), and image/icon embedding in native Rust layout engines. | **Done** | Native engines (`layered`, `force`, `tree`, `grid`) render full node shape, style, and icon semantics matching `tests/test_inputs/nodes.txt`. |
| **M15: Dynamic Meta-Graph Language & Self-Hosting Prelude** | Add `define <typename> { ... }` (SVG template injection, primitives DSL, dynamic instantiation), `define operator`, and migrate built-in shapes to self-hosting prelude. | **In Progress** | Part A landed: `define <name>(width=W, height=H) { ... }` (raw SVG and geometry primitives DSL), dynamic instantiation (`custom_type node`), two-pass resolution, and native rendering across all 4 layout engines. |
| **M16: Native Network Architecture Layout** | First-party multi-subnet bus rails and multi-homed routing in Grid engine. | **Planned** | Native network architecture diagrams with zero external tools. |
| **M17: Web UI Workspace Ergonomics** | Draggable pane splitter and scrollable AST inspector. | **Planned** | Flexible workspace layout and full AST tree readability. |
| **M18: Two-Tier CST Architecture & Lossless Roundtripping** | Formalize Tier 1 verbatim CST (`CstDocument`) vs. Tier 2 Desugared CST (`GraphCanvas`); native CST2CODE fidelity. | **Done** | Full verbatim CST with comments & whitespace, byte-for-byte roundtrip across all 82 fixtures, and single-pipeline CST visual editor landed in CLI and Web UI. |
| **M19: Declarative Abstract Layout Constraints** | Orientation-invariant relational hints (`before`, `after`, `side_by_side`, `together`) in `layout { ... }`. | **Planned** | User composition guidance independent of layout rotation and coordinate hardcoding. |
| **M20: Web UI Bi-directional Visual Editor** | Direct manipulation on SVG canvas continuously synchronized with canonical Diagrammer DSL. | **Planned** | Visual-to-code editable graphs in browser. |
