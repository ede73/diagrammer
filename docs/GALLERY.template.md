# Diagrammer Visual Gallery

Every diagram below is **auto-rendered directly by `./diagrammer`** from real Diagrammer source — never screenshots, never out of sync.
Click **Diagrammer Source** under any diagram to see the exact code that produced it.

> Want the full language syntax and EBNF grammar? See the **[Language Reference](LANGUAGE_REFERENCE.md)**.

---

## 1. Layered DAG & Architecture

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

## 2. State Machine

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

## 3. Native Sequence Diagram

<!-- @diagrammer id=native_sequence src=tests/test_inputs/native_sequence.txt vis=native_sequence width=620 -->

## 4. Swimlane Process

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

## 5. Network Bus / Architecture

<!-- @diagrammer id=network_bus src=tests/test_inputs/nwdiag2.txt vis=grid width=640 -->

## 6. Tree / Hierarchy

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

engines > (layered[Layered DAG], state[State], pie[Pie / Sunburst], venn[Venn], chord[Chord])
```
<!-- @end -->

## 7. Force-Directed Physics Network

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

## 8. Poly-Diagramming (Multiple Visualizers in One Graph)

<!-- @diagrammer id=poly_diagram src=tests/test_inputs/poly_1_layered_sequence_tree.txt vis=layered width=640 -->

<!-- @diagrammer id=mars_rover_poly src=tests/test_inputs/mars_rover_poly.txt vis=layered width=640 -->

## 9. Runtime Custom Shapes (`define`) & Custom Operators (`define operator`)

<!-- @diagrammer id=dynamic_shapes src=tests/test_inputs/dynamic_shapes.txt vis=layered width=620 -->

<!-- @diagrammer id=dynamic_operators src=tests/test_inputs/dynamic_operators.txt vis=layered width=620 -->

## 10. UML Class Diagrams & Scoped Inter-Class Routing

<!-- @diagrammer id=umlclass_scoped src=tests/test_inputs/umlclass_scoped.txt vis=layered width=640 -->

## 11. Declarative Layout Hints (`layout { first, before, adjacent, east }`)

<!-- @diagrammer id=layout_hints src=tests/test_inputs/layout_hints.txt vis=layered width=620 -->

## 12. Sequence Control Flow (`if / else / while`)

<!-- @diagrammer id=sequence_control_flow src=tests/test_inputs/sequence_control_flow.txt vis=native_sequence width=640 -->

## 13. Enterprise Multi-Homed Network Bus

<!-- @diagrammer id=network_multihome src=tests/test_inputs/network_multihome_enterprise.txt vis=grid width=640 -->

## 14. Edge Tail, Head & Center Labels (UML / ER Cardinality)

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

## 10. Donut Chart (Inline CSV Data)

<!-- @diagrammer id=pie_donut src=tests/test_inputs/pie_donut.txt vis=donut width=540 -->

## 11. Multi-Level Pie / Sunburst (Auto-Remainder)

<!-- @diagrammer id=pie_multilevel src=tests/test_inputs/pie_multilevel.txt vis=multipie width=500 -->

<!-- @diagrammer id=pie_budget src=tests/test_inputs/pie_budget.txt vis=multipie width=540 -->

## 12. Relationship Matrix (`>` Filled, `.>` Hollow)

<!-- @diagrammer id=matrix_relationship src=tests/test_inputs/matrix_relationship.txt vis=matrix width=360 -->

## 13. RACI Responsibility Matrix

<!-- @diagrammer id=matrix_raci src=tests/test_inputs/matrix_raci.txt vis=matrix width=520 -->

## 14. Data-Driven Heatmap (Inline CSV)

<!-- @diagrammer id=matrix_heatmap src=tests/test_inputs/matrix_heatmap.txt vis=heatmap width=560 -->

## 15. 4-Set Venn Diagram (Zero New Syntax!)

<!-- @diagrammer id=venn_4set src=tests/test_inputs/venn_4set.txt vis=venn width=620 -->

## 16. 3-Set & 2-Set Area-Proportional Venn

<!-- @diagrammer id=venn_3set src=tests/test_inputs/venn_3set.txt vis=venn width=520 -->

<!-- @diagrammer id=venn_proportional src=tests/test_inputs/venn_proportional.txt vis=venn width=520 -->

## 17. Weighted Chord Diagram (Inline CSV)

<!-- @diagrammer id=chord_flows src=tests/test_inputs/chord_flows.txt vis=chord width=560 -->

## 18. Grouped Circular Ecosystem (Hierarchical Edge Bundling)

<!-- @diagrammer id=chord_ecosystem src=tests/test_inputs/chord_ecosystem.txt vis=chord width=640 -->

## 19. Sankey Flow Diagrams (4 Equivalent Data Styles in Browser D3.js)

Sankey renders interactively in the web UI (`./diagrammer serve 8000`) and supports **all 4 data-binding styles** on the exact same funnel:
- **Inline Weights**: [`tests/test_inputs/sankey_weights.txt`](../tests/test_inputs/sankey_weights.txt) (`enter > (ad 700, search 200, linkclick 100)`)
- **Inline CSV**: [`tests/test_inputs/sankey_csv.txt`](../tests/test_inputs/sankey_csv.txt) (`data { csv { ... } map from "from" ... }`)
- **Inline JSON + JSONPath**: [`tests/test_inputs/sankey_json.txt`](../tests/test_inputs/sankey_json.txt) (`data { json { ... } rows $.flows[*] ... }`)
- **Inline XML + XPath**: [`tests/test_inputs/sankey_xml.txt`](../tests/test_inputs/sankey_xml.txt) (`data { xml { ... } rows /flows/flow ... }`)

