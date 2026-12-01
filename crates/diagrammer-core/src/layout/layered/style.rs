use super::{escape_xml, LayeredEdge, LayeredNode};

/// Trait defining visual presentation and node/edge styling rules for Layered DAG visualizer subtypes
pub trait LayeredStyler {
    /// Identifier name of the styler
    fn name(&self) -> &'static str;

    /// Renders a single node's vector SVG elements
    fn render_node(&self, node: &LayeredNode, default_node_fill: &str, custom_shapes: Option<&crate::ast::TypeRegistry>, out: &mut String);

    /// Renders an edge's label if present
    fn render_edge_label(&self, edge: &LayeredEdge, out: &mut String);
}

/// Computes a clean anchor point near one end of an edge polyline, offset
/// perpendicular to the stroke so endpoint labels (`tail_label` / `head_label`)
/// stay readable and clear of both the node border and arrowhead.
fn endpoint_label_pos(p_end: (f64, f64), p_next: (f64, f64), max_dist: f64) -> (f64, f64, &'static str) {
    let dx = p_next.0 - p_end.0;
    let dy = p_next.1 - p_end.1;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-3 {
        return (p_end.0, p_end.1 - 9.0, "middle");
    }
    let ux = dx / len;
    let uy = dy / len;
    let dist = (len * 0.32).clamp(10.0, max_dist).min(len * 0.45);
    let bx = p_end.0 + ux * dist;
    let by = p_end.1 + uy * dist;
    if uy.abs() >= ux.abs() {
        (bx + 12.0, by + 4.0, "start")
    } else {
        (bx, by - 9.0, "middle")
    }
}

/// Renders optional `tail_label` (near source) and `head_label` (near target)
/// for a laid-out edge polyline.
pub(crate) fn render_edge_endpoint_labels(edge: &LayeredEdge, out: &mut String) {
    if edge.points.len() < 2 {
        return;
    }
    if let Some(ref tl) = edge.tail_label {
        let p0 = edge.points[0];
        let p1 = edge.points[1..].iter().copied().find(|p| (p.0 - p0.0).hypot(p.1 - p0.1) > 1e-2).unwrap_or(edge.points[1]);
        let (x, y, anchor) = endpoint_label_pos(p0, p1, 22.0);
        out.push_str(&format!(
            r#"    <text x="{:.1}" y="{:.1}" class="dl-edge-label dl-edge-tail-label" style="text-anchor: {};">{}</text>
"#,
            x, y, anchor, escape_xml(tl)
        ));
    }
    if let Some(ref hl) = edge.head_label {
        let last = edge.points.len() - 1;
        let pn = edge.points[last];
        let p_prev = edge.points[..last].iter().rev().copied().find(|p| (p.0 - pn.0).hypot(p.1 - pn.1) > 1e-2).unwrap_or(edge.points[last - 1]);
        let (x, y, anchor) = endpoint_label_pos(pn, p_prev, 26.0);
        out.push_str(&format!(
            r#"    <text x="{:.1}" y="{:.1}" class="dl-edge-label dl-edge-head-label" style="text-anchor: {};">{}</text>
"#,
            x, y, anchor, escape_xml(hl)
        ));
    }
}
