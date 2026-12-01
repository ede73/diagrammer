# Diagrammer Visual Gallery

Every diagram below is **auto-rendered directly by `./diagrammer`** into **100% pure standalone vector SVG** from real Diagrammer source — never screenshots, never out of sync, zero runtime JavaScript required.
Click **Diagrammer Source** under any diagram to see the exact code that produced it.

> Want the full language syntax and EBNF grammar? See the **[Language Reference](LANGUAGE_REFERENCE.md)**.

---

## 1. Polymorphic Multi-Engine Composition (Multiple Visualizers in One Render)

Diagrammer can run **multiple interconnected visualization engines inside a single render** — here a Layered DAG embeds a live Native Sequence diagram and a Tree/Dendrogram and links directly between them.

<!-- @diagrammer id=poly_diagram src=tests/test_inputs/poly_1_layered_sequence_tree.txt vis=layered width=540 -->

<!-- @diagrammer id=mars_rover_poly src=tests/test_inputs/mars_rover_poly.txt vis=layered width=640 -->

## 2. ISO 5807 Flowcharts (`if / elseif / else`, `while`, `do ... until`)

Native structured control-flow rendering with Start/End stadium terminators, decision diamonds, orthogonal loopback rails, and `"Yes"`/`"No"` pills. (You can also transpile the exact same source to DOT via `./diagrammer dot` if needed.)

<!-- @diagrammer id=flowchart_deploy src=tests/test_inputs/flowchart_deploy.txt vis=flowchart width=480 -->

<!-- @diagrammer id=flowchart_loops src=tests/test_inputs/flowchart_loops.txt vis=flowchart width=440 -->

<!-- @diagrammer id=state_conditionals src=tests/test_inputs/state_conditionals.txt vis=flowchart width=520 -->

## 3. Native Sequence Diagrams (Full Feature Showcase)

Styled participants, broadcasts, auto-return calls, phase dividers, inline notes (`::`), self-calls, activation bars, async dashed returns, lost signals (`/>`), `if / else` (`alt`) frames, `while` (`loop`) frames, and time-gap separators:

<!-- @diagrammer id=sequence_showcase src=tests/test_inputs/sequence_showcase.txt vis=native_sequence width=660 -->

<!-- @diagrammer id=sequence_control_flow src=tests/test_inputs/sequence_control_flow.txt vis=native_sequence width=620 -->

## 4. Layered DAG, Architecture & Declarative Layout Hints

<!-- @diagrammer id=layered_chain vis=layered width=640 -->
```diagrammer
visualizer layered

theme {
    background: transparent
}

{Edge #1e3a8a; Edge Layer
    client[Web / Mobile
Client] #3b82f6
    gw[API Gateway] #2563eb
}

{Services #1e293b; Core Services
    auth[Auth Service] #7c3aed
    orders[Order Service] #059669
    billing[Billing] #0d9488
}

{Data #312e81; Storage
    database pg[PostgreSQL] #4f46e5
    database redis[Redis Cache] #e11d48
}

client > "HTTPS" gw
gw > "JWT" auth
gw > "gRPC" orders
orders > "charge" billing
(auth, orders) > redis
(orders, billing) > pg
```
<!-- @end -->

### Declarative Layout Hints (`layout { first, before, adjacent, north, south }`)

<!-- @diagrammer id=layout_hints src=tests/test_inputs/layout_hints.txt vis=layered width=640 -->

### Edge Tail, Head & Center Labels (Cardinality)

<!-- @diagrammer id=edge_tail_head vis=layered width=560 -->
```diagrammer
visualizer layered

theme {
    background: transparent
}

Order[Customer Order] #2563eb "1" > "0..*" LineItem[Order Line] #059669; contains
Order "1" > "1" Payment[Payment] #7c3aed; settled by
gw[API Gateway] #334155 "req" > "resp" auth[Auth Service] #d97706; authenticates
```
<!-- @end -->

## 5. UML Class Diagrams & Scoped Namespaces (`{!Class}` & `Class!member`)

Standard UML class boxes with fields, methods, inheritance, and associations:

<!-- @diagrammer id=umlclass src=tests/test_inputs/umlclass.txt vis=layered width=640 -->

Prefixing a group with `!` (`{!Person; Person ...}`) creates a **scoped namespace** so `Person!name` and `Course!name` never collide and can be linked directly member-to-member:

<!-- @diagrammer id=umlclass_scoped src=tests/test_inputs/umlclass_scoped.txt vis=layered width=640 -->

## 6. State Machine

<!-- @diagrammer id=state_machine vis=state width=620 -->
```diagrammer
visualizer state

theme {
    background: transparent
}

idle[Idle] #334155
auth[Authenticating] #2563eb
active[Active
Session] #059669
locked[Locked] #d97706
closed[Closed] #dc2626

idle > "login()" auth
auth > "verified" active
auth > "3x failed" locked
locked > "reset()" idle
active > "timeout" idle
active > "logout()" closed
```
<!-- @end -->

## 7. Swimlane Process

<!-- @diagrammer id=swimlane_process vis=swimlane width=640 -->
```diagrammer
visualizer swimlane

{; Customer
    order[Place Order] > pay[Submit Payment]
}
{; Backend API
    pay > validate[Validate Card] > fulfill[Trigger Fulfillment]
}
{; Warehouse
    fulfill > pack[Pack Box] > ship[Ship Parcel]
}
```
<!-- @end -->

## 8. Tree / Dendrogram

<!-- @diagrammer id=tree_dendrogram src=tests/test_inputs/tree_dendrogram.txt vis=tree width=640 -->

<!-- @diagrammer id=tree_hierarchy vis=tree width=620 -->
```diagrammer
visualizer tree

theme {
    background: transparent
}

root[Diagrammer Core] #2563eb > (
    parser[Pest PEG
Parser] #7c3aed,
    cst[Tier 1
Verbatim CST] #059669,
    engines[Native SVG
Engines] #d97706
)

engines > (layered[Layered DAG], flowchart[Flowchart], pie[Pie / Sunburst], venn[Venn], chord[Chord])
```
<!-- @end -->

## 9. Network Bus & Multi-Homed Enterprise Topology

<!-- @diagrammer id=network_bus src=tests/test_inputs/nwdiag2.txt vis=grid width=640 -->

<!-- @diagrammer id=network_multihome src=tests/test_inputs/network_multihome_enterprise.txt vis=grid width=640 -->

## 10. Force-Directed Physics Network

<!-- @diagrammer id=force_mesh vis=force width=580 -->
```diagrammer
visualizer force

theme {
    background: transparent
}

hub[API Mesh] #2563eb > (svc1[Auth] #7c3aed, svc2[Users] #059669, svc3[Billing] #d97706, svc4[Search] #0ea5e9, svc5[Notify] #ec4899)
svc1 > svc2
svc2 > svc3
svc3 > svc5
svc4 > svc2
```
<!-- @end -->

## 11. Pure Inline Vector SVG Shapes (`define`) vs. Local Images & Custom Operators

Diagrammer supports attaching local `.png` icons (`a/camera.png > b/laptop.png`, see [`tests/test_inputs/state_images.txt`](../tests/test_inputs/state_images.txt)) — **but why carry external raster files when you can embed pure inline `<svg>` shapes directly in your diagram?** Inline SVG stays razor-sharp at any zoom level and ships inside a single portable SVG output.

<!-- @diagrammer id=dynamic_shapes src=tests/test_inputs/dynamic_shapes.txt vis=layered width=620 -->

<!-- @diagrammer id=dynamic_operators src=tests/test_inputs/dynamic_operators.txt vis=layered width=620 -->

## 12. Sankey Flow Diagrams (1 Diagram, 4 Equivalent Data Sources)

All 4 data-binding styles — **Inline Weights**, **Inline CSV**, **Inline JSON + JSONPath**, and **Inline XML + XPath** — project to the exact same Sankey funnel:

<!-- @diagrammer-sankey id=sankey_flow srcs=tests/test_inputs/sankey_weights.txt:1. Inline Numeric Weights,tests/test_inputs/sankey_csv.txt:2. Inline CSV Data Block,tests/test_inputs/sankey_json.txt:3. Inline JSON + JSONPath,tests/test_inputs/sankey_xml.txt:4. Inline XML + XPath width=740 -->

## 13. Donut & Multi-Level Pie / Sunburst (Auto-Remainder)

<!-- @diagrammer id=pie_donut src=tests/test_inputs/pie_donut.txt vis=donut width=540 -->

<!-- @diagrammer id=pie_multilevel src=tests/test_inputs/pie_multilevel.txt vis=multipie width=500 -->

<!-- @diagrammer id=pie_budget src=tests/test_inputs/pie_budget.txt vis=multipie width=540 -->

## 14. Relationship Matrix, RACI & Data-Driven Heatmap

<!-- @diagrammer id=matrix_relationship src=tests/test_inputs/matrix_relationship.txt vis=matrix width=360 -->

<!-- @diagrammer id=matrix_raci src=tests/test_inputs/matrix_raci.txt vis=matrix width=520 -->

<!-- @diagrammer id=matrix_heatmap src=tests/test_inputs/matrix_heatmap.txt vis=heatmap width=560 -->

## 15. 2-Set, 3-Set & 4-Set Venn Diagrams (Zero New Syntax)

<!-- @diagrammer id=venn_4set src=tests/test_inputs/venn_4set.txt vis=venn width=620 -->

<!-- @diagrammer id=venn_3set src=tests/test_inputs/venn_3set.txt vis=venn width=520 -->

<!-- @diagrammer id=venn_proportional src=tests/test_inputs/venn_proportional.txt vis=venn width=520 -->

## 16. Weighted Chord & Grouped Circular Ecosystem (Hierarchical Edge Bundling)

<!-- @diagrammer id=chord_flows src=tests/test_inputs/chord_flows.txt vis=chord width=560 -->

<!-- @diagrammer id=chord_ecosystem src=tests/test_inputs/chord_ecosystem.txt vis=chord width=640 -->
