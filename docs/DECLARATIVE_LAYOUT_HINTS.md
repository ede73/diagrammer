# Declarative Layout Hints (`layout { ... }`)

Diagrammer's `layout { ... }` block combines scalar layout parameters (`direction`, `rank-separation`, `node-separation`, `margin`) with **declarative spatial hints** expressed in natural Diagrammer syntax. Hints describe *author intent* (relative flow order, alignment, adjacency, grouping, and rendered wall anchors) without hardcoding physical `(x, y)` coordinates.

---

## 1. Design Principles

1. **Native Diagrammer Syntax** — Parenthesis-free infix relations and keyword statements operating on single identifiers or comma-separated target lists (just like `a, b > c, d` and `EQUAL a, b`).
2. **Nodes and Groups as First-Class Targets** — Every hint target may refer to either a **node ID** or a **group ID** at the active scope level.
3. **Two Orthogonal Spatial Frames**:
   - **Flow-Relative (Orientation-Invariant)**: `before`, `after`, `first`, `last`, `align`, `adjacent`, `together` adapt automatically when switching between `PORTRAIT` (top-to-bottom) and `LANDSCAPE` (left-to-right).
   - **Screen-Absolute (Compass Walls)**: `north`/`top`, `south`/`bottom`, `west`/`left`, `east`/`right` always refer to the final rendered bounding wall of the current scope, regardless of flow direction.
4. **Strictly Non-Recursive Scoping** — `layout { ... }` may appear at the canvas root or inside any `group` (at any nesting depth). A `layout` block governs **only direct members** (nodes and direct child groups) of the container in which it is declared.
5. **Forgiving Resolution (Never a Syntax Error)** — Referencing an identifier that belongs to an outer scope or is not present locally is **not** a syntax error. The layout engine filters each constraint's targets to local members of the active container and applies the remaining constraint gracefully.

---

## 2. Syntax Reference

Inside any `layout { ... }` block, scalar `key value` settings and declarative hint statements may be freely intermixed (separated by newlines or optional `;`). `direction` accepts `left-right` / `lr` / `landscape` and `top-down` / `td` / `portrait`; spacing accepts `rank-separation` (alias `rank-sep`) and `node-separation` (alias `node-sep`):

```diagrammer
layout {
    direction left-right
    rank-separation 50
    node-separation 25

    // Flow-axis ordering (supports comma lists and chaining)
    first ingress
    last archive
    auth before billing, analytics
    db, cache after api
    stage1 before stage2 before stage3

    // Lateral alignment, ordered adjacency, and soft proximity
    align billing, analytics
    adjacent api, cache, queue
    together worker1, worker2, worker3

    // Final-render compass wall anchors
    west monitor
    east logger
    north header
    south footer
}
```

### Complete Hint Vocabulary

| Category | Syntax | Aliases | Semantics |
| :--- | :--- | :--- | :--- |
| **Flow Order** | `LHS before RHS` | — | Every target in `LHS` is placed strictly before every target in `RHS` along the active flow axis. Supports chaining (`a before b before c`) and comma lists (`a, b before c, d`). |
| **Flow Order** | `LHS after RHS` | — | Inverse of `before`: every target in `LHS` is placed strictly after every target in `RHS` along the active flow axis. Supports chaining and comma lists. |
| **Flow Extremes** | `first a, b` | — | Pins targets to the leading extreme of the active flow axis (top rank in TD, left rank in LR, leftmost lifeline in Sequence, root/inner tier in Tree). |
| **Flow Extremes** | `last a, b` | — | Pins targets to the terminal extreme of the active flow axis (bottom rank in TD, right rank in LR, rightmost lifeline in Sequence, outer fringe in Tree). |
| **Same Tier** | `align a, b, c` | — | Places targets on the same flow-axis rank/tier (horizontal row in TD, vertical column in LR). Crossing minimization remains free to reorder them laterally. |
| **Ordered Neighbors** | `adjacent a, b, c` | — | Places targets on the same tier **immediately next to each other in exact written order** (`a \| b \| c`) with no intermediate nodes inserted between them. |
| **Soft Proximity** | `together a, b, c` | — | Soft clustering hint: keeps targets spatially close in the same neighborhood while allowing crossing minimization or force physics to choose the optimal arrangement. |
| **Compass Wall** | `north a, b` | `top` | Anchors targets to the **top wall** of the rendered container (canvas or group). |
| **Compass Wall** | `south a, b` | `bottom` | Anchors targets to the **bottom wall** of the rendered container. |
| **Compass Wall** | `west a, b` | `left` | Anchors targets to the **left wall** of the rendered container. |
| **Compass Wall** | `east a, b` | `right` | Anchors targets to the **right wall** of the rendered container. |

### Distinguishing `align`, `adjacent`, and `together`

| Keyword | Same Rank / Tier? | Consecutive (No Gaps)? | Preserves Written Order? |
| :--- | :---: | :---: | :---: |
| **`align`** | Yes | No | No (routing picks best order) |
| **`adjacent`** | Yes | **Yes** | **Yes** (`a \| b \| c`) |
| **`together`** | Soft | Soft | No (cluster cohesion only) |

### Composing Compass Walls
Corner placement composes naturally from orthogonal wall hints:

```diagrammer
layout {
    north monitor
    west monitor   // places monitor at the top-left corner of the current scope
}
```

---

## 3. Scoping & Non-Recursive Resolution

`layout { ... }` blocks are scoped strictly to the container where they are declared:

```diagrammer
a
{Services
    a > b, c
    b > d
    layout {
        west b
        adjacent a, b, c   // 'a' belongs to root, not Services -> filtered to: adjacent b, c
    }
}

layout {
    first a
    a before Services      // group names are valid targets at parent scope
}
```

* Because `a` was declared at the root level (outside `Services`), `a` is not a direct member of `Services`.
* Inside `Services`, `adjacent a, b, c` is **not** a syntax error — the resolver filters out `a` and applies `adjacent b, c` to the local members.
* Multiple `layout { ... }` blocks within the same container follow **"last replaces"** for scalar properties (`direction`, `rank-sep`, etc.) and **append in declaration order** for spatial constraints.

---

## 4. AST Representation

Both `GraphCanvas` and `GraphGroup` hold an optional `layout: Option<LayoutConfig>`:

```rust
pub struct LayoutConfig {
    pub engine: Option<String>,
    pub direction: Option<String>,
    pub padding: Option<String>,
    pub nodesep: Option<String>,
    pub ranksep: Option<String>,
    pub edgesize: Option<String>,
    pub margin: Option<String>,
    pub properties: HashMap<String, String>,
    pub constraints: Vec<LayoutConstraint>,
}

pub enum OrderRelation {
    Before,
    After,
}

pub enum CompassWall {
    North,
    South,
    East,
    West,
}

pub enum LayoutConstraint {
    Order {
        lhs: Vec<String>,
        relation: OrderRelation,
        rhs: Vec<String>,
    },
    First { targets: Vec<String> },
    Last { targets: Vec<String> },
    Align { targets: Vec<String> },
    Adjacent { targets: Vec<String> },
    Together { targets: Vec<String> },
    Wall {
        wall: CompassWall,
        targets: Vec<String>,
    },
}
```

* Chained expressions such as `a before b before c` normalize cleanly into consecutive `LayoutConstraint::Order` entries (`a before b`, `b before c`).
* Compass aliases (`top`, `bottom`, `left`, `right`) normalize to `CompassWall::{North, South, East, West}`.
* `DiagrammerGenerator` (`AST2CODE`) serializes both root and group-scoped `layout { ... }` blocks losslessly back to canonical Diagrammer DSL.

---

## 5. Archetype Engine Mapping

Each layout archetype interprets resolved constraints according to its geometric model (unsupported hints are safely ignored):

| Hint | Layered DAG / State | Sequence | Grid / Network Bus | Force-Directed | Graphviz DOT |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `before` / `after` | Minimum rank separation (`rank(u) < rank(v)`) | Lifeline left-to-right ordering | Row/column ordering | Directional bias force | Invisible ordering edges (`style=invis`) |
| `first` / `last` | Pin to `rank = 0` / `rank = max_rank` | First / last lifeline | First / last slot | Leading / trailing boundary pull | `rank=min` / `rank=max` |
| `align` | Force equal rank (`rank(a) == rank(b)`) | — | Same row or column | Soft co-planar spring | `{ rank=same; ... }` |
| `adjacent` | Same rank + consecutive lateral slots in order | Consecutive lifelines in order | Consecutive adjacent cells | Strong short-range spring | `{ rank=same; a -> b [style=invis]; }` |
| `together` | Soft rank/slot proximity weight | — | Same neighborhood/cluster | Intra-set attraction spring | Soft cluster / weight boost |
| `north`/`south`/`east`/`west` | Projected onto rank (`TD`: N/S, `LR`: W/E) and lateral edge (`TD`: W/E, `LR`: N/S) | `west`=`first`, `east`=`last` | Boundary edge pinning | Boundary gravity pull | `rank=min/max` + ordering |

