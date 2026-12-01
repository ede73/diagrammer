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

## 5. Donut Chart (Inline CSV Data)

<!-- @diagrammer id=pie_donut src=tests/test_inputs/pie_donut.txt vis=donut width=540 -->

## 6. Multi-Level Pie / Sunburst (Auto-Remainder)

<!-- @diagrammer id=pie_budget src=tests/test_inputs/pie_budget.txt vis=multipie width=540 -->

## 7. Relationship Matrix (`>` Filled, `.>` Hollow)

<!-- @diagrammer id=matrix_relationship src=tests/test_inputs/matrix_relationship.txt vis=matrix width=360 -->

## 8. RACI Responsibility Matrix

<!-- @diagrammer id=matrix_raci src=tests/test_inputs/matrix_raci.txt vis=matrix width=520 -->

## 9. Data-Driven Heatmap (Inline CSV)

<!-- @diagrammer id=matrix_heatmap src=tests/test_inputs/matrix_heatmap.txt vis=heatmap width=560 -->

## 10. 4-Set Venn Diagram (Zero New Syntax!)

<!-- @diagrammer id=venn_4set src=tests/test_inputs/venn_4set.txt vis=venn width=620 -->

## 11. 2-Set Area-Proportional Venn

<!-- @diagrammer id=venn_proportional src=tests/test_inputs/venn_proportional.txt vis=venn width=520 -->

## 12. Weighted Chord Diagram (Inline CSV)

<!-- @diagrammer id=chord_flows src=tests/test_inputs/chord_flows.txt vis=chord width=560 -->

## 13. Grouped Circular Ecosystem (Hierarchical Edge Bundling)

<!-- @diagrammer id=chord_ecosystem src=tests/test_inputs/chord_ecosystem.txt vis=chord width=640 -->
