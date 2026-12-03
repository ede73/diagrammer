use crate::ast::{ArrowType, GraphCanvas, GraphObject, LayoutConfig};
use crate::layout::constraints::ResolvedLayoutConstraints;
use std::collections::{HashMap, HashSet};

pub mod default;
pub mod style;
pub mod uml;

pub use default::DefaultStyler;
pub use style::LayeredStyler;
pub use uml::UmlStyler;

#[derive(Debug, Clone, PartialEq)]
pub struct UmlMember {
    pub id: String,
    pub label: String,
}

/// A node positioned on a 2D layer canvas
#[derive(Debug, Clone)]
pub struct LayeredNode {
    pub id: String,
    pub label: String,
    pub shape: String,
    pub style: Option<String>,
    pub image: Option<String>,
    pub width: f64,
    pub height: f64,
    pub x: f64,
    pub y: f64,
    pub layer: usize,
    pub color: Option<String>,
    pub textcolor: Option<String>,
    pub members: Vec<UmlMember>,
    pub embedded_subgraph: Option<crate::layout::poly::EmbeddedSubgraph>,
}

/// An edge routed between layered nodes
#[derive(Debug, Clone)]
pub struct LayeredEdge {
    pub from: String,
    pub to: String,
    pub label: Option<String>,
    pub tail_label: Option<String>,
    pub head_label: Option<String>,
    pub edge_type: String,
    pub color: Option<String>,
    pub textcolor: Option<String>,
    pub points: Vec<(f64, f64)>,
    pub is_inheritance: bool,
    pub left_arrow: ArrowType,
    pub right_arrow: ArrowType,
    pub line_type: String,
    pub is_cross_boundary: bool,
    pub from_member: Option<String>,
    pub to_member: Option<String>,
    pub lcompass: Option<String>,
    pub rcompass: Option<String>,
}

/// A visual cluster container grouping multiple layered nodes
#[derive(Debug, Clone)]
pub struct LayeredGroup {
    pub name: String,
    pub label: String,
    pub color: Option<String>,
    pub textcolor: Option<String>,
    pub member_ids: Vec<String>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The complete laid-out DAG ready for rendering
#[derive(Debug, Clone)]
pub struct LayeredGraph {
    pub nodes: HashMap<String, LayeredNode>,
    pub groups: Vec<LayeredGroup>,
    pub edges: Vec<LayeredEdge>,
    pub width: f64,
    pub height: f64,
    pub direction: String,
    pub background: Option<String>,
    pub default_node_color: Option<String>,
    pub default_edge_color: Option<String>,
    pub type_registry: crate::ast::TypeRegistry,
    pub debug_bounding_boxes: Option<String>,
}

#[derive(Debug, Clone)]
struct RectObstacle {
    id: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl RectObstacle {
    fn intersects_segment(&self, p1: (f64, f64), p2: (f64, f64)) -> bool {
        let pad = 2.0;
        let left = self.x + pad;
        let right = self.x + self.width - pad;
        let top = self.y + pad;
        let bottom = self.y + self.height - pad;

        if left >= right || top >= bottom {
            return false;
        }

        // Horizontal segment
        if (p1.1 - p2.1).abs() < 0.001 {
            let y = p1.1;
            if y > top && y < bottom {
                let min_x = p1.0.min(p2.0);
                let max_x = p1.0.max(p2.0);
                return max_x > left && min_x < right;
            }
            return false;
        }

        // Vertical segment
        if (p1.0 - p2.0).abs() < 0.001 {
            let x = p1.0;
            if x > left && x < right {
                let min_y = p1.1.min(p2.1);
                let max_y = p1.1.max(p2.1);
                return max_y > top && min_y < bottom;
            }
            return false;
        }

        // General segment AABB overlap
        let min_x = p1.0.min(p2.0);
        let max_x = p1.0.max(p2.0);
        let min_y = p1.1.min(p2.1);
        let max_y = p1.1.max(p2.1);

        max_x > left && min_x < right && max_y > top && min_y < bottom
    }
}

fn count_path_collisions(
    points: &[(f64, f64)],
    obstacles: &[RectObstacle],
    source_id: &str,
    target_id: &str,
) -> usize {
    let mut count = 0;
    if points.len() < 2 {
        return 0;
    }
    for i in 0..points.len() - 1 {
        let p1 = points[i];
        let p2 = points[i + 1];
        let is_first = i == 0;
        let is_last = i + 1 == points.len() - 1;

        for obs in obstacles {
            if is_first && obs.id == source_id {
                continue;
            }
            if is_last && obs.id == target_id {
                continue;
            }
            if obs.id == source_id || obs.id == target_id {
                continue;
            }
            if obs.intersects_segment(p1, p2) {
                count += 1;
            }
        }
    }
    count
}

fn simplify_orthogonal_points(pts: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    if pts.len() <= 2 {
        return pts;
    }
    let mut res: Vec<(f64, f64)> = Vec::new();
    res.push(pts[0]);
    for i in 1..pts.len() - 1 {
        let prev = *res.last().unwrap();
        let curr = pts[i];
        let next = pts[i + 1];

        if (curr.0 - prev.0).abs() < 0.1 && (curr.1 - prev.1).abs() < 0.1 {
            continue;
        }

        let collinear_x = (prev.0 - curr.0).abs() < 0.1 && (curr.0 - next.0).abs() < 0.1;
        let collinear_y = (prev.1 - curr.1).abs() < 0.1 && (curr.1 - next.1).abs() < 0.1;
        if !collinear_x && !collinear_y {
            res.push(curr);
        }
    }
    let last = *pts.last().unwrap();
    if let Some(&prev) = res.last() {
        if (last.0 - prev.0).abs() >= 0.1 || (last.1 - prev.1).abs() >= 0.1 {
            res.push(last);
        }
    } else {
        res.push(last);
    }
    res
}

fn create_layered_node_from_obj(
    obj: &GraphObject,
    canvas: &GraphCanvas,
) -> LayeredNode {
    let name = obj.get_name().to_string();
    let label = obj.get_label().unwrap_or(&name).to_string();
    let shape = obj.get_shape().unwrap_or("rounded").to_string();
    let style = obj.get_style().map(|s| s.to_string());
    let image = obj.get_image().map(|s| s.to_string());
    let label_lines: Vec<&str> = label.split('\n').collect();
    let max_line_len = label_lines
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(0);
    let mut w = ((max_line_len as f64) * 8.8 + 36.0).max(84.0);
    let mut h = if label_lines.len() > 1 {
        ((label_lines.len() as f64) * 18.0 + 22.0).max(40.0)
    } else {
        40.0
    };

    if let Some(template) = canvas.type_registry.get_shape(&shape) {
        if let Some(tw) = template.width {
            w = tw;
        }
        if let Some(th) = template.height {
            h = th;
        }
    } else if shape == "circle" || shape == "doublecircle" {
        let sz = w.max(50.0);
        w = sz;
        h = sz;
    } else if shape == "diamond" || shape == "condition" {
        w = (w * 1.15).max(70.0);
        h = 50.0;
    } else if image.is_some() {
        h = 56.0;
        w = w.max(72.0);
    }

    LayeredNode {
        id: name,
        label,
        shape,
        style,
        image,
        width: w,
        height: h,
        x: 0.0,
        y: 0.0,
        layer: 0,
        color: obj.get_color().map(|s| s.to_string()).or_else(|| canvas.defaults.vertexcolor.clone()),
        textcolor: obj.get_textcolor().map(|s| s.to_string()).or_else(|| canvas.defaults.vertextextcolor.clone()),
        members: Vec::new(),
        embedded_subgraph: None,
    }
}

fn is_uml_group(grp: &crate::ast::GraphGroup, canvas: &GraphCanvas) -> bool {
    let visualizer_hint = canvas.visualizer.as_deref().map(|s| s.to_lowercase());
    let is_canvas_uml = matches!(
        visualizer_hint.as_deref(),
        Some("uml") | Some("umlclass") | Some("er")
    );
    if is_canvas_uml {
        return true;
    }
    if grp.is_scoped
        && !grp.objects.iter().any(|o| o.is_edge())
        && !grp.objects.iter().any(|o| matches!(o, GraphObject::Group(_)))
    {
        return true;
    }
    if grp.objects.iter().any(|o| o.get_shape() == Some("uml_class")) {
        return true;
    }
    let has_internal_edges = grp.objects.iter().any(|o| o.is_edge());
    let has_child_groups = grp.objects.iter().any(|o| matches!(o, GraphObject::Group(_)));
    if has_internal_edges || has_child_groups {
        return false;
    }
    if let Some(ref l) = grp.label {
        let l_lower = l.to_lowercase();
        if l_lower.contains("generalization")
            || l_lower.contains("realization")
            || l_lower.contains("composition")
            || l_lower.contains("aggregation")
            || l.contains(':')
        {
            return true;
        }
    }
    let canvas_has_uml_clues = canvas.get_edges().iter().any(|e| {
        e.label.as_ref().map(|l| {
            let ll = l.to_lowercase();
            ll.contains("triangle") || ll.contains("diamond") || ll.contains("extends") || ll.contains("aggregation")
        }).unwrap_or(false)
    });
    if canvas_has_uml_clues && grp.objects.is_empty() {
        return true;
    }
    let vertices: Vec<&GraphObject> = grp.objects.iter().filter(|o| o.is_vertex()).collect();
    if !vertices.is_empty()
        && vertices.iter().any(|v| {
            let lbl = v.get_label().unwrap_or_else(|| v.get_name());
            lbl.starts_with('+')
                || lbl.starts_with('-')
                || lbl.starts_with('#')
                || lbl.starts_with('~')
                || lbl.starts_with('_')
                || lbl.starts_with('/')
                || lbl.contains("()")
                || lbl.contains(':')
        })
    {
        return true;
    }
    false
}

fn collect_cluster_group_vertices(
    grp: &crate::ast::GraphGroup,
    canvas: &GraphCanvas,
    nodes: &mut HashMap<String, LayeredNode>,
    member_ids: &mut Vec<String>,
) {
    for inner in &grp.objects {
        match inner {
            GraphObject::Group(sub) => {
                collect_cluster_group_vertices(sub, canvas, nodes, member_ids);
            }
            _ => {
                if inner.is_vertex() || inner.is_reference() {
                    let name = inner.get_name().to_string();
                    if !member_ids.contains(&name) {
                        member_ids.push(name.clone());
                    }
                    if let Some(existing) = nodes.get_mut(&name) {
                        if let Some(lbl) = inner.get_label() {
                            existing.label = lbl.to_string();
                        }
                        if let Some(c) = inner.get_color() {
                            existing.color = Some(c.to_string());
                        }
                        if let Some(tc) = inner.get_textcolor() {
                            existing.textcolor = Some(tc.to_string());
                        }
                        if let Some(img) = inner.get_image() {
                            existing.image = Some(img.to_string());
                        }
                    } else {
                        nodes.insert(name.clone(), create_layered_node_from_obj(inner, canvas));
                    }
                }
            }
        }
    }
}

impl LayeredGraph {
    /// Builds and calculates coordinates for all nodes and edges in a GraphCanvas
    pub fn build(canvas: &GraphCanvas) -> Self {
        let direction = if crate::ast::is_landscape_direction(canvas.direction.as_deref()) {
            "LR".to_string()
        } else {
            "TD".to_string()
        };

        let mut nodes: HashMap<String, LayeredNode> = HashMap::new();
        let mut groups: Vec<LayeredGroup> = Vec::new();
        let mut edges: Vec<LayeredEdge> = Vec::new();

        // Identify all composite groups (groups with custom visualizers) and encapsulate their members
        let mut composite_member_nodes: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut composite_group_names: std::collections::HashSet<String> = std::collections::HashSet::new();

        fn collect_all_group_names(grp: &crate::ast::GraphGroup, out: &mut std::collections::HashSet<String>) {
            out.insert(grp.name.clone());
            for obj in &grp.objects {
                if let GraphObject::Group(sub) = obj {
                    collect_all_group_names(sub, out);
                }
            }
        }

        fn find_composite_groups(
            objects: &[GraphObject],
            canvas: &GraphCanvas,
            comp_nodes: &mut std::collections::HashSet<String>,
            comp_groups: &mut std::collections::HashSet<String>,
        ) {
            for obj in objects {
                if let GraphObject::Group(grp) = obj {
                    if grp.visualizer.is_some() {
                        comp_groups.insert(grp.name.clone());
                        collect_all_group_names(grp, comp_groups);
                        comp_nodes.extend(crate::layout::poly::collect_group_member_names(grp, canvas));
                    }
                    find_composite_groups(&grp.objects, canvas, comp_nodes, comp_groups);
                }
            }
        }

        find_composite_groups(&canvas.objects, canvas, &mut composite_member_nodes, &mut composite_group_names);

        // 1. Extract nodes and groups
        for obj in canvas.get_objects(false) {
            match obj {
                GraphObject::Group(grp) => {
                    if is_uml_group(grp, canvas) {
                        let mut members = Vec::new();
                        for inner in &grp.objects {
                            if inner.is_vertex() {
                                let id = inner.get_name().to_string();
                                let short_name = if let Some(pos) = id.rfind('!') {
                                    &id[pos + 1..]
                                } else {
                                    &id
                                };
                                let raw_lbl = inner.get_label().map(|s| s.to_string()).unwrap_or_else(|| short_name.to_string());
                                let display_lbl = if (raw_lbl.starts_with('+') || raw_lbl.starts_with('-') || raw_lbl.starts_with('#'))
                                    && !raw_lbl.contains(':')
                                    && !raw_lbl.contains('(')
                                {
                                    format!("{} {}: {}", &raw_lbl[..1], short_name, &raw_lbl[1..])
                                } else {
                                    raw_lbl
                                };
                                members.push(UmlMember {
                                    id,
                                    label: display_lbl,
                                });
                            }
                        }
                        let label = grp.label.clone().unwrap_or_else(|| grp.name.clone());
                        let max_member_len = members.iter().map(|m| m.label.len()).max().unwrap_or(0);
                        let title_len = label.len();
                        let max_len = max_member_len.max(title_len);

                        let w = ((max_len as f64) * 8.5 + 44.0).max(140.0);
                        let h = if members.is_empty() {
                            44.0
                        } else {
                            36.0 + (members.len() as f64) * 22.0 + 8.0
                        };

                        nodes.insert(
                            grp.name.clone(),
                            LayeredNode {
                                id: grp.name.clone(),
                                label,
                                shape: "uml_class".to_string(),
                                style: None,
                                image: None,
                                width: w,
                                height: h,
                                x: 0.0,
                                y: 0.0,
                                layer: 0,
                                color: grp.color.clone().or_else(|| canvas.defaults.vertexcolor.clone()),
                                textcolor: grp.textcolor.clone().or_else(|| canvas.defaults.vertextextcolor.clone()),
                                members,
                                embedded_subgraph: None,
                            },
                        );
                    } else if grp.visualizer.is_some() {
                        // Poly-archetype: Embedded Subgraph!
                        let label = grp.label.clone().unwrap_or_else(|| grp.name.clone());
                        if let Some(sub) = crate::layout::poly::render_subgraph(canvas, grp) {
                            let w = sub.width + 48.0;
                            let h = sub.height + 60.0;
                            nodes.insert(
                                grp.name.clone(),
                                LayeredNode {
                                    id: grp.name.clone(),
                                    label,
                                    shape: "poly_composite".to_string(),
                                    style: None,
                                    image: None,
                                    width: w,
                                    height: h,
                                    x: 0.0,
                                    y: 0.0,
                                    layer: 0,
                                    color: grp.color.clone().or_else(|| canvas.defaults.vertexcolor.clone()),
                                    textcolor: grp.textcolor.clone().or_else(|| canvas.defaults.vertextextcolor.clone()),
                                    members: Vec::new(),
                                    embedded_subgraph: Some(sub),
                                },
                            );
                        } else {
                            let mut member_ids = Vec::new();
                            collect_cluster_group_vertices(grp, canvas, &mut nodes, &mut member_ids);
                            if !grp.is_inner_graph {
                                let label = grp.label.clone().unwrap_or_else(|| grp.name.clone());
                                groups.push(LayeredGroup {
                                    name: grp.name.clone(),
                                    label,
                                    color: grp.color.clone(),
                                    textcolor: grp.textcolor.clone(),
                                    member_ids,
                                    x: 0.0,
                                    y: 0.0,
                                    width: 0.0,
                                    height: 0.0,
                                });
                            }
                        }
                    } else {
                        // Cluster group container: extract members and register group
                        // (Skip anonymous parenthesized lists like `a > (b, c, d)` where is_inner_graph == true)
                        let mut member_ids = Vec::new();
                        collect_cluster_group_vertices(grp, canvas, &mut nodes, &mut member_ids);
                        if !grp.is_inner_graph {
                            let label = grp.label.clone().unwrap_or_else(|| grp.name.clone());
                            groups.push(LayeredGroup {
                                name: grp.name.clone(),
                                label,
                                color: grp.color.clone(),
                                textcolor: grp.textcolor.clone(),
                                member_ids,
                                x: 0.0,
                                y: 0.0,
                                width: 0.0,
                                height: 0.0,
                            });
                        }
                    }
                }
                _ => {
                    if obj.is_vertex() {
                        let name = obj.get_name().to_string();
                        // Encapsulation: Do not register vertices that belong to an embedded composite subgraph
                        if composite_member_nodes.contains(&name) {
                            continue;
                        }
                        if let Some(existing) = nodes.get_mut(&name) {
                            if let Some(lbl) = obj.get_label() {
                                existing.label = lbl.to_string();
                            }
                            if let Some(c) = obj.get_color() {
                                existing.color = Some(c.to_string());
                            }
                            if let Some(tc) = obj.get_textcolor() {
                                existing.textcolor = Some(tc.to_string());
                            }
                            if let Some(img) = obj.get_image() {
                                existing.image = Some(img.to_string());
                            }
                        } else {
                            nodes.insert(name.clone(), create_layered_node_from_obj(obj, canvas));
                        }
                    }
                }
            }
        }

        let mut group_members_map: HashMap<String, String> = HashMap::new();
        for grp in &groups {
            if let Some(first_member) = grp.member_ids.first() {
                group_members_map.insert(grp.name.clone(), first_member.clone());
            }
        }

        let mut member_to_class_map: HashMap<String, String> = HashMap::new();
        for node in nodes.values() {
            for member in &node.members {
                member_to_class_map.insert(member.id.clone(), node.id.clone());
            }
        }

        // Ensure all edge endpoints exist as nodes (resolving group names to their first member if needed)
        for edge in canvas.get_edges() {
            // Ignore inner edges encapsulated within an embedded composite subgraph
            if edge.parent.as_ref().map_or(false, |p| composite_group_names.contains(p)) {
                continue;
            }
            if composite_member_nodes.contains(&edge.left) || composite_member_nodes.contains(&edge.right) {
                continue;
            }

            let left_target = if let Some(parent) = member_to_class_map.get(&edge.left) {
                parent
            } else if !nodes.contains_key(&edge.left) && group_members_map.contains_key(&edge.left) {
                &group_members_map[&edge.left]
            } else {
                &edge.left
            };
            let right_target = if let Some(parent) = member_to_class_map.get(&edge.right) {
                parent
            } else if !nodes.contains_key(&edge.right) && group_members_map.contains_key(&edge.right) {
                &group_members_map[&edge.right]
            } else {
                &edge.right
            };

            for endpoint in [left_target, right_target] {
                if !nodes.contains_key(endpoint) && !composite_member_nodes.contains(endpoint) {
                    let w = ((endpoint.len() as f64) * 8.8 + 36.0).max(84.0);
                    nodes.insert(
                        endpoint.clone(),
                        LayeredNode {
                            id: endpoint.clone(),
                            label: endpoint.clone(),
                            shape: "rounded".to_string(),
                            style: None,
                            image: None,
                            width: w,
                            height: 40.0,
                            x: 0.0,
                            y: 0.0,
                            layer: 0,
                            color: canvas.defaults.vertexcolor.clone(),
                            textcolor: canvas.defaults.vertextextcolor.clone(),
                            members: Vec::new(),
                            embedded_subgraph: None,
                        },
                    );
                }
            }
        }

        // 2. Extract edges and identify inheritance relationships
        let raw_edges = canvas.get_edges();
        for edge in &raw_edges {
            // Skip inner edges of composite subgraphs
            if edge.parent.as_ref().map_or(false, |p| composite_group_names.contains(p)) {
                continue;
            }
            if composite_member_nodes.contains(&edge.left) || composite_member_nodes.contains(&edge.right) {
                continue;
            }
            let (left_target, from_member) = if let Some(parent) = member_to_class_map.get(&edge.left) {
                (parent.clone(), Some(edge.left.clone()))
            } else if !nodes.contains_key(&edge.left) && group_members_map.contains_key(&edge.left) {
                (group_members_map[&edge.left].clone(), None)
            } else {
                (edge.left.clone(), None)
            };
            let (right_target, to_member) = if let Some(parent) = member_to_class_map.get(&edge.right) {
                (parent.clone(), Some(edge.right.clone()))
            } else if !nodes.contains_key(&edge.right) && group_members_map.contains_key(&edge.right) {
                (group_members_map[&edge.right].clone(), None)
            } else {
                (edge.right.clone(), None)
            };

            // Deduplicate identical edges
            let is_duplicate = edges.iter().any(|e| {
                e.from == left_target
                    && e.to == right_target
                    && e.from_member == from_member
                    && e.to_member == to_member
                    && e.label == edge.label
                    && e.tail_label == edge.tail_label
                    && e.head_label == edge.head_label
                    && e.edge_type == edge.edge_type
                    && e.line_type == edge.line_type()
            });
            if is_duplicate {
                continue;
            }

            let is_inh = edge.edge_type.contains('<') || edge.edge_type.contains('>');
            edges.push(LayeredEdge {
                from: left_target,
                to: right_target,
                label: edge.label.clone(),
                tail_label: edge.tail_label.clone(),
                head_label: edge.head_label.clone(),
                edge_type: edge.edge_type.clone(),
                color: edge.color.clone().or_else(|| canvas.defaults.edgecolor.clone()),
                textcolor: edge.textcolor.clone().or_else(|| canvas.defaults.edgetextcolor.clone()),
                points: Vec::new(),
                is_inheritance: is_inh,
                left_arrow: edge.left_arrow_type(),
                right_arrow: edge.right_arrow_type(),
                line_type: edge.line_type().to_string(),
                is_cross_boundary: false,
                from_member,
                to_member,
                lcompass: edge.lcompass.clone(),
                rcompass: edge.rcompass.clone(),
            });
        }

        // 3. Phase 1: Topological Layer Assignment (Longest Path Leveling)
        let mut in_degrees: HashMap<String, usize> = HashMap::new();
        let mut adj: HashMap<String, Vec<String>> = HashMap::new();
        for id in nodes.keys() {
            in_degrees.insert(id.clone(), 0);
            adj.insert(id.clone(), Vec::new());
        }

        for e in &edges {
            if nodes.contains_key(&e.from) && nodes.contains_key(&e.to) && e.from != e.to {
                adj.entry(e.from.clone()).or_default().push(e.to.clone());
                *in_degrees.entry(e.to.clone()).or_default() += 1;
            }
        }

        // Find roots (in-degree == 0)
        let mut roots: Vec<String> = nodes
            .keys()
            .filter(|id| in_degrees.get(*id).copied().unwrap_or(0) == 0)
            .cloned()
            .collect();
        roots.sort();

        // If cycles exist or no root found, pick the first lexicographical node as root
        if roots.is_empty() && !nodes.is_empty() {
            let mut all_ids: Vec<String> = nodes.keys().cloned().collect();
            all_ids.sort();
            roots.push(all_ids[0].clone());
        }

        // Longest path leveling using Bellman-Ford / BFS traversal with cycle protection
        let mut layers_map: HashMap<String, usize> = HashMap::new();
        for r in &roots {
            layers_map.insert(r.clone(), 0);
        }

        let max_iterations = nodes.len().max(1);
        for _ in 0..max_iterations {
            let mut changed = false;
            for e in &edges {
                if let Some(&u_layer) = layers_map.get(&e.from) {
                    let v_layer = layers_map.get(&e.to).copied().unwrap_or(0);
                    if u_layer + 1 > v_layer {
                        layers_map.insert(e.to.clone(), u_layer + 1);
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }

        // Assign default layer 0 to any unreached disconnected node
        for id in nodes.keys() {
            layers_map.entry(id.clone()).or_insert(0);
        }

        // 3b. Resolve & apply declarative layout constraints (root + non-recursive group-scoped)
        let is_lr = direction == "LR";

        // Map cluster group names -> their concrete member IDs in `nodes`
        let cluster_member_map: HashMap<String, Vec<String>> = groups
            .iter()
            .map(|g| {
                let present: Vec<String> = g
                    .member_ids
                    .iter()
                    .filter(|id| nodes.contains_key(*id))
                    .cloned()
                    .collect();
                (g.name.clone(), present)
            })
            .collect();

        let all_cluster_member_ids: HashSet<String> = cluster_member_map
            .values()
            .flat_map(|v| v.iter().cloned())
            .collect();

        // Direct root members = root-level nodes (not inside a cluster) + top-level group names
        let mut root_local_members: HashSet<String> = nodes
            .keys()
            .filter(|id| !all_cluster_member_ids.contains(*id))
            .cloned()
            .collect();
        for obj in &canvas.objects {
            if let GraphObject::Group(grp) = obj {
                if !grp.name.is_empty()
                    && (nodes.contains_key(&grp.name) || cluster_member_map.contains_key(&grp.name))
                {
                    root_local_members.insert(grp.name.clone());
                }
            }
        }

        let expand_one = |id: &str| -> Vec<String> {
            if nodes.contains_key(id) {
                vec![id.to_string()]
            } else if let Some(members) = cluster_member_map.get(id) {
                members.clone()
            } else {
                Vec::new()
            }
        };

        let expand_list = |ids: &[String]| -> Vec<String> {
            let mut out = Vec::new();
            for id in ids {
                for expanded in expand_one(id) {
                    if !out.contains(&expanded) {
                        out.push(expanded);
                    }
                }
            }
            out
        };

        let raw_root_constraints =
            ResolvedLayoutConstraints::resolve(canvas.layout.as_ref(), &root_local_members, is_lr);
        let root_constraints = if raw_root_constraints.is_empty() {
            raw_root_constraints
        } else {
            let mut expanded = ResolvedLayoutConstraints::default();
            for (u, v) in &raw_root_constraints.flow_edges {
                let expanded_u = expand_one(u);
                let expanded_v = expand_one(v);
                for eu in &expanded_u {
                    for ev in &expanded_v {
                        if eu != ev {
                            expanded.flow_edges.push((eu.clone(), ev.clone()));
                        }
                    }
                }
            }
            expanded.first_nodes = expand_list(&raw_root_constraints.first_nodes);
            expanded.last_nodes = expand_list(&raw_root_constraints.last_nodes);
            expanded.lateral_start_nodes = expand_list(&raw_root_constraints.lateral_start_nodes);
            expanded.lateral_end_nodes = expand_list(&raw_root_constraints.lateral_end_nodes);
            for grp in &raw_root_constraints.aligned_groups {
                let ex = expand_list(grp);
                if ex.len() >= 2 {
                    expanded.aligned_groups.push(ex);
                }
            }
            for chain in &raw_root_constraints.adjacent_chains {
                let ex = expand_list(chain);
                if ex.len() >= 2 {
                    expanded.adjacent_chains.push(ex);
                }
            }
            for grp in &raw_root_constraints.together_groups {
                let ex = expand_list(grp);
                if ex.len() >= 2 {
                    expanded.together_groups.push(ex);
                }
            }
            expanded
        };

        // Collect non-recursive group-scoped layouts for non-composite groups
        fn collect_group_layouts<'a>(
            objects: &'a [GraphObject],
            nodes: &HashMap<String, LayeredNode>,
            composite_group_names: &HashSet<String>,
            out: &mut Vec<(HashSet<String>, &'a LayoutConfig)>,
        ) {
            for obj in objects {
                if let GraphObject::Group(grp) = obj {
                    if composite_group_names.contains(&grp.name) {
                        continue;
                    }
                    if let Some(ref grp_layout) = grp.layout {
                        let mut direct_members = HashSet::new();
                        for child in &grp.objects {
                            match child {
                                GraphObject::Vertex(v) if nodes.contains_key(&v.name) => {
                                    direct_members.insert(v.name.clone());
                                }
                                GraphObject::VertexRef { vertex } if nodes.contains_key(&vertex.name) => {
                                    direct_members.insert(vertex.name.clone());
                                }
                                GraphObject::Group(sub_g) if nodes.contains_key(&sub_g.name) => {
                                    direct_members.insert(sub_g.name.clone());
                                }
                                _ => {}
                            }
                        }
                        if !direct_members.is_empty() {
                            out.push((direct_members, grp_layout));
                        }
                    }
                    collect_group_layouts(&grp.objects, nodes, composite_group_names, out);
                }
            }
        }

        let mut group_layout_entries: Vec<(HashSet<String>, &LayoutConfig)> = Vec::new();
        collect_group_layouts(&canvas.objects, &nodes, &composite_group_names, &mut group_layout_entries);

        let group_resolved_constraints: Vec<(HashSet<String>, ResolvedLayoutConstraints)> = group_layout_entries
            .into_iter()
            .map(|(local_set, cfg)| {
                let resolved = ResolvedLayoutConstraints::resolve(Some(cfg), &local_set, is_lr);
                (local_set, resolved)
            })
            .filter(|(_, r)| !r.is_empty())
            .collect();

        // Apply root rank constraints
        if !root_constraints.is_empty() {
            let mut all_ids: Vec<String> = nodes.keys().cloned().collect();
            all_ids.sort();
            root_constraints.apply_to_ranks(&all_ids, &mut layers_map);
        }

        // Apply group-scoped rank constraints (preserving group's base rank in outer canvas)
        for (local_set, grp_resolved) in &group_resolved_constraints {
            let mut member_ids: Vec<String> = local_set.iter().cloned().collect();
            member_ids.sort();
            let base_rank = member_ids
                .iter()
                .filter_map(|id| layers_map.get(id).copied())
                .min()
                .unwrap_or(0);
            let mut sub_ranks: HashMap<String, usize> = member_ids
                .iter()
                .map(|id| {
                    let r = layers_map.get(id).copied().unwrap_or(base_rank);
                    (id.clone(), r.saturating_sub(base_rank))
                })
                .collect();
            grp_resolved.apply_to_ranks(&member_ids, &mut sub_ranks);
            for (id, r) in sub_ranks {
                layers_map.insert(id, base_rank + r);
            }
        }

        for (id, layer) in &layers_map {
            if let Some(node) = nodes.get_mut(id) {
                node.layer = *layer;
            }
        }

        // 4. Phase 2: Crossing Reduction & Ordering within Layers (Barycenter heuristic)
        let max_layer = layers_map.values().copied().max().unwrap_or(0);
        let mut layers: Vec<Vec<String>> = vec![Vec::new(); max_layer + 1];
        for (id, &layer) in &layers_map {
            layers[layer].push(id.clone());
        }

        // Sort initial roots lexicographically
        layers[0].sort();

        // Downward barycenter sweep
        for l in 1..=max_layer {
            let pos_in_prev: HashMap<String, f64> = layers[l - 1]
                .iter()
                .enumerate()
                .map(|(i, id)| (id.clone(), i as f64))
                .collect();

            layers[l].sort_by(|a, b| {
                let a_parents: Vec<f64> = edges
                    .iter()
                    .filter(|e| e.to == *a && pos_in_prev.contains_key(&e.from))
                    .map(|e| pos_in_prev[&e.from])
                    .collect();
                let b_parents: Vec<f64> = edges
                    .iter()
                    .filter(|e| e.to == *b && pos_in_prev.contains_key(&e.from))
                    .map(|e| pos_in_prev[&e.from])
                    .collect();

                let a_bary: f64 = if a_parents.is_empty() {
                    0.0
                } else {
                    a_parents.iter().sum::<f64>() / (a_parents.len() as f64)
                };
                let b_bary: f64 = if b_parents.is_empty() {
                    0.0
                } else {
                    b_parents.iter().sum::<f64>() / (b_parents.len() as f64)
                };

                a_bary.partial_cmp(&b_bary).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.cmp(b))
            });
        }

        // Apply lateral ordering constraints (root + group-scoped in-place subsets)
        for layer in &mut layers {
            if !root_constraints.is_empty() {
                root_constraints.apply_to_layer_order(layer);
            }
            for (local_set, grp_resolved) in &group_resolved_constraints {
                let slots: Vec<usize> = layer
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, id)| if local_set.contains(id) { Some(idx) } else { None })
                    .collect();
                if slots.len() >= 2 {
                    let mut sub_layer: Vec<String> = slots.iter().map(|&idx| layer[idx].clone()).collect();
                    grp_resolved.apply_to_layer_order(&mut sub_layer);
                    for (slot_idx, node_id) in slots.into_iter().zip(sub_layer.into_iter()) {
                        layer[slot_idx] = node_id;
                    }
                }
            }
        }

        // 5. Phase 3: Coordinate Assignment (X, Y)
        let node_sep = canvas
            .layout
            .as_ref()
            .and_then(|l| l.nodesep.as_deref())
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(36.0);
        let rank_sep = canvas
            .layout
            .as_ref()
            .and_then(|l| l.ranksep.as_deref())
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(60.0);
        let margin_val = canvas
            .layout
            .as_ref()
            .and_then(|l| l.margin.as_deref())
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(40.0);
        let margin_x = margin_val;
        let margin_y = margin_val;

        let lat_start_set: HashSet<&String> = root_constraints.lateral_start_nodes.iter().collect();
        let lat_end_set: HashSet<&String> = root_constraints.lateral_end_nodes.iter().collect();

        if !is_lr {
            // TD (Top-Down) Placement
            let mut curr_y = margin_y;
            let mut max_layer_width = 0.0_f64;
            let mut max_single_w = 0.0_f64;

            for layer in &layers {
                let layer_nodes: Vec<&LayeredNode> = layer.iter().map(|id| &nodes[id]).collect();
                for n in &layer_nodes {
                    if n.width > max_single_w {
                        max_single_w = n.width;
                    }
                }
                let layer_w: f64 = layer_nodes.iter().map(|n| n.width).sum::<f64>()
                    + ((layer_nodes.len().saturating_sub(1)) as f64) * node_sep;
                if layer_w > max_layer_width {
                    max_layer_width = layer_w;
                }
            }

            // Ensure wall-pinned nodes (west/east) have visible room even in narrow single-column chains
            if !lat_start_set.is_empty() || !lat_end_set.is_empty() {
                max_layer_width = max_layer_width.max(max_single_w * 2.0 + node_sep);
            }

            for layer in &layers {
                let layer_nodes: Vec<&LayeredNode> = layer.iter().map(|id| &nodes[id]).collect();
                let layer_w: f64 = layer_nodes.iter().map(|n| n.width).sum::<f64>()
                    + ((layer_nodes.len().saturating_sub(1)) as f64) * node_sep;
                let max_h: f64 = layer_nodes.iter().map(|n| n.height).fold(0.0, f64::max);

                let has_start = layer.iter().any(|id| lat_start_set.contains(id));
                let has_end = layer.iter().any(|id| lat_end_set.contains(id));

                if has_start && has_end && layer_w < max_layer_width {
                    let start_ids: Vec<&String> = layer.iter().filter(|id| lat_start_set.contains(*id)).collect();
                    let end_ids: Vec<&String> = layer.iter().filter(|id| lat_end_set.contains(*id)).collect();
                    let mid_ids: Vec<&String> = layer
                        .iter()
                        .filter(|id| !lat_start_set.contains(*id) && !lat_end_set.contains(*id))
                        .collect();

                    let mut sx = margin_x;
                    for id in &start_ids {
                        if let Some(node) = nodes.get_mut(*id) {
                            node.x = sx;
                            node.y = curr_y;
                            sx += node.width + node_sep;
                        }
                    }

                    let end_w: f64 = end_ids.iter().map(|id| nodes[*id].width).sum::<f64>()
                        + ((end_ids.len().saturating_sub(1)) as f64) * node_sep;
                    let end_start_x = margin_x + (max_layer_width - end_w).max(0.0);
                    let mut ex = end_start_x;
                    for id in &end_ids {
                        if let Some(node) = nodes.get_mut(*id) {
                            node.x = ex;
                            node.y = curr_y;
                            ex += node.width + node_sep;
                        }
                    }

                    if !mid_ids.is_empty() {
                        let mid_w: f64 = mid_ids.iter().map(|id| nodes[*id].width).sum::<f64>()
                            + ((mid_ids.len().saturating_sub(1)) as f64) * node_sep;
                        let avail_start = sx;
                        let avail_end = (end_start_x - node_sep).max(avail_start);
                        let mut mx = avail_start + ((avail_end - avail_start - mid_w).max(0.0)) / 2.0;
                        for id in &mid_ids {
                            if let Some(node) = nodes.get_mut(*id) {
                                node.x = mx;
                                node.y = curr_y;
                                mx += node.width + node_sep;
                            }
                        }
                    }
                } else {
                    let start_x = if has_end && !has_start {
                        margin_x + (max_layer_width - layer_w).max(0.0)
                    } else if has_start && !has_end {
                        margin_x
                    } else {
                        margin_x + (max_layer_width - layer_w) / 2.0
                    };

                    let mut curr_x = start_x;
                    for id in layer {
                        if let Some(node) = nodes.get_mut(id) {
                            node.x = curr_x;
                            node.y = curr_y;
                            curr_x += node.width + node_sep;
                        }
                    }
                }
                curr_y += max_h + rank_sep;
            }
        } else {
            // LR (Left-to-Right) Placement
            let mut curr_x = margin_x;
            let mut max_layer_height = 0.0_f64;
            let mut max_single_h = 0.0_f64;

            for layer in &layers {
                let layer_nodes: Vec<&LayeredNode> = layer.iter().map(|id| &nodes[id]).collect();
                for n in &layer_nodes {
                    if n.height > max_single_h {
                        max_single_h = n.height;
                    }
                }
                let layer_h: f64 = layer_nodes.iter().map(|n| n.height).sum::<f64>()
                    + ((layer_nodes.len().saturating_sub(1)) as f64) * node_sep;
                if layer_h > max_layer_height {
                    max_layer_height = layer_h;
                }
            }

            // Ensure wall-pinned nodes (north/south) have visible room even in single-row chains
            if !lat_start_set.is_empty() || !lat_end_set.is_empty() {
                max_layer_height = max_layer_height.max(max_single_h * 2.0 + node_sep);
            }

            for layer in &layers {
                let layer_nodes: Vec<&LayeredNode> = layer.iter().map(|id| &nodes[id]).collect();
                let layer_h: f64 = layer_nodes.iter().map(|n| n.height).sum::<f64>()
                    + ((layer_nodes.len().saturating_sub(1)) as f64) * node_sep;
                let max_w: f64 = layer_nodes.iter().map(|n| n.width).fold(0.0, f64::max);

                let has_start = layer.iter().any(|id| lat_start_set.contains(id));
                let has_end = layer.iter().any(|id| lat_end_set.contains(id));

                if has_start && has_end && layer_h < max_layer_height {
                    let start_ids: Vec<&String> = layer.iter().filter(|id| lat_start_set.contains(*id)).collect();
                    let end_ids: Vec<&String> = layer.iter().filter(|id| lat_end_set.contains(*id)).collect();
                    let mid_ids: Vec<&String> = layer
                        .iter()
                        .filter(|id| !lat_start_set.contains(*id) && !lat_end_set.contains(*id))
                        .collect();

                    let mut sy = margin_y;
                    for id in &start_ids {
                        if let Some(node) = nodes.get_mut(*id) {
                            node.x = curr_x;
                            node.y = sy;
                            sy += node.height + node_sep;
                        }
                    }

                    let end_h: f64 = end_ids.iter().map(|id| nodes[*id].height).sum::<f64>()
                        + ((end_ids.len().saturating_sub(1)) as f64) * node_sep;
                    let end_start_y = margin_y + (max_layer_height - end_h).max(0.0);
                    let mut ey = end_start_y;
                    for id in &end_ids {
                        if let Some(node) = nodes.get_mut(*id) {
                            node.x = curr_x;
                            node.y = ey;
                            ey += node.height + node_sep;
                        }
                    }

                    if !mid_ids.is_empty() {
                        let mid_h: f64 = mid_ids.iter().map(|id| nodes[*id].height).sum::<f64>()
                            + ((mid_ids.len().saturating_sub(1)) as f64) * node_sep;
                        let avail_start = sy;
                        let avail_end = (end_start_y - node_sep).max(avail_start);
                        let mut my = avail_start + ((avail_end - avail_start - mid_h).max(0.0)) / 2.0;
                        for id in &mid_ids {
                            if let Some(node) = nodes.get_mut(*id) {
                                node.x = curr_x;
                                node.y = my;
                                my += node.height + node_sep;
                            }
                        }
                    }
                } else {
                    let start_y = if has_end && !has_start {
                        margin_y + (max_layer_height - layer_h).max(0.0)
                    } else if has_start && !has_end {
                        margin_y
                    } else {
                        margin_y + (max_layer_height - layer_h) / 2.0
                    };

                    let mut curr_y = start_y;
                    for id in layer {
                        if let Some(node) = nodes.get_mut(id) {
                            node.x = curr_x;
                            node.y = curr_y;
                            curr_y += node.height + node_sep;
                        }
                    }
                }
                curr_x += max_w + rank_sep;
            }
        }

        // 6. Phase 4: Edge Routing with Port Distribution and Multi-Track Channel Assignment
        let mut exit_ports: HashMap<usize, (f64, f64)> = HashMap::new();
        let mut entry_ports: HashMap<usize, (f64, f64)> = HashMap::new();

        // 6a. Compute source exit ports per node
        let mut node_out_edges: HashMap<String, Vec<usize>> = HashMap::new();
        for (idx, e) in edges.iter().enumerate() {
            node_out_edges.entry(e.from.clone()).or_default().push(idx);
        }
        for (u_id, mut out_idxs) in node_out_edges {
            if let Some(u) = nodes.get(&u_id) {
                // Sort outgoing edges by target node's coordinate to prevent line crossings
                out_idxs.sort_by(|&a, &b| {
                    let to_a_x = nodes.get(&edges[a].to).map(|v| if !is_lr { v.x } else { v.y }).unwrap_or(0.0);
                    let to_b_x = nodes.get(&edges[b].to).map(|v| if !is_lr { v.x } else { v.y }).unwrap_or(0.0);
                    to_a_x.partial_cmp(&to_b_x).unwrap_or(std::cmp::Ordering::Equal)
                });
                let count = out_idxs.len();
                for (i, &edge_idx) in out_idxs.iter().enumerate() {
                    let edge = &edges[edge_idx];
                    let custom_u_port = |dir: &str| {
                        canvas
                            .type_registry
                            .get_shape(&u.shape)
                            .and_then(|t| t.resolve_port(dir, u.x, u.y, u.width, u.height))
                    };
                    let exit = if let Some(ref m_id) = edge.from_member {
                        if let Some((idx, _member)) = u.members.iter().enumerate().find(|(_, m)| &m.id == m_id) {
                            let member_y = u.y + 32.0 + 11.0 + (idx as f64) * 22.0;
                            (u.x + u.width, member_y)
                        } else {
                            (u.x + u.width, u.y + u.height / 2.0)
                        }
                    } else if let Some(ref comp) = edge.lcompass {
                        let c = comp.trim_start_matches(':').to_lowercase();
                        custom_u_port(&c).unwrap_or_else(|| match c.as_str() {
                            "n" => (u.x + u.width / 2.0, u.y),
                            "ne" => (u.x + u.width, u.y),
                            "e" => (u.x + u.width, u.y + u.height / 2.0),
                            "se" => (u.x + u.width, u.y + u.height),
                            "s" => (u.x + u.width / 2.0, u.y + u.height),
                            "sw" => (u.x, u.y + u.height),
                            "w" => (u.x, u.y + u.height / 2.0),
                            "nw" => (u.x, u.y),
                            _ => (u.x + u.width / 2.0, u.y + u.height),
                        })
                    } else if let Some(v) = nodes.get(&edge.to).filter(|v| v.layer == u.layer) {
                        // Same-rank edge: exit directly toward facing side
                        if !is_lr {
                            if u.x <= v.x {
                                custom_u_port("e").unwrap_or((u.x + u.width, u.y + u.height / 2.0))
                            } else {
                                custom_u_port("w").unwrap_or((u.x, u.y + u.height / 2.0))
                            }
                        } else if u.y <= v.y {
                            custom_u_port("s").unwrap_or((u.x + u.width / 2.0, u.y + u.height))
                        } else {
                            custom_u_port("n").unwrap_or((u.x + u.width / 2.0, u.y))
                        }
                    } else if let Some(v) = nodes.get(&edge.to).filter(|v| v.layer < u.layer) {
                        // Backward / upward edge: exit from NORTH (TD) or WEST (LR) facing target
                        let _ = v;
                        let frac = (i as f64 + 1.0) / (count as f64 + 1.0);
                        if !is_lr {
                            custom_u_port("n").unwrap_or((u.x + u.width * frac, u.y))
                        } else {
                            custom_u_port("w").unwrap_or((u.x, u.y + u.height * frac))
                        }
                    } else if !is_lr {
                        let frac = (i as f64 + 1.0) / (count as f64 + 1.0);
                        custom_u_port("s").unwrap_or((u.x + u.width * frac, u.y + u.height))
                    } else {
                        let frac = (i as f64 + 1.0) / (count as f64 + 1.0);
                        custom_u_port("e").unwrap_or((u.x + u.width, u.y + u.height * frac))
                    };
                    exit_ports.insert(edge_idx, exit);
                }
            }
        }

        // 6b. Compute target entry ports per node
        let mut node_in_edges: HashMap<String, Vec<usize>> = HashMap::new();
        for (idx, e) in edges.iter().enumerate() {
            node_in_edges.entry(e.to.clone()).or_default().push(idx);
        }
        for (v_id, mut in_idxs) in node_in_edges {
            if let Some(v) = nodes.get(&v_id) {
                // Sort incoming edges by source node's coordinate to prevent line crossings
                in_idxs.sort_by(|&a, &b| {
                    let from_a_x = nodes.get(&edges[a].from).map(|u| if !is_lr { u.x } else { u.y }).unwrap_or(0.0);
                    let from_b_x = nodes.get(&edges[b].from).map(|u| if !is_lr { u.x } else { u.y }).unwrap_or(0.0);
                    from_a_x.partial_cmp(&from_b_x).unwrap_or(std::cmp::Ordering::Equal)
                });
                let count = in_idxs.len();
                for (j, &edge_idx) in in_idxs.iter().enumerate() {
                    let edge = &edges[edge_idx];
                    let custom_v_port = |dir: &str| {
                        canvas
                            .type_registry
                            .get_shape(&v.shape)
                            .and_then(|t| t.resolve_port(dir, v.x, v.y, v.width, v.height))
                    };
                    let entry = if let Some(ref m_id) = edge.to_member {
                        if let Some((idx, _member)) = v.members.iter().enumerate().find(|(_, m)| &m.id == m_id) {
                            let member_y = v.y + 32.0 + 11.0 + (idx as f64) * 22.0;
                            (v.x, member_y)
                        } else {
                            (v.x, v.y + v.height / 2.0)
                        }
                    } else if let Some(ref comp) = edge.rcompass {
                        let c = comp.trim_start_matches(':').to_lowercase();
                        custom_v_port(&c).unwrap_or_else(|| match c.as_str() {
                            "n" => (v.x + v.width / 2.0, v.y),
                            "ne" => (v.x + v.width, v.y),
                            "e" => (v.x + v.width, v.y + v.height / 2.0),
                            "se" => (v.x + v.width, v.y + v.height),
                            "s" => (v.x + v.width / 2.0, v.y + v.height),
                            "sw" => (v.x, v.y + v.height),
                            "w" => (v.x, v.y + v.height / 2.0),
                            "nw" => (v.x, v.y),
                            _ => (v.x + v.width / 2.0, v.y),
                        })
                    } else if let Some(u) = nodes.get(&edge.from).filter(|u| u.layer == v.layer) {
                        // Same-rank edge: enter directly on facing side
                        if !is_lr {
                            if u.x <= v.x {
                                custom_v_port("w").unwrap_or((v.x, v.y + v.height / 2.0))
                            } else {
                                custom_v_port("e").unwrap_or((v.x + v.width, v.y + v.height / 2.0))
                            }
                        } else if u.y <= v.y {
                            custom_v_port("n").unwrap_or((v.x + v.width / 2.0, v.y))
                        } else {
                            custom_v_port("s").unwrap_or((v.x + v.width / 2.0, v.y + v.height))
                        }
                    } else if let Some(u) = nodes.get(&edge.from).filter(|u| u.layer > v.layer) {
                        // Incoming backward / upward edge: enter on SOUTH (TD) or EAST (LR) facing source
                        let _ = u;
                        let frac = (j as f64 + 1.0) / (count as f64 + 1.0);
                        if !is_lr {
                            custom_v_port("s").unwrap_or((v.x + v.width * frac, v.y + v.height))
                        } else {
                            custom_v_port("e").unwrap_or((v.x + v.width, v.y + v.height * frac))
                        }
                    } else if !is_lr {
                        let frac = (j as f64 + 1.0) / (count as f64 + 1.0);
                        custom_v_port("n").unwrap_or((v.x + v.width * frac, v.y))
                    } else {
                        let frac = (j as f64 + 1.0) / (count as f64 + 1.0);
                        custom_v_port("w").unwrap_or((v.x, v.y + v.height * frac))
                    };
                    entry_ports.insert(edge_idx, entry);
                }
            }
        }

        // 6c. Multi-Track Channel Assignment for orthogonal elbow routes
        // Group edges by layer channel to assign distinct non-overlapping tracks
        let mut channel_edges: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        for (idx, e) in edges.iter().enumerate() {
            if let (Some(u), Some(v)) = (nodes.get(&e.from), nodes.get(&e.to)) {
                let min_l = u.layer.min(v.layer);
                let max_l = u.layer.max(v.layer);
                channel_edges.entry((min_l, max_l)).or_default().push(idx);
            }
        }

        let mut edge_track_offsets: HashMap<usize, f64> = HashMap::new();
        for (_channel, mut c_edges) in channel_edges {
            // Sort edges in this channel by average X coordinate so tracks don't cross
            c_edges.sort_by(|&a, &b| {
                let mid_a = match (exit_ports.get(&a), entry_ports.get(&a)) {
                    (Some(p1), Some(p2)) => if !is_lr { (p1.0 + p2.0) / 2.0 } else { (p1.1 + p2.1) / 2.0 },
                    _ => 0.0,
                };
                let mid_b = match (exit_ports.get(&b), entry_ports.get(&b)) {
                    (Some(p1), Some(p2)) => if !is_lr { (p1.0 + p2.0) / 2.0 } else { (p1.1 + p2.1) / 2.0 },
                    _ => 0.0,
                };
                mid_a.partial_cmp(&mid_b).unwrap_or(std::cmp::Ordering::Equal)
            });

            let count = c_edges.len();
            for (p, &e_idx) in c_edges.iter().enumerate() {
                if count > 1 {
                    let offset = ((p as f64) - (count as f64 - 1.0) / 2.0) * 14.0;
                    edge_track_offsets.insert(e_idx, offset);
                } else {
                    edge_track_offsets.insert(e_idx, 0.0);
                }
            }
        }

        let obstacles: Vec<RectObstacle> = nodes.values().map(|n| RectObstacle {
            id: n.id.clone(),
            x: n.x,
            y: n.y,
            width: n.width,
            height: n.height,
        }).collect();

        let min_all_x = nodes.values().map(|n| n.x).fold(f64::INFINITY, f64::min);
        let max_all_x = nodes.values().map(|n| n.x + n.width).fold(f64::NEG_INFINITY, f64::max);
        let min_all_y = nodes.values().map(|n| n.y).fold(f64::INFINITY, f64::min);
        let max_all_y = nodes.values().map(|n| n.y + n.height).fold(f64::NEG_INFINITY, f64::max);

        // 6d. Build final routing points
        for (idx, e) in edges.iter_mut().enumerate() {
            if e.from_member.is_some() || e.to_member.is_some() {
                let track_offset = edge_track_offsets.get(&idx).copied().unwrap_or(0.0);
                if let (Some(u), Some(v)) = (nodes.get(&e.from), nodes.get(&e.to)) {
                    // Compute source port on u (or member in u)
                    let (u_m_left, u_m_right, u_m_y) = if let Some(ref m_id) = e.from_member {
                        if let Some((idx_m, m)) = u.members.iter().enumerate().find(|(_, m)| &m.id == m_id) {
                            let my = u.y + 32.0 + 11.0 + (idx_m as f64) * 22.0;
                            let mx = u.x + 8.0;
                            let mw = ((m.label.len() as f64) * 7.5 + 14.0).max(48.0);
                            (mx, mx + mw, my)
                        } else {
                            (u.x, u.x + u.width, u.y + u.height / 2.0)
                        }
                    } else {
                        (u.x, u.x + u.width, u.y + u.height / 2.0)
                    };

                    // Compute target port on v (or member in v)
                    let (v_m_left, v_m_right, v_m_y) = if let Some(ref m_id) = e.to_member {
                        if let Some((idx_m, m)) = v.members.iter().enumerate().find(|(_, m)| &m.id == m_id) {
                            let my = v.y + 32.0 + 11.0 + (idx_m as f64) * 22.0;
                            let mx = v.x + 8.0;
                            let mw = ((m.label.len() as f64) * 7.5 + 14.0).max(48.0);
                            (mx, mx + mw, my)
                        } else {
                            (v.x, v.x + v.width, v.y + v.height / 2.0)
                        }
                    } else {
                        (v.x, v.x + v.width, v.y + v.height / 2.0)
                    };

                    let min_all_x = nodes.values().map(|n| n.x).fold(f64::INFINITY, f64::min);
                    let max_all_x = nodes.values().map(|n| n.x + n.width).fold(f64::NEG_INFINITY, f64::max);
                    let gutter_l = (min_all_x - 24.0).max(16.0) - (track_offset.abs() % 30.0);
                    let gutter_r = max_all_x + 24.0 + (track_offset.abs() % 30.0);

                    let u_layer = u.layer;
                    let v_layer = v.layer;
                    let y_channel = if u_layer != v_layer {
                        let min_l = u_layer.min(v_layer);
                        let max_l = u_layer.max(v_layer);
                        let l_bot = nodes.values().filter(|n| n.layer == min_l).map(|n| n.y + n.height).fold(0.0, f64::max);
                        let l_top = nodes.values().filter(|n| n.layer > min_l && n.layer <= max_l).map(|n| n.y).fold(f64::INFINITY, f64::min);
                        if l_top > l_bot { (l_bot + l_top) / 2.0 } else { l_bot + 24.0 }
                    } else {
                        u.y + u.height + 24.0
                    };

                    // Compute side gaps around u and v
                    let left_nb_u = nodes.values().filter(|n| n.layer == u.layer && n.x + n.width <= u.x).max_by(|a, b| (a.x + a.width).partial_cmp(&(b.x + b.width)).unwrap());
                    let right_nb_u = nodes.values().filter(|n| n.layer == u.layer && n.x >= u.x + u.width).min_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
                    let x_gap_u_l = if let Some(nb) = left_nb_u { (nb.x + nb.width + u.x) / 2.0 } else { u.x - 20.0 };
                    let x_gap_u_r = if let Some(nb) = right_nb_u { (u.x + u.width + nb.x) / 2.0 } else { u.x + u.width + 20.0 };

                    let left_nb_v = nodes.values().filter(|n| n.layer == v.layer && n.x + n.width <= v.x).max_by(|a, b| (a.x + a.width).partial_cmp(&(b.x + b.width)).unwrap());
                    let right_nb_v = nodes.values().filter(|n| n.layer == v.layer && n.x >= v.x + v.width).min_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
                    let x_gap_v_l = if let Some(nb) = left_nb_v { (nb.x + nb.width + v.x) / 2.0 } else { v.x - 20.0 };
                    let x_gap_v_r = if let Some(nb) = right_nb_v { (v.x + v.width + nb.x) / 2.0 } else { v.x + v.width + 20.0 };

                    let mut candidates: Vec<Vec<(f64, f64)>> = Vec::new();

                    // C1: Left gutter
                    candidates.push(vec![
                        (u_m_left, u_m_y),
                        (u.x, u_m_y),
                        (gutter_l, u_m_y),
                        (gutter_l, v_m_y),
                        (v.x, v_m_y),
                        (v_m_left, v_m_y),
                    ]);

                    // C2: Right gutter
                    candidates.push(vec![
                        (u_m_right, u_m_y),
                        (u.x + u.width, u_m_y),
                        (gutter_r, u_m_y),
                        (gutter_r, v_m_y),
                        (v.x + v.width, v_m_y),
                        (v_m_right, v_m_y),
                    ]);

                    // C3: Direct corridor if u is left of v
                    if u.x + u.width < v.x {
                        let mid_x = (u.x + u.width + v.x) / 2.0 + track_offset;
                        candidates.push(vec![
                            (u_m_right, u_m_y),
                            (u.x + u.width, u_m_y),
                            (mid_x, u_m_y),
                            (mid_x, v_m_y),
                            (v.x, v_m_y),
                            (v_m_left, v_m_y),
                        ]);
                    }

                    // C4: Direct corridor if u is right of v
                    if v.x + v.width < u.x {
                        let mid_x = (v.x + v.width + u.x) / 2.0 + track_offset;
                        candidates.push(vec![
                            (u_m_left, u_m_y),
                            (u.x, u_m_y),
                            (mid_x, u_m_y),
                            (mid_x, v_m_y),
                            (v.x + v.width, v_m_y),
                            (v_m_right, v_m_y),
                        ]);
                    }

                    // C5: Inter-layer channel (exit U left -> channel -> enter V right)
                    candidates.push(vec![
                        (u_m_left, u_m_y),
                        (u.x, u_m_y),
                        (x_gap_u_l, u_m_y),
                        (x_gap_u_l, y_channel),
                        (x_gap_v_r, y_channel),
                        (x_gap_v_r, v_m_y),
                        (v.x + v.width, v_m_y),
                        (v_m_right, v_m_y),
                    ]);

                    // C6: Inter-layer channel (exit U left -> channel -> enter V left)
                    candidates.push(vec![
                        (u_m_left, u_m_y),
                        (u.x, u_m_y),
                        (x_gap_u_l, u_m_y),
                        (x_gap_u_l, y_channel),
                        (x_gap_v_l, y_channel),
                        (x_gap_v_l, v_m_y),
                        (v.x, v_m_y),
                        (v_m_left, v_m_y),
                    ]);

                    // C7: Inter-layer channel (exit U right -> channel -> enter V left)
                    candidates.push(vec![
                        (u_m_right, u_m_y),
                        (u.x + u.width, u_m_y),
                        (x_gap_u_r, u_m_y),
                        (x_gap_u_r, y_channel),
                        (x_gap_v_l, y_channel),
                        (x_gap_v_l, v_m_y),
                        (v.x, v_m_y),
                        (v_m_left, v_m_y),
                    ]);

                    // C8: Inter-layer channel (exit U right -> channel -> enter V right)
                    candidates.push(vec![
                        (u_m_right, u_m_y),
                        (u.x + u.width, u_m_y),
                        (x_gap_u_r, u_m_y),
                        (x_gap_u_r, y_channel),
                        (x_gap_v_r, y_channel),
                        (x_gap_v_r, v_m_y),
                        (v.x + v.width, v_m_y),
                        (v_m_right, v_m_y),
                    ]);

                    let mut scored: Vec<(usize, f64, Vec<(f64, f64)>)> = Vec::new();
                    for cand in candidates {
                        let pts = simplify_orthogonal_points(cand);
                        let collisions = count_path_collisions(&pts, &obstacles, &u.id, &v.id);
                        let length: f64 = pts.windows(2).map(|w| (w[1].0 - w[0].0).abs() + (w[1].1 - w[0].1).abs()).sum();
                        scored.push((collisions, length, pts));
                    }

                    scored.sort_by(|a, b| {
                        a.0.cmp(&b.0).then_with(|| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                    });

                    e.points = scored.into_iter().next().unwrap().2;
                }
            } else if let (Some(&exit), Some(&entry)) = (exit_ports.get(&idx), entry_ports.get(&idx)) {
                let track_offset = edge_track_offsets.get(&idx).copied().unwrap_or(0.0);
                if let (Some(u), Some(v)) = (nodes.get(&e.from), nodes.get(&e.to)) {
                    let mut candidates: Vec<Vec<(f64, f64)>> = Vec::new();
                    let gutter_l = (min_all_x - 24.0).max(16.0) - (track_offset.abs() % 30.0);
                    let gutter_r = max_all_x + 24.0 + (track_offset.abs() % 30.0);
                    let gutter_t = (min_all_y - 24.0).max(16.0) - (track_offset.abs() % 30.0);
                    let gutter_b = max_all_y + 24.0 + (track_offset.abs() % 30.0);

                    if u.layer == v.layer {
                        candidates.push(vec![exit, entry]);
                    }

                    if !is_lr {
                        if (exit.0 - entry.0).abs() < 1.0 && track_offset.abs() < 0.1 {
                            candidates.push(vec![exit, entry]);
                        }

                        let max_offset = ((entry.1 - exit.1).abs() / 2.0 - 10.0).max(0.0);
                        let clamped_offset = track_offset.clamp(-max_offset, max_offset);
                        let mid_y = (exit.1 + entry.1) / 2.0 + clamped_offset;
                        candidates.push(vec![exit, (exit.0, mid_y), (entry.0, mid_y), entry]);

                        if u.layer != v.layer {
                            let min_l = u.layer.min(v.layer);
                            let max_l = u.layer.max(v.layer);

                            for l in min_l..max_l {
                                let l_bot = nodes.values().filter(|n| n.layer == l).map(|n| n.y + n.height).fold(0.0, f64::max);
                                let l_top = nodes.values().filter(|n| n.layer == l + 1).map(|n| n.y).fold(f64::INFINITY, f64::min);
                                let ch_y = if l_top > l_bot { (l_bot + l_top) / 2.0 } else { l_bot + 24.0 } + clamped_offset;

                                candidates.push(vec![exit, (exit.0, ch_y), (entry.0, ch_y), entry]);
                            }

                            let top_ch = {
                                let l_bot = nodes.values().filter(|n| n.layer == min_l).map(|n| n.y + n.height).fold(0.0, f64::max);
                                let l_top = nodes.values().filter(|n| n.layer == min_l + 1).map(|n| n.y).fold(f64::INFINITY, f64::min);
                                if l_top > l_bot { (l_bot + l_top) / 2.0 } else { l_bot + 24.0 }
                            };
                            let bot_ch = {
                                let l_bot = nodes.values().filter(|n| n.layer == max_l - 1).map(|n| n.y + n.height).fold(0.0, f64::max);
                                let l_top = nodes.values().filter(|n| n.layer == max_l).map(|n| n.y).fold(f64::INFINITY, f64::min);
                                if l_top > l_bot { (l_bot + l_top) / 2.0 } else { l_bot + 24.0 }
                            };

                            let (exit_ch, entry_ch) = if u.layer < v.layer {
                                (top_ch, bot_ch)
                            } else {
                                (bot_ch, top_ch)
                            };
                            candidates.push(vec![exit, (exit.0, exit_ch), (gutter_l, exit_ch), (gutter_l, entry_ch), (entry.0, entry_ch), entry]);
                            candidates.push(vec![exit, (exit.0, exit_ch), (gutter_r, exit_ch), (gutter_r, entry_ch), (entry.0, entry_ch), entry]);
                        } else {
                            let y_below = (u.y + u.height).max(v.y + v.height) + 24.0 + clamped_offset.abs();
                            let y_above = (u.y.min(v.y) - 24.0 - clamped_offset.abs()).max(16.0);
                            candidates.push(vec![exit, (exit.0, y_below), (entry.0, y_below), entry]);
                            candidates.push(vec![exit, (exit.0, y_above), (entry.0, y_above), entry]);
                        }
                    } else {
                        if (exit.1 - entry.1).abs() < 1.0 && track_offset.abs() < 0.1 {
                            candidates.push(vec![exit, entry]);
                        }

                        let max_offset = ((entry.0 - exit.0).abs() / 2.0 - 10.0).max(0.0);
                        let clamped_offset = track_offset.clamp(-max_offset, max_offset);
                        let mid_x = (exit.0 + entry.0) / 2.0 + clamped_offset;
                        candidates.push(vec![exit, (mid_x, exit.1), (mid_x, entry.1), entry]);

                        if u.layer != v.layer {
                            let min_l = u.layer.min(v.layer);
                            let max_l = u.layer.max(v.layer);

                            for l in min_l..max_l {
                                let l_right = nodes.values().filter(|n| n.layer == l).map(|n| n.x + n.width).fold(0.0, f64::max);
                                let l_left = nodes.values().filter(|n| n.layer == l + 1).map(|n| n.x).fold(f64::INFINITY, f64::min);
                                let ch_x = if l_left > l_right { (l_right + l_left) / 2.0 } else { l_right + 24.0 } + clamped_offset;

                                candidates.push(vec![exit, (ch_x, exit.1), (ch_x, entry.1), entry]);
                            }

                            let left_ch = {
                                let l_right = nodes.values().filter(|n| n.layer == min_l).map(|n| n.x + n.width).fold(0.0, f64::max);
                                let l_left = nodes.values().filter(|n| n.layer == min_l + 1).map(|n| n.x).fold(f64::INFINITY, f64::min);
                                if l_left > l_right { (l_right + l_left) / 2.0 } else { l_right + 24.0 }
                            };
                            let right_ch = {
                                let l_right = nodes.values().filter(|n| n.layer == max_l - 1).map(|n| n.x + n.width).fold(0.0, f64::max);
                                let l_left = nodes.values().filter(|n| n.layer == max_l).map(|n| n.x).fold(f64::INFINITY, f64::min);
                                if l_left > l_right { (l_right + l_left) / 2.0 } else { l_right + 24.0 }
                            };

                            let (exit_ch, entry_ch) = if u.layer < v.layer {
                                (left_ch, right_ch)
                            } else {
                                (right_ch, left_ch)
                            };
                            candidates.push(vec![exit, (exit_ch, exit.1), (exit_ch, gutter_t), (entry_ch, gutter_t), (entry_ch, entry.1), entry]);
                            candidates.push(vec![exit, (exit_ch, exit.1), (exit_ch, gutter_b), (entry_ch, gutter_b), (entry_ch, entry.1), entry]);
                        } else {
                            let x_right = (u.x + u.width).max(v.x + v.width) + 24.0 + clamped_offset.abs();
                            let x_left = (u.x.min(v.x) - 24.0 - clamped_offset.abs()).max(16.0);
                            candidates.push(vec![exit, (x_right, exit.1), (x_right, entry.1), entry]);
                            candidates.push(vec![exit, (x_left, exit.1), (x_left, entry.1), entry]);
                        }
                    }

                    let mut scored: Vec<(usize, f64, Vec<(f64, f64)>)> = Vec::new();
                    for cand in candidates {
                        let pts = simplify_orthogonal_points(cand);
                        let collisions = count_path_collisions(&pts, &obstacles, &u.id, &v.id);
                        let length: f64 = pts.windows(2).map(|w| (w[1].0 - w[0].0).abs() + (w[1].1 - w[0].1).abs()).sum();
                        scored.push((collisions, length, pts));
                    }

                    scored.sort_by(|a, b| {
                        a.0.cmp(&b.0).then_with(|| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                    });

                    if let Some(best) = scored.into_iter().next() {
                        e.points = best.2;
                    }
                }
            }
        }

        // Calculate group bounding boxes
        for grp in &mut groups {
            let member_nodes: Vec<&LayeredNode> = grp
                .member_ids
                .iter()
                .filter_map(|id| nodes.get(id))
                .collect();
            if !member_nodes.is_empty() {
                let pad_x = 16.0;
                let pad_top = 28.0;
                let pad_bottom = 16.0;
                let min_x = member_nodes.iter().map(|n| n.x).fold(f64::INFINITY, f64::min) - pad_x;
                let min_y = member_nodes.iter().map(|n| n.y).fold(f64::INFINITY, f64::min) - pad_top;
                let max_x = member_nodes.iter().map(|n| n.x + n.width).fold(f64::NEG_INFINITY, f64::max) + pad_x;
                let max_y = member_nodes.iter().map(|n| n.y + n.height).fold(f64::NEG_INFINITY, f64::max) + pad_bottom;

                grp.x = min_x.max(8.0);
                grp.y = min_y.max(8.0);
                grp.width = (max_x - grp.x).max(100.0);
                grp.height = (max_y - grp.y).max(50.0);
            }
        }

        // 7. Route Cross-Boundary Inter-Group Edges
        #[derive(Debug, Clone, Copy)]
        #[allow(dead_code)]
        struct NodeAnchor {
            x: f64,
            y: f64,
            width: f64,
            height: f64,
            center_x: f64,
            center_y: f64,
            is_inside_subgraph: bool,
        }

        let mut all_node_anchors: HashMap<String, NodeAnchor> = HashMap::new();
        let mut node_to_composite_group: HashMap<String, String> = HashMap::new();

        // 1. Top-level nodes (leaf nodes and composite containers)
        for node in nodes.values() {
            let (anchor_y, anchor_h) = if node.shape == "uml_class" && !node.members.is_empty() {
                (node.y, 32.0)
            } else {
                (node.y, node.height)
            };

            all_node_anchors.insert(
                node.id.clone(),
                NodeAnchor {
                    x: node.x,
                    y: anchor_y,
                    width: node.width,
                    height: anchor_h,
                    center_x: node.x + node.width / 2.0,
                    center_y: anchor_y + anchor_h / 2.0,
                    is_inside_subgraph: false,
                },
            );

            if node.shape == "uml_class" {
                let row_h = 22.0;
                for (idx, member) in node.members.iter().enumerate() {
                    let member_y = node.y + 32.0 + 11.0 + (idx as f64) * row_h;
                    let member_x = node.x + 8.0;
                    let member_w = ((member.label.len() as f64) * 7.5 + 14.0).max(48.0);
                    all_node_anchors.insert(
                        member.id.clone(),
                        NodeAnchor {
                            x: member_x,
                            y: member_y - 10.0,
                            width: member_w,
                            height: 20.0,
                            center_x: member_x + member_w / 2.0,
                            center_y: member_y,
                            is_inside_subgraph: false,
                        },
                    );
                }
            }

            // 2. Resolve internal child nodes within composite subgraphs
            if let Some(ref sub) = node.embedded_subgraph {
                let sub_dim = crate::layout::poly::parse_svg_dimensions(&sub.svg);
                let sub_x = node.x + (node.width - sub_dim.0).max(0.0) / 2.0;
                let sub_y = node.y + 44.0;

                for (child_id, bounds) in &sub.node_bounds {
                    let abs_x = sub_x + bounds.x;
                    let abs_y = sub_y + bounds.y;
                    all_node_anchors.insert(
                        child_id.clone(),
                        NodeAnchor {
                            x: abs_x,
                            y: abs_y,
                            width: bounds.width,
                            height: bounds.height,
                            center_x: abs_x + bounds.width / 2.0,
                            center_y: abs_y + bounds.height / 2.0,
                            is_inside_subgraph: true,
                        },
                    );
                    node_to_composite_group.insert(child_id.clone(), node.id.clone());
                }
            }
        }

        let center_x = if !nodes.is_empty() {
            nodes.values().map(|n| n.x + n.width / 2.0).sum::<f64>() / (nodes.len() as f64)
        } else {
            300.0
        };
        let min_canvas_x = nodes.values().map(|n| n.x).fold(center_x, f64::min);
        let max_canvas_x = nodes.values().map(|n| n.x + n.width).fold(center_x, f64::max);
        let gutter_left = (min_canvas_x - 70.0).max(40.0);
        let gutter_right = max_canvas_x + 70.0;

        let mut cross_boundary_idx = 0usize;
        for e in &raw_edges {
            if e.parent.as_ref().map_or(false, |p| composite_group_names.contains(p)) {
                continue;
            }
            let grp_left = node_to_composite_group.get(&e.left);
            let grp_right = node_to_composite_group.get(&e.right);

            // Skip internal edges where BOTH endpoints belong to the same composite group
            if grp_left.is_some() && grp_left == grp_right {
                continue;
            }

            let is_source_seq = all_node_anchors.contains_key(&format!("{}-bottom", e.left));
            let is_target_seq = all_node_anchors.contains_key(&format!("{}-bottom", e.right));

            let u_anchor = if is_source_seq {
                all_node_anchors.get(&format!("{}-bottom", e.left))
            } else {
                all_node_anchors.get(&e.left)
            };
            let v_anchor = all_node_anchors.get(&e.right);

            let (u_anchor, v_anchor) = match (u_anchor, v_anchor) {
                (Some(a), Some(b)) => (*a, *b),
                _ => continue,
            };

            let is_cross = u_anchor.is_inside_subgraph || v_anchor.is_inside_subgraph;
            if !is_cross {
                continue;
            }

            cross_boundary_idx += 1;
            let stagger = ((cross_boundary_idx - 1) % 4) as f64 * 16.0;

            // Obstacle collision avoidance: count horizontal entry/exit segment intersections with intermediate nodes
            let collides_h = |x_start: f64, x_end: f64, y: f64| -> usize {
                let min_x = x_start.min(x_end);
                let max_x = x_start.max(x_end);
                let mut count = 0;
                for (id, a) in &all_node_anchors {
                    if id == &e.left || id == &e.right || id == &format!("{}-bottom", e.left) || id == &format!("{}-bottom", e.right) {
                        continue;
                    }
                    // Skip containers that physically enclose the endpoints
                    let is_enclosing_u = a.x <= u_anchor.x + 1.0
                        && a.x + a.width >= u_anchor.x + u_anchor.width - 1.0
                        && a.y <= u_anchor.y + 1.0
                        && a.y + a.height >= u_anchor.y + u_anchor.height - 1.0;
                    let is_enclosing_v = a.x <= v_anchor.x + 1.0
                        && a.x + a.width >= v_anchor.x + v_anchor.width - 1.0
                        && a.y <= v_anchor.y + 1.0
                        && a.y + a.height >= v_anchor.y + v_anchor.height - 1.0;
                    if is_enclosing_u || is_enclosing_v {
                        continue;
                    }

                    // Skip internal members/children enclosed by u_anchor or v_anchor
                    let is_inside_u = a.x >= u_anchor.x - 1.0
                        && a.x + a.width <= u_anchor.x + u_anchor.width + 1.0
                        && a.y >= u_anchor.y - 1.0
                        && a.y + a.height <= u_anchor.y + u_anchor.height + 1.0;
                    let is_inside_v = a.x >= v_anchor.x - 1.0
                        && a.x + a.width <= v_anchor.x + v_anchor.width + 1.0
                        && a.y >= v_anchor.y - 1.0
                        && a.y + a.height <= v_anchor.y + v_anchor.height + 1.0;
                    if is_inside_u || is_inside_v {
                        continue;
                    }

                    if y >= a.y && y <= a.y + a.height {
                        if max_x > a.x + 2.0 && min_x < a.x + a.width - 2.0 {
                            count += 1;
                        }
                    }
                }
                count
            };

            let u_left_x = if is_source_seq { u_anchor.center_x } else { u_anchor.x };
            let u_right_x = if is_source_seq { u_anchor.center_x } else { u_anchor.x + u_anchor.width };
            let v_left_x = if is_target_seq { v_anchor.center_x } else { v_anchor.x };
            let v_right_x = if is_target_seq { v_anchor.center_x } else { v_anchor.x + v_anchor.width };

            let left_collisions = collides_h(gutter_left, u_left_x, u_anchor.center_y)
                + collides_h(gutter_left, v_left_x, v_anchor.center_y);
            let right_collisions = collides_h(u_right_x, gutter_right, u_anchor.center_y)
                + collides_h(v_right_x, gutter_right, v_anchor.center_y);

            let use_right = if left_collisions != right_collisions {
                left_collisions > right_collisions
            } else {
                (u_anchor.center_x + v_anchor.center_x) / 2.0 >= center_x
            };

            let gutter_x = if use_right {
                gutter_right + 20.0 + stagger
            } else {
                gutter_left - 20.0 - stagger
            };

            let u_collides = if !is_source_seq {
                if use_right {
                    collides_h(u_anchor.x + u_anchor.width, gutter_right, u_anchor.center_y) > 0
                } else {
                    collides_h(gutter_left, u_anchor.x, u_anchor.center_y) > 0
                }
            } else {
                false
            };

            let v_collides = if !is_target_seq {
                if use_right {
                    collides_h(v_anchor.x + v_anchor.width, gutter_right, v_anchor.center_y) > 0
                } else {
                    collides_h(gutter_left, v_anchor.x, v_anchor.center_y) > 0
                }
            } else {
                false
            };

            let y_start_h = if is_source_seq {
                u_anchor.y + u_anchor.height + 16.0
            } else if u_collides {
                if v_anchor.center_y < u_anchor.center_y {
                    u_anchor.y - 14.0
                } else {
                    u_anchor.y + u_anchor.height + 14.0
                }
            } else {
                u_anchor.center_y
            };

            let y_end_h = if is_target_seq {
                v_anchor.y - 16.0
            } else if v_collides {
                if u_anchor.center_y < v_anchor.center_y {
                    v_anchor.y - 14.0
                } else {
                    v_anchor.y + v_anchor.height + 14.0
                }
            } else {
                v_anchor.center_y
            };

            let p_start = if is_source_seq {
                (u_anchor.center_x, u_anchor.y + u_anchor.height)
            } else if u_collides {
                (u_anchor.center_x, if v_anchor.center_y < u_anchor.center_y { u_anchor.y } else { u_anchor.y + u_anchor.height })
            } else if use_right {
                (u_anchor.x + u_anchor.width, u_anchor.center_y)
            } else {
                (u_anchor.x, u_anchor.center_y)
            };

            let p_end = if is_target_seq {
                (v_anchor.center_x, v_anchor.y)
            } else if v_collides {
                (v_anchor.center_x, if u_anchor.center_y < v_anchor.center_y { v_anchor.y } else { v_anchor.y + v_anchor.height })
            } else if use_right {
                (v_anchor.x + v_anchor.width, v_anchor.center_y)
            } else {
                (v_anchor.x, v_anchor.center_y)
            };

            let mut points = Vec::new();
            points.push(p_start);
            if is_source_seq || u_collides {
                points.push((u_anchor.center_x, y_start_h));
            }
            points.push((gutter_x, y_start_h));
            points.push((gutter_x, y_end_h));
            if is_target_seq || v_collides {
                points.push((v_anchor.center_x, y_end_h));
            }
            points.push(p_end);

            let is_inh = e.edge_type.contains('<') || e.edge_type.contains('>');
            edges.push(LayeredEdge {
                from: e.left.clone(),
                to: e.right.clone(),
                label: e.label.clone(),
                tail_label: e.tail_label.clone(),
                head_label: e.head_label.clone(),
                edge_type: e.edge_type.clone(),
                color: e.color.clone().or_else(|| Some("#38bdf8".to_string())),
                textcolor: e.textcolor.clone().or_else(|| canvas.defaults.edgetextcolor.clone()),
                points,
                is_inheritance: is_inh,
                left_arrow: e.left_arrow_type(),
                right_arrow: e.right_arrow_type(),
                line_type: e.line_type().to_string(),
                is_cross_boundary: true,
                from_member: None,
                to_member: None,
                lcompass: e.lcompass.clone(),
                rcompass: e.rcompass.clone(),
            });
        }

        // Auto-shift canvas right if any edge points extended into the left margin
        let min_pt_x = edges.iter().flat_map(|e| e.points.iter().map(|p| p.0)).fold(16.0, f64::min);
        if min_pt_x < 16.0 {
            let shift_x = 16.0 - min_pt_x;
            for node in nodes.values_mut() {
                node.x += shift_x;
            }
            for grp in &mut groups {
                grp.x += shift_x;
            }
            for edge in &mut edges {
                for pt in &mut edge.points {
                    pt.0 += shift_x;
                }
            }
        }

        // Calculate total canvas bounds
        let max_node_x = nodes.values().map(|n| n.x + n.width).fold(300.0, f64::max);
        let max_grp_x = groups.iter().map(|g| g.x + g.width).fold(300.0, f64::max);
        let max_edge_x = edges.iter().flat_map(|e| e.points.iter().map(|p| p.0)).fold(0.0, f64::max);
        let max_x = max_node_x.max(max_grp_x).max(max_edge_x);

        let max_node_y = nodes.values().map(|n| n.y + n.height).fold(200.0, f64::max);
        let max_grp_y = groups.iter().map(|g| g.y + g.height).fold(200.0, f64::max);
        let max_edge_y = edges.iter().flat_map(|e| e.points.iter().map(|p| p.1)).fold(0.0, f64::max);
        let max_y = max_node_y.max(max_grp_y).max(max_edge_y);

        let max_gutter_x = if cross_boundary_idx > 0 {
            gutter_right + 60.0 + (cross_boundary_idx as f64) * 16.0
        } else {
            max_x
        };
        let total_w = max_x.max(max_gutter_x) + margin_x;
        let total_h = max_y + margin_y;

        let debug_bounding_boxes = canvas.debug.clone()
            .or_else(|| canvas.layout.as_ref().and_then(|l| l.get("debug")).map(|s| s.to_string()))
            .or_else(|| std::env::var("DEBUG_BBOX").ok());

        Self {
            nodes,
            groups,
            edges,
            width: total_w,
            height: total_h,
            direction,
            background: canvas.theme.as_ref().and_then(|t| t.background.clone()),
            default_node_color: canvas.defaults.vertexcolor.clone(),
            default_edge_color: canvas.defaults.edgecolor.clone(),
            type_registry: canvas.type_registry.clone(),
            debug_bounding_boxes,
        }
    }

    /// Renders the calculated graph into a standalone, theme-adaptive vector SVG
    pub fn render_svg(&self) -> String {
        self.render_svg_with_styler(None)
    }

    /// Renders the calculated graph into SVG using the given visualizer hint
    pub fn render_svg_with_styler(&self, visualizer_hint: Option<&str>) -> String {
        let styler: Box<dyn LayeredStyler> = match visualizer_hint.map(|s| s.to_lowercase()).as_deref() {
            Some("uml") | Some("umlclass") | Some("er") => Box::new(UmlStyler),
            _ => {
                // If any node is a uml_class shape, default to UmlStyler
                if self.nodes.values().any(|n| n.shape == "uml_class") {
                    Box::new(UmlStyler)
                } else {
                    Box::new(DefaultStyler)
                }
            }
        };

        self.render_svg_internal(styler.as_ref())
    }

    fn render_svg_internal(&self, styler: &dyn LayeredStyler) -> String {
        let mut svg = String::with_capacity(16 * 1024);

        let bg_color = self.background.as_deref().unwrap_or("#1e1e2e");
        let default_node_fill = self.default_node_color.as_deref().unwrap_or("#3b82f6");
        let default_edge_stroke = self.default_edge_color.as_deref().unwrap_or("#94a3b8");

        svg.push_str(&format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {:.1} {:.1}" width="{:.1}" height="{:.1}" class="diagrammer-layered-svg">
"#,
            self.width, self.height, self.width, self.height
        ));

        // Dynamic operator arrowhead markers
        let mut custom_markers = String::new();
        for op in self.type_registry.operators.values() {
            if let Some(ref ah) = op.arrowhead {
                let op_marker_id = format!("dl-op-{}", crate::layout::shapes::sanitize_operator_id(&op.symbol));
                let stroke_c = op.color.as_deref().unwrap_or(default_edge_stroke);
                crate::layout::shapes::render_custom_marker(
                    &op_marker_id,
                    ah,
                    Some(&self.type_registry),
                    stroke_c,
                    &mut custom_markers,
                );
            }
        }

        // SVG Defs: Shadows, Markers, Gradients
        svg.push_str(&format!(
            r##"  <defs>
    <filter id="dl-shadow" x="-8%" y="-8%" width="120%" height="125%" filterUnits="userSpaceOnUse">
      <feDropShadow dx="0" dy="2" stdDeviation="3" flood-opacity="0.25" flood-color="#000000" />
    </filter>
    <!-- Arrowhead markers -->
    <marker id="dl-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 1.5 L 10 5 L 0 8.5 z" fill="{}" />
    </marker>
    <marker id="dl-arrow-active" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 1.5 L 10 5 L 0 8.5 z" fill="#38bdf8" />
    </marker>
    <marker id="dl-arrow-inheritance" viewBox="0 0 12 12" refX="11" refY="6" markerWidth="9" markerHeight="9" orient="auto-start-reverse">
      <polygon points="0,1 12,6 0,11" fill="#ffffff" stroke="{}" stroke-width="1.5" />
    </marker>
{}  </defs>

  <style>
    .dl-bg {{ fill: {}; }}
    .dl-node {{ cursor: pointer; transition: transform 0.15s ease; }}
    .dl-node:hover {{ filter: brightness(1.08); }}
    .dl-node-box {{
      stroke-width: 1.5;
      rx: 6px;
      ry: 6px;
    }}
    .dl-class-box {{
      stroke-width: 1.5;
      rx: 4px;
      ry: 4px;
    }}
    .dl-class-header {{
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      font-size: 13px;
      font-weight: 700;
      fill: #ffffff;
      text-anchor: middle;
      dominant-baseline: central;
    }}
    .dl-class-member {{
      font-family: "SF Mono", Monaco, Menlo, Consolas, monospace;
      font-size: 11px;
      fill: #cbd5e1;
      dominant-baseline: central;
    }}
    .dl-node-label {{
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      font-size: 13px;
      font-weight: 600;
      fill: #ffffff;
      text-anchor: middle;
      dominant-baseline: central;
    }}
    .dl-group {{
      cursor: pointer;
    }}
    .dl-group:hover .dl-group-box {{
      stroke: #38bdf8;
      stroke-width: 2.0;
    }}
    .dl-group-box {{
      fill: rgba(30, 41, 59, 0.35);
      stroke-width: 1.5;
      stroke-dasharray: 5,4;
      transition: stroke 0.15s ease, stroke-width 0.15s ease;
    }}
    .dl-group-label {{
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      font-size: 11px;
      font-weight: 700;
      letter-spacing: 0.5px;
    }}
    .dl-edge-path {{
      fill: none;
      stroke-width: 1.8;
      stroke-linecap: round;
      stroke-linejoin: round;
      cursor: pointer;
      transition: stroke-width 0.2s ease, stroke 0.2s ease;
    }}
    .dl-edge-path:hover {{
      stroke-width: 3.5px !important;
      stroke: #38bdf8 !important;
      marker-end: url(#dl-arrow-active) !important;
    }}
    .dl-edge-label {{
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      font-size: 11px;
      font-weight: 600;
      fill: #cbd5e1;
      text-anchor: middle;
      dominant-baseline: central;
      paint-order: stroke fill;
      stroke: {};
      stroke-width: 3.5px;
      stroke-linejoin: round;
    }}
  </style>

  <!-- Background -->
  <rect width="100%" height="100%" class="dl-bg" />

"##,
            default_edge_stroke, default_edge_stroke, custom_markers, bg_color, bg_color
        ));

        // 0. Render Groups / Clusters
        if !self.groups.is_empty() {
            svg.push_str("  <!-- Groups / Clusters -->\n  <g class=\"dl-groups-group\">\n");
            for grp in &self.groups {
                if grp.width <= 0.0 || grp.height <= 0.0 {
                    continue;
                }
                let stroke_c = grp.color.as_deref().unwrap_or("#64748b");
                let label_c = grp.textcolor.as_deref().unwrap_or("#94a3b8");
                let escaped_name = escape_xml(&grp.name);
                svg.push_str(&format!(
                    r##"    <g class="dl-group" id="group-{}" data-group-name="{}">
      <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="8.0" ry="8.0" class="dl-group-box" stroke="{}" />
      <text x="{:.1}" y="{:.1}" class="dl-group-label" fill="{}">{}</text>
    </g>
"##,
                    escaped_name,
                    escaped_name,
                    grp.x, grp.y, grp.width, grp.height, stroke_c,
                    grp.x + 12.0, grp.y + 16.0,
                    label_c, escape_xml(&grp.label)
                ));
            }
            svg.push_str("  </g>\n\n");
        }

        let render_edge_fn = |edge: &LayeredEdge, out: &mut String| {
            let edge_color = edge.color.as_deref().unwrap_or(default_edge_stroke);
            let mut path_d = String::new();
            for (i, pt) in edge.points.iter().enumerate() {
                if i == 0 {
                    path_d.push_str(&format!("M {:.1} {:.1}", pt.0, pt.1));
                } else {
                    path_d.push_str(&format!(" L {:.1} {:.1}", pt.0, pt.1));
                }
            }

            let op_opt = self.type_registry.get_operator(&edge.edge_type);

            let (marker_start_attr, marker_end_attr) = if let Some(op) = op_opt {
                if op.arrowhead.is_some() {
                    let op_marker_url = format!("url(#dl-op-{})", crate::layout::shapes::sanitize_operator_id(&op.symbol));
                    let is_bidi = op.edge_type.as_deref() == Some("bidirectional") || (edge.edge_type.contains('<') && edge.edge_type.contains('>'));
                    let is_none = op.edge_type.as_deref() == Some("none") || op.edge_type.as_deref() == Some("undirected");
                    if is_bidi {
                        (format!(" marker-start=\"{}\"", op_marker_url), format!(" marker-end=\"{}\"", op_marker_url))
                    } else if is_none {
                        (String::new(), String::new())
                    } else {
                        (String::new(), format!(" marker-end=\"{}\"", op_marker_url))
                    }
                } else {
                    let is_bidi = op.edge_type.as_deref() == Some("bidirectional") || (edge.edge_type.contains('<') && edge.edge_type.contains('>'));
                    let is_none = op.edge_type.as_deref() == Some("none") || op.edge_type.as_deref() == Some("undirected");
                    let marker_url = if edge.is_inheritance { "url(#dl-arrow-inheritance)" } else { "url(#dl-arrow)" };
                    if is_bidi {
                        (format!(" marker-start=\"{}\"", marker_url), format!(" marker-end=\"{}\"", marker_url))
                    } else if is_none {
                        (String::new(), String::new())
                    } else {
                        (String::new(), format!(" marker-end=\"{}\"", marker_url))
                    }
                }
            } else {
                let is_bidi = edge.edge_type.contains('<') && edge.edge_type.contains('>');
                let marker_url = if edge.is_inheritance { "url(#dl-arrow-inheritance)" } else { "url(#dl-arrow)" };
                if is_bidi {
                    (format!(" marker-start=\"{}\"", marker_url), format!(" marker-end=\"{}\"", marker_url))
                } else if edge.edge_type.contains('>') {
                    (String::new(), format!(" marker-end=\"{}\"", marker_url))
                } else if edge.edge_type.contains('<') {
                    (format!(" marker-start=\"{}\"", marker_url), String::new())
                } else {
                    (String::new(), String::new())
                }
            };

            let is_bold = edge.line_type == "bold" || op_opt.and_then(|o| o.style.as_deref()) == Some("bold");
            let stroke_width_attr = if is_bold { " stroke-width=\"3.0\"" } else { "" };
            let is_dashed = edge.line_type == "dashed" || op_opt.and_then(|o| o.style.as_deref()) == Some("dashed");
            let is_dotted = edge.line_type == "dotted" || op_opt.and_then(|o| o.style.as_deref()) == Some("dotted");
            let dash_attr = if is_dashed {
                " stroke-dasharray=\"6,4\""
            } else if is_dotted {
                " stroke-dasharray=\"2,4\""
            } else {
                ""
            };

            out.push_str(&format!(
                r#"    <path d="{}" class="dl-edge-path" stroke="{}"{}{}{}{} />
"#,
                path_d, edge_color, marker_start_attr, marker_end_attr, dash_attr, stroke_width_attr
            ));

            // Render Edge Label if present (borderless with SVG halo, floating cleanly on the track)
            styler.render_edge_label(edge, out);
        };

        // 1. Render Edges (excluding member edges and cross-boundary edges)
        svg.push_str("  <!-- Edges -->\n  <g class=\"dl-edges-group\">\n");
        for edge in &self.edges {
            if edge.is_cross_boundary || edge.from_member.is_some() || edge.to_member.is_some() || edge.points.len() < 2 {
                continue;
            }
            render_edge_fn(edge, &mut svg);
        }
        svg.push_str("  </g>\n\n");

        // 2. Render Nodes
        svg.push_str("  <!-- Nodes -->\n  <g class=\"dl-nodes-group\">\n");
        let mut sorted_nodes: Vec<&LayeredNode> = self.nodes.values().collect();
        sorted_nodes.sort_by_key(|n| (n.layer, n.x as i64));

        for node in sorted_nodes {
            styler.render_node(node, default_node_fill, Some(&self.type_registry), &mut svg);
        }
        svg.push_str("  </g>\n\n");

        // 3. Render Member Edges (on top layer so lines & arrowheads entering class boxes are crisp and visible)
        let member_edges: Vec<&LayeredEdge> = self
            .edges
            .iter()
            .filter(|e| (e.from_member.is_some() || e.to_member.is_some()) && !e.is_cross_boundary)
            .collect();
        if !member_edges.is_empty() {
            svg.push_str("  <!-- Scoped UML Member Edges -->\n  <g class=\"dl-member-edges\">\n");
            for edge in member_edges {
                if edge.points.len() < 2 {
                    continue;
                }
                render_edge_fn(edge, &mut svg);
            }
            svg.push_str("  </g>\n\n");
        }

        // 3. Render Cross-Boundary Inter-Group Edges (on top layer so lines & arrowheads entering containers are crisp)
        let cross_edges: Vec<&LayeredEdge> = self.edges.iter().filter(|e| e.is_cross_boundary).collect();
        if !cross_edges.is_empty() {
            svg.push_str("  <!-- Cross-Boundary Inter-Group Edges -->\n  <g class=\"dl-inter-group-edges\">\n");
            for edge in cross_edges {
                if edge.points.len() < 2 {
                    continue;
                }
                let stroke = edge.color.as_deref().unwrap_or("#38bdf8");
                let is_bold = edge.line_type == "bold";
                let is_dashed = edge.line_type == "dashed";
                let is_dotted = edge.line_type == "dotted";
                let dash_attr = if is_dotted {
                    r#" stroke-dasharray="2,4""#
                } else if is_dashed {
                    r#" stroke-dasharray="6,4""#
                } else {
                    ""
                };
                let stroke_width_attr = if is_bold { " stroke-width=\"3.0\"" } else { " stroke-width=\"2.0\"" };

                let mut path_d = String::new();
                for (i, pt) in edge.points.iter().enumerate() {
                    if i == 0 {
                        path_d.push_str(&format!("M {:.1} {:.1}", pt.0, pt.1));
                    } else {
                        path_d.push_str(&format!(" L {:.1} {:.1}", pt.0, pt.1));
                    }
                }

                svg.push_str(&format!(
                    r#"    <path d="{}" class="dl-edge-path dl-cross-edge" fill="none" stroke="{}"{}{}{} marker-end="url(#dl-arrow-active)" />
"#,
                    path_d, stroke, dash_attr, stroke_width_attr, ""
                ));

                styler.render_edge_label(edge, &mut svg);
            }
            svg.push_str("  </g>\n\n");
        }

        // Render Debug Bounding Boxes Overlay
        let (dbg_color, dbg_display, dbg_attr) = if let Some(ref dbg_val) = self.debug_bounding_boxes {
            let c = if dbg_val.starts_with('#') { dbg_val.as_str() } else { "#f43f5e" };
            (c, "inline", " data-diagram-debug=\"true\"")
        } else {
            ("#f43f5e", "none", "")
        };

        svg.push_str(&format!(
            "  <!-- Debug Bounding Boxes Overlay -->\n  <g class=\"diagrammer-debug-bounding-boxes dl-debug-bounding-boxes\"{attr} style=\"display: {disp}; pointer-events: none;\">\n",
            attr = dbg_attr,
            disp = dbg_display
        ));

        // 1. Groups
        for grp in &self.groups {
            svg.push_str(&format!(
                r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="none" stroke="#ec4899" stroke-width="2.0" stroke-dasharray="6,4" />
<text x="{:.1}" y="{:.1}" font-size="10" font-weight="700" font-family="monospace" fill="#ec4899">group: {} [{:.1}, {:.1}, {:.1}, {:.1}]</text>
"##,
                grp.x, grp.y, grp.width, grp.height,
                grp.x + 6.0, grp.y + 14.0, grp.name, grp.x, grp.y, grp.width, grp.height
            ));
        }

        // 2. Nodes
        for node in self.nodes.values() {
            svg.push_str(&format!(
                r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="none" stroke="{}" stroke-width="1.5" stroke-dasharray="4,3" />
<text x="{:.1}" y="{:.1}" font-size="9" font-weight="600" font-family="monospace" fill="{}">node: {} [{:.1}, {:.1}, {:.1}, {:.1}]</text>
"##,
                node.x, node.y, node.width, node.height, dbg_color,
                node.x + 4.0, (node.y - 4.0).max(10.0), dbg_color, node.id, node.x, node.y, node.width, node.height
            ));

            // 3. Class Members
            for (idx_m, m) in node.members.iter().enumerate() {
                let my = node.y + 32.0 + 11.0 + (idx_m as f64) * 22.0;
                let mx = node.x + 8.0;
                let mw = ((m.label.len() as f64) * 7.5 + 14.0).max(48.0);
                svg.push_str(&format!(
                    r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="20.0" fill="none" stroke="#10b981" stroke-width="1.0" stroke-dasharray="2,2" />
<text x="{:.1}" y="{:.1}" font-size="8" font-family="monospace" fill="#10b981">port: {}</text>
"##,
                    mx, my - 10.0, mw,
                    mx + 2.0, my - 2.0, m.id
                ));
            }
        }

        svg.push_str("  </g>\n\n");

        svg.push_str("</svg>\n");

        svg
    }
}

pub fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::AstBuilder;

    #[test]
    fn test_layered_dag_simple_chain() {
        let input = "a > b > c";
        let canvas = AstBuilder::new().build(input).unwrap();
        let graph = LayeredGraph::build(&canvas);

        assert_eq!(graph.nodes.len(), 3);
        assert_eq!(graph.nodes["a"].layer, 0);
        assert_eq!(graph.nodes["b"].layer, 1);
        assert_eq!(graph.nodes["c"].layer, 2);

        // In TD mode, Y positions must strictly increase
        assert!(graph.nodes["a"].y < graph.nodes["b"].y);
        assert!(graph.nodes["b"].y < graph.nodes["c"].y);

        let svg = graph.render_svg();
        assert!(svg.contains("<svg"));
        assert!(svg.contains("class=\"diagrammer-layered-svg\""));
        assert!(svg.contains("node-a"));
        assert!(svg.contains("node-b"));
        assert!(svg.contains("node-c"));
        assert!(svg.contains("dl-edge-path"));
    }

    #[test]
    fn test_layered_dag_branching_and_uml_structure() {
        let input = r#"
{Person;Person
name;+String
birth;#Date
}
Student, Professor > Person
"#;
        let canvas = AstBuilder::new().build(input).unwrap();
        let graph = LayeredGraph::build(&canvas);

        assert!(graph.nodes.contains_key("Person"));
        assert!(graph.nodes.contains_key("Student"));
        assert!(graph.nodes.contains_key("Professor"));

        let person = &graph.nodes["Person"];
        assert_eq!(person.shape, "uml_class");
        assert_eq!(person.members.len(), 2);

        let svg = graph.render_svg();
        assert!(svg.contains("dl-class-node"));
        assert!(svg.contains("dl-class-header"));
        assert!(svg.contains("dl-arrow-inheritance"));
    }

    #[test]
    fn test_scoped_uml_member_inter_class_routing() {
        let input = r#"
visualizer layered

{!Course;Course
name;+String
description;+String
}

{!Professor;Professor
classes1;+classes: List<Class>
}

Course!name > Professor!classes1
"#;
        let canvas = AstBuilder::new().build(input).unwrap();
        let graph = LayeredGraph::build(&canvas);

        // Nodes must ONLY be Course and Professor. NO separate floating nodes!
        assert_eq!(graph.nodes.len(), 2, "Must contain ONLY Course and Professor, no floating member boxes");
        assert!(graph.nodes.contains_key("Course"));
        assert!(graph.nodes.contains_key("Professor"));
        assert!(!graph.nodes.contains_key("Course!name"), "Course!name must not be a standalone node");
        assert!(!graph.nodes.contains_key("Professor!classes1"), "Professor!classes1 must not be a standalone node");

        // The edge must connect from Course to Professor with member anchors
        assert_eq!(graph.edges.len(), 1);
        let edge = &graph.edges[0];
        assert_eq!(edge.from, "Course");
        assert_eq!(edge.to, "Professor");
        assert_eq!(edge.from_member.as_deref(), Some("Course!name"));
        assert_eq!(edge.to_member.as_deref(), Some("Professor!classes1"));
        assert!(!edge.points.is_empty(), "Edge points must be computed");

        let svg = graph.render_svg();
        assert!(svg.contains("dl-class-node"));
        assert!(svg.contains("dl-class-member-node"));
        assert!(svg.contains("dl-edge-path"));
    }

    #[test]
    fn test_layered_dag_group_containment_and_no_duplicate_nodes() {
        let input = "s\n{dummy\n  a > s\n}\n";
        let canvas = AstBuilder::new().build(input).unwrap();
        let graph = LayeredGraph::build(&canvas);

        // Must contain exactly 2 nodes: 'a' and 's', with NO duplicates
        assert_eq!(graph.nodes.len(), 2);
        assert!(graph.nodes.contains_key("a"));
        assert!(graph.nodes.contains_key("s"));

        // Must contain 1 cluster group (dummy) enclosing both 'a' and 's'
        assert_eq!(graph.groups.len(), 1);
        let dummy = &graph.groups[0];
        assert_eq!(dummy.name, "dummy");
        assert!(dummy.member_ids.contains(&"a".to_string()));
        assert!(dummy.member_ids.contains(&"s".to_string()));
        assert!(dummy.width > 0.0);
        assert!(dummy.height > 0.0);

        let svg = graph.render_svg();
        assert!(svg.contains("dl-group-box"));
        assert!(svg.contains("group-dummy"));
        assert!(svg.contains("node-a"));
        assert!(svg.contains("node-s"));
    }

    #[test]
    fn test_layered_dag_network_clusters_and_cross_group_edges() {
        let input = r#"
inet
{comcast
  cablemodem
  router
}
inet - cablemodem
"#;
        let canvas = AstBuilder::new().build(input).unwrap();
        let graph = LayeredGraph::build(&canvas);

        // Exactly 3 nodes: inet, cablemodem, router (no duplicate cablemodem)
        assert_eq!(graph.nodes.len(), 3);
        assert!(graph.nodes.contains_key("inet"));
        assert!(graph.nodes.contains_key("cablemodem"));
        assert!(graph.nodes.contains_key("router"));

        assert_eq!(graph.groups.len(), 1);
        assert_eq!(graph.groups[0].name, "comcast");

        let svg = graph.render_svg();
        assert!(svg.contains("group-comcast"));
        assert!(svg.contains("node-inet"));
        assert!(svg.contains("node-cablemodem"));
    }

    #[test]
    fn test_layered_dag_declarative_layout_hints_td() {
        let input = r#"
visualizer layered
layout {
    first ingress
    last archive
    align mid_x, mid_y, mid_z
    adjacent mid_z, mid_x
    west mid_y
    east mid_x
    ingress before mid_x
    mid_z before archive
}
ingress > mid_x
mid_y > archive
mid_z
"#;
        let canvas = AstBuilder::new().build(input).unwrap();
        let graph = LayeredGraph::build(&canvas);

        let ingress = &graph.nodes["ingress"];
        let mid_x = &graph.nodes["mid_x"];
        let mid_y = &graph.nodes["mid_y"];
        let mid_z = &graph.nodes["mid_z"];
        let archive = &graph.nodes["archive"];

        assert!(ingress.y < mid_x.y, "first ingress must sit above mid tier");
        assert_eq!(mid_x.y, mid_y.y, "aligned mid nodes must share y coordinate in TD");
        assert_eq!(mid_y.y, mid_z.y, "aligned mid nodes must share y coordinate in TD");
        assert!(mid_x.y < archive.y, "last archive must sit below mid tier");

        // Lateral ordering in TD: west mid_y (leftmost) < mid_z < east mid_x (rightmost)
        assert!(mid_y.x < mid_z.x, "west mid_y must sit left of mid_z");
        assert!(mid_z.x < mid_x.x, "east mid_x must sit right of mid_z");
    }

    #[test]
    fn test_layered_dag_declarative_layout_hints_lr_compass() {
        let input = r#"
visualizer layered
layout {
    direction: lr
    west ingress
    east archive
    align top_svc, bot_svc
    north top_svc
    south bot_svc
}
ingress > top_svc > archive
ingress > bot_svc > archive
"#;
        let canvas = AstBuilder::new().build(input).unwrap();
        let graph = LayeredGraph::build(&canvas);

        let ingress = &graph.nodes["ingress"];
        let top_svc = &graph.nodes["top_svc"];
        let bot_svc = &graph.nodes["bot_svc"];
        let archive = &graph.nodes["archive"];

        assert!(ingress.x < top_svc.x, "west ingress must be leftmost in LR");
        assert!(top_svc.x < archive.x, "east archive must be rightmost in LR");
        assert_eq!(top_svc.x, bot_svc.x, "aligned nodes must share x in LR");
        assert!(top_svc.y < bot_svc.y, "north top_svc must sit above south bot_svc in LR");
    }

    #[test]
    fn test_layered_dag_group_scoped_layout_ignores_external_root_node() {
        let input = r#"
visualizer layered
a
{Services
    a > b, c
    layout {
        adjacent a, c, b
        west c
    }
}
"#;
        let canvas = AstBuilder::new().build(input).unwrap();
        let graph = LayeredGraph::build(&canvas);

        let a = &graph.nodes["a"];
        let b = &graph.nodes["b"];
        let c = &graph.nodes["c"];

        // 'a' is outside Services, so Services's `adjacent a, c, b` filters to `adjacent c, b`
        assert!(a.y < b.y && a.y < c.y, "root node 'a' must remain above group Services");
        assert_eq!(b.y, c.y, "b and c inside Services should share rank");
        assert!(c.x < b.x, "west c / adjacent c, b must place c left of b inside Services");
    }

    #[test]
    fn test_layered_dag_chain_with_east_bottom_and_together() {
        let input = r#"
a>b>c>d

layout {
    east a
    bottom d
    together c,b
}
"#;
        let canvas = AstBuilder::new().build(input).unwrap();
        let graph = LayeredGraph::build(&canvas);

        let a = &graph.nodes["a"];
        let b = &graph.nodes["b"];
        let c = &graph.nodes["c"];
        let d = &graph.nodes["d"];

        // b and c must be pulled together onto the same rank
        assert_eq!(b.y, c.y, "together c,b must place b and c on the same horizontal tier");
        assert_ne!(b.x, c.x, "together c,b must sit side-by-side without overlapping");
        // a must sit on the east (right) side, clearly right of the centered trunk / left sibling
        let min_bc_x = b.x.min(c.x);
        assert!(a.x > min_bc_x, "east a must sit on the east wall right of the leftmost mid node");
        // d must sit at the bottom
        assert!(a.y < b.y && b.y < d.y, "bottom d must sit below b/c and a above b/c");
    }

    #[test]
    fn test_layered_dag_upward_and_side_edge_ports_match_layout() {
        let input = r#"
visualizer layered
define dude(width=80, height=60) {
  rectangle(x=0, y=0, w=80, h=60)
}
define auto(width=60, height=32) {
  rectangle(x=0, y=0, w=60, h=32)
}
dude Alice > dude Bob; Calls auto
auto Taxi > auto Bus
Alice > Taxi; Takes ride
layout {
    adjacent Taxi, Bob
    south Alice
    adjacent Bus, Taxi
}
"#;
        let canvas = AstBuilder::new().build(input).unwrap();
        let graph = LayeredGraph::build(&canvas);

        let alice = &graph.nodes["Alice"];
        let taxi = &graph.nodes["Taxi"];
        let bob = &graph.nodes["Bob"];
        let bus = &graph.nodes["Bus"];

        // Alice is south (below Taxi & Bob)
        assert!(alice.y > taxi.y && alice.y > bob.y);

        // Edge Alice -> Taxi must exit Alice's NORTH side and enter Taxi's SOUTH side
        let e_at = graph.edges.iter().find(|e| e.from == "Alice" && e.to == "Taxi").expect("Alice->Taxi");
        let start_at = e_at.points.first().unwrap();
        let end_at = e_at.points.last().unwrap();
        assert!((start_at.1 - alice.y).abs() < 0.5, "Alice->Taxi must exit Alice NORTH side: got {:?} vs alice.y={}", start_at, alice.y);
        assert!((end_at.1 - (taxi.y + taxi.height)).abs() < 0.5, "Alice->Taxi must enter Taxi SOUTH side: got {:?} vs taxi.bottom={}", end_at, taxi.y + taxi.height);

        // Edge Alice -> Bob must exit Alice's NORTH side, enter Bob's SOUTH side, and keep clean label "Calls auto"
        let e_ab = graph.edges.iter().find(|e| e.from == "Alice" && e.to == "Bob").expect("Alice->Bob");
        assert_eq!(e_ab.label.as_deref(), Some("Calls auto"), "Unquoted '; Calls auto' must not rewrite custom shape name");
        let start_ab = e_ab.points.first().unwrap();
        let end_ab = e_ab.points.last().unwrap();
        assert!((start_ab.1 - alice.y).abs() < 0.5, "Alice->Bob must exit Alice NORTH side");
        assert!((end_ab.1 - (bob.y + bob.height)).abs() < 0.5, "Alice->Bob must enter Bob SOUTH side");

        // Edge Taxi -> Bus (same rank, Bus left of Taxi) must exit Taxi WEST side and enter Bus EAST side
        let e_tb = graph.edges.iter().find(|e| e.from == "Taxi" && e.to == "Bus").expect("Taxi->Bus");
        let start_tb = e_tb.points.first().unwrap();
        let end_tb = e_tb.points.last().unwrap();
        assert!((start_tb.0 - taxi.x).abs() < 0.5, "Taxi->Bus must exit Taxi WEST side");
        assert!((end_tb.0 - (bus.x + bus.width)).abs() < 0.5, "Taxi->Bus must enter Bus EAST side");
    }

    #[test]
    fn test_layered_dag_parenthesized_list_does_not_create_visible_group() {
        let canvas = AstBuilder::new().build("a > (b, c, d)").unwrap();
        let graph = LayeredGraph::build(&canvas);
        assert!(
            graph.groups.is_empty(),
            "Parenthesized list a > (b, c, d) must NOT create a visible group box, got: {:?}",
            graph.groups.iter().map(|g| &g.name).collect::<Vec<_>>()
        );
        assert_eq!(graph.nodes.len(), 4);
        assert_eq!(graph.edges.len(), 3);
    }
}
