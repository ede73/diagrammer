# Diagrammer Visualizer Handbook

Practical, copy-paste-ready guides, syntax cheat-sheets, and quirks for every native visualizer.
Clicking any visualizer badge (`LAYERED UML ↗`, `FLOWCHART ↗`, `SEQUENCE ↗`, `BUS TOPOLOGY ↗`, etc.) in the Web UI jumps directly to its section here.

> **Navigation**: [`layered`](#layered) · [`flowchart`](#flowchart) · [`native_sequence`](#native_sequence) · [`state`](#state) · [`swimlane`](#swimlane) · [`tree`](#tree) · [`grid`](#grid) · [`force`](#force) · [`pie`](#pie) · [`matrix`](#matrix) · [`venn`](#venn) · [`chord`](#chord) · [`sankey`](#sankey)
>
> See also: **[Language Reference (EBNF)](LANGUAGE_REFERENCE.md)** · **[Visual Gallery](GALLERY.md)** · **[Declarative Layout Hints](DECLARATIVE_LAYOUT_HINTS.md)**

---

## `layered`

**Hierarchical Layered DAG, Architecture, UML Classes & Polymorphic Containers** (`visualizer layered`)

<table>
<tr>
<td width="52%" valign="top">

```diagrammer
visualizer layered
theme { background: transparent }

layout {
    direction left-right
    first gw
    auth before db
}

gw[API Gateway] #2563eb > "HTTPS" (
    auth[Auth Service] #7c3aed,
    orders[Order Service] #059669
)
database db[PostgreSQL] #4f46e5
(auth, orders) > db

// Cardinality (tail, head & center labels)
Order "1" > "0..*" LineItem; contains
```

</td>
<td width="48%" align="center" valign="top">
  <img src="images/generated/layered_chain.svg" alt="Layered DAG" width="380" />
</td>
</tr>
</table>

### Syntax Cheat-Sheet
| Feature | Syntax | Result |
|---|---|---|
| Freeform / multi-line node | `id[Line 1\nLine 2] #2563eb` | Styled rounded box with multi-line label |
| Fan-out / Fan-in | `a > (b, c)` · `(a, b) > c` | Parallel edges without repeating endpoints |
| Tail, Head & Center labels | `Order "1" > "0..*" LineItem; contains` | Multiplicity at ends + label on center |
| Cluster / Group | `{Backend[Backend Services] #1e293b ... }` | Dashed titled container around children |
| UML Class box | `{Person[Person]` + `name[+String]` + `age[-int]` + `}` | Auto-detects `+`/`-`/`#`/`_` visibility members |
| Scoped Namespace | `{!Person[Person] ...}` then `Course!name > Person!name` | Isolates local member IDs & routes member-to-member |
| Layout Steering | `layout { direction left-right; first a; a before b; adjacent x, y; north m; south l }` | Exact rank & column constraints ([Full Guide](DECLARATIVE_LAYOUT_HINTS.md)) |
| Embedded Visualizer | `{Auth[Handshake]` + `visualizer native_sequence` + `... }` | Renders another engine live inside the cluster! |

### Quirks & Tips
- **UML Class detection**: A group renders as a UML class box automatically when its child labels start with `+`, `-`, `#`, or `_`. Prefix with `!` (`{!ClassName`) whenever two classes share member names like `name` or `id`.
- **Don't fight the layout**: Instead of adding dummy edges, add a `layout { ... }` block at root or inside any `{Group}` to pin `first`, `last`, `before`, `adjacent`, or compass walls (`north`/`south`/`east`/`west`).
- **Custom shapes & operators**: Use `define router { <svg>...</svg> }` and `define operator ==> { color: #ef4444; style: bold }` right in the same file ([Gallery](GALLERY.md#10-pure-inline-vector-svg-shapes-define-vs-local-images--custom-operators)).

---

## `flowchart`

**ISO 5807 Structured Control-Flow Flowchart** (`visualizer flowchart` or `visualizer flow`)

<table>
<tr>
<td width="52%" valign="top">

```diagrammer
visualizer flowchart

build[Build & Package] #2563eb

if unit tests pass then
    stage[Deploy to Staging] #7c3aed
    do
        probe[Health Check] #0ea5e9
    until healthy
    prod[Promote to Prod] #059669
else
    notify[Alert Team] #dc2626
    rollback[Keep Previous Build] #334155
end if
```

</td>
<td width="48%" align="center" valign="top">
  <img src="images/generated/flowchart_deploy.svg" alt="ISO 5807 Flowchart" width="320" />
</td>
</tr>
</table>

### Syntax Cheat-Sheet
| Construct | Syntax | Result |
|---|---|---|
| Process step | `step[Do Work] #2563eb` or `a > b` | Rounded process box (auto-sequenced top-down) |
| Branching | `if cond then ... elseif cond2 then ... else ... end if` | Decision diamonds with green `Yes` / amber `No` pills |
| Pre-test loop | `while cond ... end while` | Top diamond + orthogonal left loopback rail |
| Post-test loop | `do ... until cond` | Body first, bottom diamond + left loopback rail |
| Terminators | *(automatic)* | Green `Start` and red `End` stadium pills |

### Quirks & Tips
- **Both keyword styles work**: `elseif` or `else if`, `endif` or `end if`, `endwhile` or `end while` — all supported at arbitrary nesting depth.
- **Question marks are automatic**: Writing `if healthy then` renders `healthy?` inside the diamond (if you already include `?`, it won't double it).
- **Transpilation still works**: The exact same file can also be transpiled to DOT via `./diagrammer dot file.txt`.

---

## `native_sequence`

**Monotonic Sequence & Protocol Interaction Diagram** (`visualizer native_sequence`)

<table>
<tr>
<td width="52%" valign="top">

```diagrammer
visualizer native_sequence
theme { background: transparent }

client[Web Client] #2563eb
auth[Auth Service] #059669

client <> client; Broadcast: online
client -$(b:#1e3a8a) client; Phase 1: Auth
client > "POST /login::Checks JWT & MFA" auth
auth > auth; verifySignature()

if token valid then
    auth .> #22c55e client; 200 OK (JWT)
    while job running do
        client > "poll()" auth
        auth .> client; 75%
    endwhile
else
    auth /> #ef4444 client; 401 Dropped
endif
```

</td>
<td width="48%" align="center" valign="top">
  <img src="images/generated/sequence_showcase.svg" alt="Native Sequence Diagram" width="380" />
</td>
</tr>
</table>

### Syntax Cheat-Sheet
| Operator / Syntax | Meaning |
|---|---|
| `a > "msg" b` or `a > b; msg` | Solid synchronous call (activates lifeline bar) |
| `a .> b; msg` or `a -> b; msg` | Dashed/dotted async message or return |
| `a <> b; msg` | Auto-return call (draws call + return automatically) |
| `a <> a; msg` | Broadcast banner initiated by `a` |
| `a > a; work()` | Self-call loop on lifeline `a` |
| `a /> b; lost` or `a </ b; lost` | Lost / dropped signal arrow |
| `a > "call()::Note text" b` | Inline sticky note attached to the message (`::` splits label & note) |
| `a -$(b:#1e3a8a) a; Phase 1` | Full-width phase divider banner |
| `a .$(r:#64748b) a; 5s later` | Dotted time-gap separator |
| `if cond then ... else ... endif` | `alt` / `else` combined fragment frame |
| `while cond do ... endwhile` | `loop` combined fragment frame |

### Quirks & Tips
- **Participant order** follows first appearance — declare styled participants (`client[Web Client] #2563eb`) at the top to lock left-to-right column order.
- **Colors on arrows**: Put `#RRGGBB` right after the operator (`auth .> #22c55e client; 200 OK`) to color individual call arrows.

---

## `state`

**Finite State Machine & Composite States** (`visualizer state`)

<table>
<tr>
<td width="52%" valign="top">

```diagrammer
visualizer state
theme { background: transparent }

idle[Idle] #334155
auth[Authenticating] #2563eb
active[Active\nSession] #059669
locked[Locked] #d97706
closed[Closed] #dc2626

idle > "login()" auth
auth > "verified" active
auth > "3x failed" locked
locked > "reset()" idle
active > "timeout" idle
active > "logout()" closed
```

</td>
<td width="48%" align="center" valign="top">
  <img src="images/generated/state_machine.svg" alt="State Machine" width="360" />
</td>
</tr>
</table>

### Quirks & Tips
- Supports `layout { first ...; last ...; north ...; south ...; adjacent ... }` for crisp compass-wall placement.
- Supports **nested composite states** (`{Active ... }`) and even **polymorphic embedded visualizers** (e.g. a `native_sequence` inside a state — see [Mars Rover Poly](GALLERY.md#16-polymorphic-multi-engine-composition-multiple-visualizers-in-one-render)).

---

## `swimlane`

**Cross-Functional Process Swimlanes** (`visualizer swimlane`)

<table>
<tr>
<td width="52%" valign="top">

```diagrammer
visualizer swimlane

{[Customer]
    order[Place Order] > pay[Submit Payment]
}
{[Backend API]
    pay > validate[Validate Card] > fulfill[Fulfill]
}
{[Warehouse]
    fulfill > pack[Pack Box] > ship[Ship Parcel]
}
```

</td>
<td width="48%" align="center" valign="top">
  <img src="images/generated/swimlane_process.svg" alt="Swimlane Process" width="380" />
</td>
</tr>
</table>

### Quirks & Tips
- Every top-level group (`{[Lane Title] ...}`) becomes a dedicated swimlane band.
- To hand off between lanes, simply reference the previous lane's node ID as the source of the next edge (`pay > validate`).

---

## `tree`

**Tidy Hierarchical Tree & Dendrogram** (`visualizer tree` or `visualizer dendrogram`)

<table>
<tr>
<td width="52%" valign="top">

```diagrammer
visualizer tree

Root > (Core, Modules, Storage)
Core > (Parser, AST, Generator)
Modules > (Auth, Network, UI)
Storage > (Disk, Cache, Files)
Parser > (Lexer, Grammar)
UI > (Components, Layout, Theme)
```

</td>
<td width="48%" align="center" valign="top">
  <img src="images/generated/tree_dendrogram.svg" alt="Tree / Dendrogram" width="380" />
</td>
</tr>
</table>

### Quirks & Tips
- Parenthesized fan-outs `Parent > (Child1, Child2, Child3)` are the cleanest way to write trees without repeating parent names.
- Uses Reingold-Tilford tidy subtree spacing so wide subtrees never overlap sibling branches.

---

## `grid`

**Network Bus & 2D Multi-Homed Topology** (`visualizer grid` or `visualizer network_bus`)

<table>
<tr>
<td width="52%" valign="top">

```diagrammer
visualizer network_bus

{dmz[DMZ (210.0.1.0/24)]
    web01[210.0.1.1]
    web02[210.0.1.2]
}
{internal[Internal LAN (172.16.0.0/24)]
    web01[172.16.0.1]
    web02[172.16.0.2]
    db01[172.16.0.10]
}
```

</td>
<td width="48%" align="center" valign="top">
  <img src="images/generated/network_bus.svg" alt="Network Bus" width="360" />
</td>
</tr>
</table>

### Quirks & Tips
- Each `{group; Subnet Label ...}` renders as a horizontal bus rail.
- **Multi-homed hosts**: Mentioning the same node ID (`web01`) inside two different subnet groups automatically draws vertical drop lines connecting it to both buses with per-interface IP labels.

---

## `force`

**Force-Directed Physics Network** (`visualizer force`)

<table>
<tr>
<td width="52%" valign="top">

```diagrammer
visualizer force
theme { background: transparent }

hub[API Mesh] #2563eb > (
    svc1[Auth] #7c3aed,
    svc2[Users] #059669,
    svc3[Billing] #d97706,
    svc4[Search] #0ea5e9,
    svc5[Notify] #ec4899
)
svc1 > svc2 > svc3 > svc5
svc4 > svc2
```

</td>
<td width="48%" align="center" valign="top">
  <img src="images/generated/force_mesh.svg" alt="Force-Directed Network" width="340" />
</td>
</tr>
</table>

### Quirks & Tips
- Deterministic Fruchterman-Reingold physics layout — identical source always produces the identical SVG without randomness.

---

## `pie`

**Pie, Donut & Multi-Level Sunburst** (`visualizer pie`, `donut`, `multipie`, `sunburst`)

<table>
<tr>
<td width="52%" valign="top">

```diagrammer
visualizer multipie

root[Annual\nBudget] > (
    eng[Engineering] 55% #2563eb,
    prod[Product] 25% #7c3aed,
    ops[Operations] 20% #0d9488
)
eng > (core[Core Platform] 25%, ai[AI / ML] 20%, infra[Cloud Infra] 10%)
prod > (design[Design] 15%, research[Research] 10%)
ops > (sec[Security] 12%)
```

</td>
<td width="48%" align="center" valign="top">
  <img src="images/generated/pie_budget.svg" alt="Multi-level Pie / Sunburst" width="320" />
</td>
</tr>
</table>

### Quirks & Tips
- **Auto-remainder**: In `multipie`/`sunburst`, if children sum to less than their parent (e.g. `sec 12%` under `ops 20%`), the engine automatically synthesizes the remaining slice (`8%`)!
- Supports both inline weights (`a 45%`, `b 120`) and `data { csv { ... } map label ... map value ... }`.
- Default background is `transparent` for seamless light/dark embedding; supports `#RRGGBBAA` alpha hex colors.

---

## `matrix`

**Relationship Matrix, RACI & Data-Driven Heatmap** (`visualizer matrix` or `visualizer heatmap`)

<table>
<tr>
<td width="52%" valign="top">

```diagrammer
visualizer matrix

[Auth API] > ("R" [Alice], "A" [Bob], "C" [Carol], "I" [Dave])
[Billing]  > ("C" [Alice], "R" [Bob], "A" [Carol], "I" [Dave])
[Frontend] > ("I" [Alice], "C" [Bob], "R" [Carol], "A" [Dave])
[Infra]    > ("A" [Alice], "I" [Bob], "C" [Carol], "R" [Dave])
```

</td>
<td width="48%" align="center" valign="top">
  <img src="images/generated/matrix_raci.svg" alt="RACI Matrix" width="320" />
</td>
</tr>
</table>

### Syntax Cheat-Sheet
| Mode | Syntax | Result |
|---|---|---|
| Relationship dots | `A > 1` (filled `●`), `B .> 2` (hollow `○`), `C <> 3` (double `◎`) | L-shaped bipartite dot matrix |
| RACI badges | `[Row] > ("R" [Col1], "A" [Col2], "C" [Col3], "I" [Col4])` | Color-coded R/A/C/I badges |
| Heatmap | `visualizer heatmap` + `data { csv { ... } map from ... map to ... map value ... }` | 5-stop perceptual color ramp + legend |

---

## `venn`

**2-Set Area-Proportional, 3-Set & 4-Set Venn Diagrams** (`visualizer venn`)

<table>
<tr>
<td width="52%" valign="top">

```diagrammer
visualizer venn

{Story #3b82f6; story (concept)
    a[research doc]
    b[visual metaphor]
    c[successful\nvisualization]
}
{Goal #ec4899; goal (function)
    b
    c
    d[template]
}
```

</td>
<td width="48%" align="center" valign="top">
  <img src="images/generated/venn_4set.svg" alt="4-Set Venn Diagram" width="340" />
</td>
</tr>
</table>

### Quirks & Tips
- **Zero new syntax**: Just put shared node IDs into 2, 3, or 4 groups — the engine computes exact bitmask intersections automatically (using Grünbaum/McCandless 4-ellipse geometry for 4 sets).
- For **2-set area-proportional** circles, attach numeric weights to the groups and intersection items ([Gallery](GALLERY.md#14-4-set--area-proportional-2-set-venn-diagrams-zero-new-syntax)).

---

## `chord`

**Weighted Chord & Grouped Circular Ecosystem** (`visualizer chord`)

<table>
<tr>
<td width="52%" valign="top">

```diagrammer
visualizer chord

{Traffic #3b82f6; TRAFFIC SOURCES
    seo[Organic SEO]
    ads[Paid Search]
}
{Checkout #10b981; PAYMENT
    stripe[Stripe]
    paypal[PayPal]
}
seo > stripe 45
ads > paypal 30
```

</td>
<td width="48%" align="center" valign="top">
  <img src="images/generated/chord_ecosystem.svg" alt="Grouped Circular Chord" width="340" />
</td>
</tr>
</table>

### Quirks & Tips
- **Weighted flows** (`a > b 45` or `data { csv { ... } }`) render proportional Bezier chord ribbons.
- **Grouped nodes** (`{Group ...}`) organize sectors around the perimeter with curved hierarchical edge bundling across groups.

---

## `sankey`

**Multi-Stage Sankey Flow Diagrams** (`visualizer sankey`)

<table>
<tr>
<td width="52%" valign="top">

```diagrammer
visualizer sankey

enter[Customer\nenter] > (ad 700, search 200, ext 100)
(ad 399, search 50, ext 75) > mobile
(ad 301, search 150, ext 25) > desktop
(mobile 393, desktop 357) > browse
(mobile 131, desktop 119) > exit
```

</td>
<td width="48%" align="center" valign="top">
  <img src="images/generated/sankey_flow.svg" alt="Sankey Flow" width="380" />
</td>
</tr>
</table>

### Quirks & Tips
- Supports **all 4 data styles** on the exact same funnel: inline numeric weights, `data { csv { ... } }`, `data { json { ... } rows $.flows[*] }`, and `data { xml { ... } rows /flows/flow }` ([See all 4 sources in Gallery](GALLERY.md#11-sankey-flow-diagrams-1-diagram-4-equivalent-data-sources)).
