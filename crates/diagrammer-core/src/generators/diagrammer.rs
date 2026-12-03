use super::Generator;
use crate::ast::{
    AllowedDefaults, EdgeRef, GraphCanvas, GraphGroup, GraphObject, LayoutConfig, LayoutConstraint,
    NodeShapeBody, OrderRelation,
};
use std::collections::{HashMap, HashSet};

pub struct DiagrammerGenerator;

impl Generator for DiagrammerGenerator {
    fn generate(&self, canvas: &GraphCanvas) -> String {
        Self::generate_diagrammer(canvas)
    }
}

impl DiagrammerGenerator {
    pub fn generate_diagrammer(canvas: &GraphCanvas) -> String {
        let mut out = String::new();

        // Build variables maps
        let mut vars_map: HashMap<String, String> = HashMap::new();
        if let Some(ref pc) = canvas.parsing_context {
            vars_map = pc.variables.clone();
        }
        let mut color_to_var: HashMap<String, String> = HashMap::new();
        for (k, v) in &vars_map {
            color_to_var.insert(v.to_lowercase(), k.clone());
        }

        // 1. Top-level directives
        if let Some(ref vis) = canvas.visualizer {
            out.push_str(&format!("visualizer {}\n", vis));
        }
        if let Some(ref dir) = canvas.direction {
            if crate::ast::is_landscape_direction(Some(dir)) {
                out.push_str("LANDSCAPE\n");
            } else {
                out.push_str("PORTRAIT\n");
            }
        }
        if let Some(ref s) = canvas.start {
            out.push_str(&format!("START {}\n", s));
        }
        if let Some(ref sh) = canvas.shape {
            out.push_str(&format!("SHAPE {}\n", sh));
        }
        if let Some(ref dbg) = canvas.debug {
            out.push_str(&format!("DEBUG {}\n", dbg));
        }

        // 2. Emit variable definitions BEFORE global defaults so defaults can reference $(var)
        if !vars_map.is_empty() {
            let mut sorted_vars: Vec<(&String, &String)> = vars_map.iter().collect();
            sorted_vars.sort_by_key(|(k, _)| *k);
            for (k, v) in sorted_vars {
                out.push_str(&format!("$({}:{})\n", k, v));
            }
        }

        // 3. Global defaults
        if let Some(ref ec) = canvas.defaults.edgecolor {
            out.push_str(&format!("EDGE COLOR {}\n", Self::format_color(ec, &color_to_var)));
        }
        if let Some(ref etc) = canvas.defaults.edgetextcolor {
            out.push_str(&format!("EDGE TEXTCOLOR {}\n", Self::format_color(etc, &color_to_var)));
        }
        if let Some(ref vc) = canvas.defaults.vertexcolor {
            out.push_str(&format!("VERTEX COLOR {}\n", Self::format_color(vc, &color_to_var)));
        }
        if let Some(ref vtc) = canvas.defaults.vertextextcolor {
            out.push_str(&format!("VERTEX TEXTCOLOR {}\n", Self::format_color(vtc, &color_to_var)));
        }
        if let Some(ref gc) = canvas.defaults.groupcolor {
            out.push_str(&format!("GROUP COLOR {}\n", Self::format_color(gc, &color_to_var)));
        }

        // 4. Equal directive if present
        if !canvas.equal.is_empty() {
            let eq_names: Vec<String> = canvas.equal.iter().map(|o| o.get_name().to_string()).collect();
            out.push_str(&format!("EQUAL {}\n", eq_names.join(", ")));
        }

        // Add a blank line if we had header directives
        if !out.is_empty() && !out.ends_with("\n\n") {
            out.push('\n');
        }

        // 5. Theme configuration block
        if let Some(ref theme) = canvas.theme {
            out.push_str("theme {\n");
            if let Some(ref f) = theme.font {
                out.push_str(&format!("    font: \"{}\";\n", f));
            }
            if let Some(ref fs) = theme.fontsize {
                out.push_str(&format!("    fontsize: {};\n", fs));
            }
            if let Some(ref c) = theme.color {
                out.push_str(&format!("    color: {};\n", c));
            }
            if let Some(ref bg) = theme.background {
                out.push_str(&format!("    background: {};\n", bg));
            }
            if let Some(ref vc) = theme.vertexcolor {
                out.push_str(&format!("    vertexcolor: {};\n", vc));
            }
            if let Some(ref vtc) = theme.vertextextcolor {
                out.push_str(&format!("    vertextextcolor: {};\n", vtc));
            }
            if let Some(ref ec) = theme.edgecolor {
                out.push_str(&format!("    edgecolor: {};\n", ec));
            }
            if let Some(ref etc) = theme.edgetextcolor {
                out.push_str(&format!("    edgetextcolor: {};\n", etc));
            }
            if let Some(ref gc) = theme.groupcolor {
                out.push_str(&format!("    groupcolor: {};\n", gc));
            }
            let mut sorted_props: Vec<_> = theme.properties.iter().collect();
            sorted_props.sort_by_key(|(k, _)| *k);
            for (k, v) in sorted_props {
                out.push_str(&format!("    {}: {};\n", k, v));
            }
            out.push_str("}\n\n");
        }

        // 6. Layout configuration block
        if let Some(ref layout) = canvas.layout {
            Self::format_layout_block(layout, 0, &mut out);
            out.push('\n');
        }

        // 7. Custom shape definitions
        let mut sorted_shapes: Vec<_> = canvas.type_registry.shapes.values().collect();
        sorted_shapes.sort_by_key(|s| &s.name);
        for template in sorted_shapes {
            let params = match (template.width, template.height) {
                (Some(w), Some(h)) => format!("(width={}, height={}) ", w, h),
                (Some(w), None) => format!("(width={}) ", w),
                (None, Some(h)) => format!("(height={}) ", h),
                (None, None) => String::new(),
            };
            out.push_str(&format!("define {} {}{{\n", template.name, params));
            match &template.body {
                NodeShapeBody::Svg(svg) => {
                    out.push_str(&format!("    {}\n", svg.trim()));
                }
                NodeShapeBody::Primitives(prims) => {
                    for p in prims {
                        let mut sorted_attrs: Vec<_> = p.attributes.iter().collect();
                        sorted_attrs.sort_by_key(|(k, _)| *k);
                        let attrs = sorted_attrs
                            .iter()
                            .map(|(k, v)| format!("{}={}", k, v))
                            .collect::<Vec<_>>()
                            .join(", ");
                        out.push_str(&format!("    {}({});\n", p.kind, attrs));
                    }
                }
            }
            if let Some(b) = template.bounds {
                out.push_str(&format!(
                    "    bounds(x={}, y={}, width={}, height={})\n",
                    b.x, b.y, b.width, b.height
                ));
            }
            if let Some(tb) = template.textbox {
                out.push_str(&format!(
                    "    textbox(x={}, y={}, width={}, height={})\n",
                    tb.x, tb.y, tb.width, tb.height
                ));
            }
            if let Some(deg) = template.rotate {
                out.push_str(&format!("    rotate({})\n", deg));
            }
            if !template.ports.is_empty() {
                let mut sorted_ports: Vec<_> = template.ports.iter().collect();
                sorted_ports.sort_by_key(|(k, _)| *k);
                out.push_str("    ports {\n");
                for (dir, pt) in sorted_ports {
                    out.push_str(&format!("        {} (x={}, y={})\n", dir, pt.x, pt.y));
                }
                out.push_str("    }\n");
            }
            if let Some(ref sub) = template.substitute {
                out.push_str("    substitute {\n");
                if let Some(ref sh) = sub.shape {
                    out.push_str(&format!("        shape {}\n", sh));
                }
                if let Some(ref txt) = sub.text {
                    out.push_str(&format!("        text \"{}\"\n", txt.replace('"', "\\\"")));
                }
                if sub.color.is_some() || sub.textcolor.is_some() || sub.style.is_some() {
                    out.push_str("        theme {\n");
                    if let Some(ref c) = sub.color {
                        out.push_str(&format!("            color {}\n", c));
                    }
                    if let Some(ref tc) = sub.textcolor {
                        out.push_str(&format!("            textcolor {}\n", tc));
                    }
                    if let Some(ref st) = sub.style {
                        out.push_str(&format!("            style {}\n", st));
                    }
                    out.push_str("        }\n");
                }
                out.push_str("    }\n");
            }
            out.push_str("}\n\n");
        }

        // 8. Custom operator definitions
        let mut sorted_ops: Vec<_> = canvas.type_registry.operators.values().collect();
        sorted_ops.sort_by_key(|op| &op.symbol);
        for op in sorted_ops {
            out.push_str(&format!("define operator {} {{\n", op.symbol));
            if let Some(ref t) = op.edge_type {
                out.push_str(&format!("    type: {};\n", t));
            }
            if let Some(ref s) = op.style {
                out.push_str(&format!("    style: {};\n", s));
            }
            if let Some(ref c) = op.color {
                out.push_str(&format!("    color: {};\n", Self::format_color(c, &color_to_var)));
            }
            if let Some(ref a) = op.action {
                out.push_str(&format!("    action: {};\n", a));
            }
            if let Some(ref ah) = op.arrowhead {
                out.push_str(&format!("    arrowhead: {};\n", ah.shape));
            }
            out.push_str("}\n\n");
        }

        // 9. Includes
        for inc in &canvas.includes {
            out.push_str(&format!("include \"{}\"\n", inc));
        }
        if !canvas.includes.is_empty() {
            out.push('\n');
        }

        // 10. Canvas objects (Groups, Vertices, Edges)
        let mut vertex_to_group: HashMap<String, (String, usize)> = HashMap::new();
        for (top_idx, obj) in canvas.objects.iter().enumerate() {
            Self::collect_vertex_group_owners(std::slice::from_ref(obj), None, top_idx, &mut vertex_to_group);
        }
        // Reconstruct group parent for edges that lost `#[serde(skip)] parent` across JSON roundtrip:
        // edges declared inside a group are pushed to `canvas.objects` BEFORE their enclosing group closes.
        let mut inferred_edge_parents: HashMap<String, String> = HashMap::new();
        for (edge_idx, obj) in canvas.objects.iter().enumerate() {
            if let GraphObject::Edge { edge } = obj {
                if edge.parent.is_none() {
                    if let (Some((gl, gl_top_idx)), Some((gr, _))) =
                        (vertex_to_group.get(&edge.left), vertex_to_group.get(&edge.right))
                    {
                        if gl == gr && edge_idx < *gl_top_idx {
                            inferred_edge_parents.insert(Self::edge_id(edge), gl.clone());
                        }
                    }
                }
            }
        }
        let all_edges = canvas.get_edges();
        let mut handled_edges = HashSet::new();
        Self::format_objects(
            &canvas.objects,
            &canvas.root_vertices,
            &all_edges,
            &inferred_edge_parents,
            None,
            None,
            &canvas.defaults,
            canvas.shape.as_deref(),
            &color_to_var,
            &mut handled_edges,
            0,
            &mut out,
        );

        out
    }

    fn collect_vertex_group_owners(
        objects: &[GraphObject],
        enclosing_group: Option<&str>,
        top_level_idx: usize,
        out: &mut HashMap<String, (String, usize)>,
    ) {
        for obj in objects {
            match obj {
                GraphObject::Group(grp) => {
                    let next_owner = if !grp.is_inner_graph && !grp.name.is_empty() {
                        Some(grp.name.as_str())
                    } else {
                        enclosing_group
                    };
                    Self::collect_vertex_group_owners(&grp.objects, next_owner, top_level_idx, out);
                }
                GraphObject::Vertex(v) => {
                    if let Some(owner) = enclosing_group {
                        out.entry(v.name.clone())
                            .or_insert_with(|| (owner.to_string(), top_level_idx));
                    }
                }
                GraphObject::VertexRef { vertex } => {
                    if let Some(owner) = enclosing_group {
                        out.entry(vertex.name.clone())
                            .or_insert_with(|| (owner.to_string(), top_level_idx));
                    }
                }
                _ => {}
            }
        }
    }

    fn effective_edge_parent<'a>(
        edge: &'a EdgeRef,
        inferred_edge_parents: &'a HashMap<String, String>,
    ) -> Option<&'a str> {
        if let Some(ref p) = edge.parent {
            return Some(p.as_str());
        }
        inferred_edge_parents
            .get(&Self::edge_id(edge))
            .map(|s| s.as_str())
    }

    fn format_color(color: &str, color_to_var: &HashMap<String, String>) -> String {
        let trimmed = color.trim();
        if trimmed.starts_with("$(") {
            return trimmed.to_string();
        }
        if let Some(var_name) = color_to_var.get(&trimmed.to_lowercase()) {
            return format!("$({})", var_name);
        }
        trimmed.to_string()
    }

    fn format_objects(
        objects: &[GraphObject],
        root_vertices: &[GraphObject],
        all_edges: &[&EdgeRef],
        vertex_to_group: &HashMap<String, String>,
        current_group: Option<&str>,
        active_scope: Option<&str>,
        defaults: &AllowedDefaults,
        default_shape: Option<&str>,
        color_to_var: &HashMap<String, String>,
        handled_edges: &mut HashSet<String>,
        indent_level: usize,
        out: &mut String,
    ) {
        let pad = "    ".repeat(indent_level);

        // Collect names of all nodes connected by ANY edge in the graph
        let mut edge_connected_nodes = HashSet::new();
        for edge in all_edges {
            edge_connected_nodes.insert(edge.left.clone());
            edge_connected_nodes.insert(edge.right.clone());
        }

        for obj in objects {
            match obj {
                GraphObject::Group(grp) => {
                    if grp.is_inner_graph {
                        // Check if this is a target list: e.g. Input > (Pass, Fail)
                        let inner_edges: Vec<&&EdgeRef> = all_edges
                            .iter()
                            .filter(|e| e.parent.as_deref() == Some(&grp.name))
                            .collect();

                        let is_target_list = !inner_edges.is_empty()
                            && inner_edges.iter().all(|e| {
                                e.left == inner_edges[0].left
                                    && e.edge_type == inner_edges[0].edge_type
                                    && e.color == inner_edges[0].color
                            })
                            && grp.objects.iter().all(|o| match o {
                                GraphObject::Vertex(_) | GraphObject::VertexRef { .. } => true,
                                _ => false,
                            });

                        if is_target_list {
                            let first_edge = inner_edges[0];
                            let targets: Vec<String> = inner_edges
                                .iter()
                                .map(|e| {
                                    handled_edges.insert(Self::edge_id(e));
                                    e.right.clone()
                                })
                                .collect();

                            out.push_str(&pad);
                            out.push_str(&first_edge.left);
                            out.push(' ');
                            out.push_str(&first_edge.edge_type);
                            if let Some(ref c) = first_edge.color {
                                let formatted_c = Self::format_color(c, color_to_var);
                                out.push(' ');
                                out.push_str(&formatted_c);
                            }
                            out.push_str(" (");
                            out.push_str(&targets.join(", "));
                            out.push(')');
                            if let Some(ref lbl) = first_edge.label {
                                out.push_str("; ");
                                out.push_str(lbl);
                            }
                            out.push('\n');
                            continue;
                        }

                        // Otherwise format as parenthesized inner graph
                        out.push_str(&pad);
                        out.push_str("(\n");
                        Self::format_objects(
                            &grp.objects,
                            &grp.root_vertices,
                            all_edges,
                            vertex_to_group,
                            Some(&grp.name),
                            active_scope,
                            defaults,
                            default_shape,
                            color_to_var,
                            handled_edges,
                            indent_level + 1,
                            out,
                        );
                        out.push_str(&pad);
                        out.push_str(")\n\n");
                    } else {
                        Self::format_group(
                            grp,
                            all_edges,
                            vertex_to_group,
                            active_scope,
                            defaults,
                            default_shape,
                            color_to_var,
                            handled_edges,
                            indent_level,
                            out,
                        );
                    }
                }
                GraphObject::Vertex(v) => {
                    let (rv_color, rv_textcolor, rv_shape, rv_style, rv_label, rv_image, rv_url) = root_vertices.iter().find_map(|rv| match rv {
                        GraphObject::Vertex(root_v) if root_v.name == v.name => Some((
                            root_v.color.as_deref(),
                            root_v.textcolor.as_deref(),
                            root_v.shape.as_deref(),
                            root_v.style.as_deref(),
                            root_v.label.as_deref(),
                            root_v.image.as_deref(),
                            root_v.url.as_deref(),
                        )),
                        GraphObject::VertexRef { vertex } if vertex.name == v.name => Some((
                            vertex.color.as_deref(),
                            vertex.textcolor.as_deref(),
                            vertex.shape.as_deref(),
                            vertex.style.as_deref(),
                            vertex.label.as_deref(),
                            vertex.image.as_deref(),
                            vertex.url.as_deref(),
                        )),
                        _ => None,
                    }).unwrap_or((None, None, None, None, None, None, None));
                    let eff_color = v.color.as_deref().or(rv_color);
                    let eff_textcolor = v.textcolor.as_deref().or(rv_textcolor);
                    let eff_shape = v.shape.as_deref().or(rv_shape);
                    let eff_style = v.style.as_deref().or(rv_style);
                    let eff_label = v.label.as_deref().or(rv_label);
                    let eff_image = v.image.as_deref().or(rv_image);
                    let eff_url = v.url.as_deref().or(rv_url);

                    let has_custom_color = match (eff_color, &defaults.vertexcolor) {
                        (Some(c), Some(dc)) => !c.eq_ignore_ascii_case(dc),
                        (Some(_), None) => true,
                        (None, _) => false,
                    };
                    let has_custom_textcolor = match (eff_textcolor, &defaults.vertextextcolor) {
                        (Some(tc), Some(dtc)) => !tc.eq_ignore_ascii_case(dtc),
                        (Some(_), None) => true,
                        (None, _) => false,
                    };
                    let has_custom_shape = match (eff_shape, default_shape) {
                        (Some(s), _) if s.eq_ignore_ascii_case(&v.name) => false,
                        (Some(s), Some(ds)) => !s.eq_ignore_ascii_case(ds),
                        (Some(_), None) => true,
                        (None, _) => false,
                    };
                    let has_custom_attrs = has_custom_shape
                        || eff_style.is_some()
                        || has_custom_color
                        || has_custom_textcolor
                        || eff_label.is_some()
                        || eff_image.is_some()
                        || eff_url.is_some();

                    if has_custom_attrs || !edge_connected_nodes.contains(&v.name) {
                        let display_name = if let Some(scope) = active_scope {
                            v.name.strip_prefix(scope).unwrap_or(&v.name)
                        } else {
                            &v.name
                        };
                        // Avoid redundant label if it equals display_name
                        let label = match eff_label {
                            Some(lbl) if lbl == display_name => None,
                            other => other,
                        };

                        out.push_str(&pad);
                        Self::format_vertex_decl(
                            display_name,
                            eff_style,
                            eff_shape,
                            if has_custom_color { eff_color } else { None },
                            if has_custom_textcolor { eff_textcolor } else { None },
                            eff_image,
                            label,
                            eff_url,
                            color_to_var,
                            out,
                        );
                        out.push('\n');
                    }
                }
                GraphObject::VertexRef { vertex } => {
                    let (rv_color, rv_textcolor, rv_shape, rv_style, rv_label, rv_image, rv_url) = root_vertices.iter().find_map(|rv| match rv {
                        GraphObject::Vertex(root_v) if root_v.name == vertex.name => Some((
                            root_v.color.as_deref(),
                            root_v.textcolor.as_deref(),
                            root_v.shape.as_deref(),
                            root_v.style.as_deref(),
                            root_v.label.as_deref(),
                            root_v.image.as_deref(),
                            root_v.url.as_deref(),
                        )),
                        GraphObject::VertexRef { vertex: root_ref } if root_ref.name == vertex.name => Some((
                            root_ref.color.as_deref(),
                            root_ref.textcolor.as_deref(),
                            root_ref.shape.as_deref(),
                            root_ref.style.as_deref(),
                            root_ref.label.as_deref(),
                            root_ref.image.as_deref(),
                            root_ref.url.as_deref(),
                        )),
                        _ => None,
                    }).unwrap_or((None, None, None, None, None, None, None));
                    let eff_color = vertex.color.as_deref().or(rv_color);
                    let eff_textcolor = vertex.textcolor.as_deref().or(rv_textcolor);
                    let eff_shape = vertex.shape.as_deref().or(rv_shape);
                    let eff_style = vertex.style.as_deref().or(rv_style);
                    let eff_label = vertex.label.as_deref().or(rv_label);
                    let eff_image = vertex.image.as_deref().or(rv_image);
                    let eff_url = vertex.url.as_deref().or(rv_url);

                    let has_custom_color = match (eff_color, &defaults.vertexcolor) {
                        (Some(c), Some(dc)) => !c.eq_ignore_ascii_case(dc),
                        (Some(_), None) => true,
                        (None, _) => false,
                    };
                    let has_custom_textcolor = match (eff_textcolor, &defaults.vertextextcolor) {
                        (Some(tc), Some(dtc)) => !tc.eq_ignore_ascii_case(dtc),
                        (Some(_), None) => true,
                        (None, _) => false,
                    };
                    let has_custom_shape = match (eff_shape, default_shape) {
                        (Some(s), _) if s.eq_ignore_ascii_case(&vertex.name) => false,
                        (Some(s), Some(ds)) => !s.eq_ignore_ascii_case(ds),
                        (Some(_), None) => true,
                        (None, _) => false,
                    };
                    let has_custom_attrs = has_custom_shape
                        || eff_style.is_some()
                        || has_custom_color
                        || has_custom_textcolor
                        || eff_label.is_some()
                        || eff_image.is_some()
                        || eff_url.is_some();

                    if has_custom_attrs || !edge_connected_nodes.contains(&vertex.name) {
                        let display_name = if let Some(scope) = active_scope {
                            vertex.name.strip_prefix(scope).unwrap_or(&vertex.name)
                        } else {
                            &vertex.name
                        };
                        let label = match eff_label {
                            Some(lbl) if lbl == display_name => None,
                            other => other,
                        };

                        out.push_str(&pad);
                        Self::format_vertex_decl(
                            display_name,
                            eff_style,
                            eff_shape,
                            if has_custom_color { eff_color } else { None },
                            if has_custom_textcolor { eff_textcolor } else { None },
                            eff_image,
                            label,
                            eff_url,
                            color_to_var,
                            out,
                        );
                        out.push('\n');
                    }
                }
                GraphObject::Edge { edge } => {
                    let eid = Self::edge_id(edge);
                    if !handled_edges.contains(&eid) {
                        if Self::effective_edge_parent(edge, vertex_to_group) == current_group {
                            handled_edges.insert(eid);
                            out.push_str(&pad);
                            Self::format_edge(edge, defaults, color_to_var, out);
                            out.push('\n');
                        }
                    }
                }
                GraphObject::Reference(_) => {}
            }
        }

        // Emit edges whose parent matches this group and were stored at top-level
        if let Some(grp_name) = current_group {
            for edge in all_edges {
                let eid = Self::edge_id(edge);
                if !handled_edges.contains(&eid) && Self::effective_edge_parent(edge, vertex_to_group) == Some(grp_name) {
                    handled_edges.insert(eid);
                    out.push_str(&pad);
                    Self::format_edge(edge, defaults, color_to_var, out);
                    out.push('\n');
                }
            }
        }
    }

    fn edge_id(edge: &EdgeRef) -> String {
        format!(
            "{}:{}:{}:{}:{}:{}",
            edge.left,
            edge.edge_type,
            edge.right,
            edge.color.as_deref().unwrap_or(""),
            edge.label.as_deref().unwrap_or(""),
            edge.parent.as_deref().unwrap_or("")
        )
    }

    fn format_group(
        grp: &GraphGroup,
        all_edges: &[&EdgeRef],
        vertex_to_group: &HashMap<String, String>,
        parent_scope: Option<&str>,
        parent_defaults: &AllowedDefaults,
        parent_shape: Option<&str>,
        color_to_var: &HashMap<String, String>,
        handled_edges: &mut HashSet<String>,
        indent_level: usize,
        out: &mut String,
    ) {
        let pad = "    ".repeat(indent_level);

        // Handle GraphLoop pseudo_type (while ... end while, do ... until)
        if grp.pseudo_type == "GraphLoop" {
            let label = grp.label.as_deref().unwrap_or("").trim();
            let is_until = label.to_lowercase().starts_with("until");
            if is_until {
                out.push_str(&pad);
                out.push_str("do\n");
            } else {
                out.push_str(&pad);
                if label.is_empty() {
                    out.push_str("while\n");
                } else if label.to_lowercase().starts_with("while") {
                    out.push_str(label);
                    out.push('\n');
                } else {
                    out.push_str(&format!("while {}\n", label));
                }
            }

            // Format inner objects
            Self::format_objects(
                &grp.objects,
                &grp.root_vertices,
                all_edges,
                vertex_to_group,
                Some(&grp.name),
                parent_scope,
                parent_defaults,
                parent_shape,
                color_to_var,
                handled_edges,
                indent_level + 1,
                out,
            );

            out.push_str(&pad);
            if is_until {
                out.push_str(label);
                out.push_str("\n\n");
            } else {
                out.push_str("end while\n\n");
            }
            return;
        }

        // Handle GraphConditional pseudo_type (if ... then, elseif ... then, else, endif)
        if grp.pseudo_type == "GraphConditional" {
            let cond_kind = grp.conditional.as_deref().unwrap_or("if");
            let label = grp.label.as_deref().unwrap_or("").trim();
            out.push_str(&pad);
            match cond_kind {
                "if" => {
                    out.push_str(&format!("if {} then\n", label));
                }
                "elseif" => {
                    out.push_str(&format!("elseif {} then\n", label));
                }
                "else" => {
                    out.push_str("else\n");
                }
                "endif" => {
                    out.push_str("endif\n\n");
                    return;
                }
                _ => {
                    out.push_str(&format!("if {} then\n", label));
                }
            }

            // Format inner objects
            Self::format_objects(
                &grp.objects,
                &grp.root_vertices,
                all_edges,
                vertex_to_group,
                Some(&grp.name),
                parent_scope,
                parent_defaults,
                parent_shape,
                color_to_var,
                handled_edges,
                indent_level + 1,
                out,
            );
            return;
        }

        // Check if group is referenced by edges
        let is_referenced = all_edges
            .iter()
            .any(|e| e.left == grp.name || e.right == grp.name);

        let safe_name = if !grp.name.is_empty() && grp.name.chars().all(|c| c.is_ascii_digit()) {
            if is_referenced {
                format!("Group_{}", grp.name)
            } else {
                String::new()
            }
        } else {
            grp.name.clone()
        };

        let has_custom_color = match (&grp.color, &parent_defaults.groupcolor) {
            (Some(c), Some(gc)) => !c.eq_ignore_ascii_case(gc),
            (Some(_), None) => true,
            (None, _) => false,
        };

        out.push_str(&pad);
        out.push('{');
        if grp.is_scoped {
            out.push('!');
        }
        if !safe_name.is_empty() {
            out.push_str(&safe_name);
        }
        if has_custom_color {
            if let Some(ref c) = grp.color {
                let formatted_c = Self::format_color(c, color_to_var);
                if !safe_name.is_empty() {
                    out.push(' ');
                }
                out.push_str(&formatted_c);
            }
        }
        if let Some(ref l) = grp.label {
            if l != &grp.name {
                out.push_str("; ");
                out.push_str(l);
            }
        }
        out.push('\n');

        let inner_pad = "    ".repeat(indent_level + 1);

        // Group visualizer if specified
        if let Some(ref vis) = grp.visualizer {
            out.push_str(&inner_pad);
            out.push_str(&format!("visualizer {}\n", vis));
        }

        // Merge group defaults
        let mut group_defaults = parent_defaults.clone();
        if let Some(ref ec) = grp.defaults.edgecolor {
            group_defaults.edgecolor = Some(ec.clone());
            out.push_str(&inner_pad);
            out.push_str(&format!("EDGE COLOR {}\n", Self::format_color(ec, color_to_var)));
        }
        if let Some(ref etc) = grp.defaults.edgetextcolor {
            group_defaults.edgetextcolor = Some(etc.clone());
            out.push_str(&inner_pad);
            out.push_str(&format!("EDGE TEXTCOLOR {}\n", Self::format_color(etc, color_to_var)));
        }
        if let Some(ref vc) = grp.defaults.vertexcolor {
            group_defaults.vertexcolor = Some(vc.clone());
            out.push_str(&inner_pad);
            out.push_str(&format!("VERTEX COLOR {}\n", Self::format_color(vc, color_to_var)));
        }
        if let Some(ref vtc) = grp.defaults.vertextextcolor {
            group_defaults.vertextextcolor = Some(vtc.clone());
            out.push_str(&inner_pad);
            out.push_str(&format!("VERTEX TEXTCOLOR {}\n", Self::format_color(vtc, color_to_var)));
        }
        if let Some(ref gc) = grp.defaults.groupcolor {
            group_defaults.groupcolor = Some(gc.clone());
            out.push_str(&inner_pad);
            out.push_str(&format!("GROUP COLOR {}\n", Self::format_color(gc, color_to_var)));
        }

        // Group equal
        if !grp.equal.is_empty() {
            let eq_names: Vec<String> = grp.equal.iter().map(|o| o.get_name().to_string()).collect();
            out.push_str(&inner_pad);
            out.push_str(&format!("EQUAL {}\n", eq_names.join(", ")));
        }

        // Group-scoped layout block (non-recursive)
        if let Some(ref grp_layout) = grp.layout {
            Self::format_layout_block(grp_layout, indent_level + 1, out);
        }

        // Update active scope if scoped
        let current_scope = if grp.is_scoped {
            let base = parent_scope.unwrap_or("");
            Some(format!("{}{}{}!", base, if base.is_empty() { "" } else { "!" }, grp.name))
        } else {
            parent_scope.map(|s| s.to_string())
        };

        // Format inner objects
        Self::format_objects(
            &grp.objects,
            &grp.root_vertices,
            all_edges,
            vertex_to_group,
            Some(&grp.name),
            current_scope.as_deref(),
            &group_defaults,
            parent_shape,
            color_to_var,
            handled_edges,
            indent_level + 1,
            out,
        );

        out.push_str(&pad);
        out.push_str("}\n\n");
    }

    fn format_layout_block(layout: &LayoutConfig, indent_level: usize, out: &mut String) {
        let pad = "    ".repeat(indent_level);
        let inner_pad = "    ".repeat(indent_level + 1);
        out.push_str(&pad);
        out.push_str("layout {\n");
        if let Some(ref e) = layout.engine {
            out.push_str(&format!("{}engine {}\n", inner_pad, e));
        }
        if let Some(ref d) = layout.direction {
            out.push_str(&format!("{}direction {}\n", inner_pad, d));
        }
        if let Some(ref p) = layout.padding {
            out.push_str(&format!("{}padding {}\n", inner_pad, p));
        }
        if let Some(ref ns) = layout.nodesep {
            out.push_str(&format!("{}node-separation {}\n", inner_pad, ns));
        }
        if let Some(ref rs) = layout.ranksep {
            out.push_str(&format!("{}rank-separation {}\n", inner_pad, rs));
        }
        if let Some(ref es) = layout.edgesize {
            out.push_str(&format!("{}edge-size {}\n", inner_pad, es));
        }
        if let Some(ref m) = layout.margin {
            out.push_str(&format!("{}margin {}\n", inner_pad, m));
        }
        let mut sorted_props: Vec<_> = layout.properties.iter().collect();
        sorted_props.sort_by_key(|(k, _)| *k);
        for (k, v) in sorted_props {
            out.push_str(&format!("{}{} {}\n", inner_pad, k, v));
        }
        for constraint in &layout.constraints {
            out.push_str(&inner_pad);
            match constraint {
                LayoutConstraint::Order { lhs, relation, rhs } => {
                    let op = match relation {
                        OrderRelation::Before => "before",
                        OrderRelation::After => "after",
                    };
                    out.push_str(&format!("{} {} {}\n", lhs.join(", "), op, rhs.join(", ")));
                }
                LayoutConstraint::First { targets } => {
                    out.push_str(&format!("first {}\n", targets.join(", ")));
                }
                LayoutConstraint::Last { targets } => {
                    out.push_str(&format!("last {}\n", targets.join(", ")));
                }
                LayoutConstraint::Align { targets } => {
                    out.push_str(&format!("align {}\n", targets.join(", ")));
                }
                LayoutConstraint::Adjacent { targets } => {
                    out.push_str(&format!("adjacent {}\n", targets.join(", ")));
                }
                LayoutConstraint::Together { targets } => {
                    out.push_str(&format!("together {}\n", targets.join(", ")));
                }
                LayoutConstraint::Wall { wall, targets } => {
                    out.push_str(&format!("{} {}\n", wall.as_str(), targets.join(", ")));
                }
            }
        }
        out.push_str(&pad);
        out.push_str("}\n");
    }

    fn format_vertex_decl(
        name: &str,
        style: Option<&str>,
        shape: Option<&str>,
        color: Option<&str>,
        textcolor: Option<&str>,
        image: Option<&str>,
        label: Option<&str>,
        url: Option<&str>,
        color_to_var: &HashMap<String, String>,
        out: &mut String,
    ) {
        if let Some(s) = style {
            out.push_str(s);
            out.push(' ');
        }
        if let Some(sh) = shape {
            if !sh.eq_ignore_ascii_case(name) {
                out.push_str(sh);
                out.push(' ');
            }
        }
        out.push_str(name);
        if let Some(c) = color {
            let formatted_c = Self::format_color(c, color_to_var);
            out.push(' ');
            out.push_str(&formatted_c);
        }
        if let Some(img) = image {
            out.push(' ');
            out.push_str(img);
        }
        if let Some(lbl) = label {
            out.push_str("; ");
            if let Some(tc) = textcolor {
                out.push_str(&Self::format_color(tc, color_to_var));
            }
            out.push_str(lbl);
            if let Some(u) = url {
                out.push('[');
                out.push_str(u);
                out.push(']');
            }
        } else if let Some(tc) = textcolor {
            out.push_str("; ");
            out.push_str(&Self::format_color(tc, color_to_var));
            if let Some(u) = url {
                out.push('[');
                out.push_str(u);
                out.push(']');
            }
        } else if let Some(u) = url {
            out.push_str("; [");
            out.push_str(u);
            out.push(']');
        }
    }

    fn format_edge(
        edge: &crate::ast::EdgeRef,
        defaults: &AllowedDefaults,
        color_to_var: &HashMap<String, String>,
        out: &mut String,
    ) {
        // Left node and compass
        let left_name = if !edge.left.is_empty() && edge.left.chars().all(|c| c.is_ascii_digit()) {
            format!("Group_{}", edge.left)
        } else {
            edge.left.clone()
        };
        out.push_str(&left_name);
        if let Some(ref lc) = edge.lcompass {
            if !lc.starts_with(':') {
                out.push(':');
            }
            out.push_str(lc);
        }
        out.push(' ');

        // Optional tail label before operator (`a "1" > "0..*" b; contains`)
        let has_tail_or_head = edge.tail_label.is_some() || edge.head_label.is_some();
        if let Some(ref tl) = edge.tail_label {
            out.push('"');
            out.push_str(tl);
            out.push_str("\" ");
        } else if edge.head_label.is_some() {
            out.push_str("\"\" ");
        }

        // Edge type and right compass
        out.push_str(&edge.edge_type);
        if let Some(ref rc) = edge.rcompass {
            if !rc.starts_with(':') {
                out.push(':');
            }
            out.push_str(rc);
        }

        // Edge color if present and differs from default
        let has_custom_color = match (&edge.color, &defaults.edgecolor) {
            (Some(c), Some(dec)) => !c.eq_ignore_ascii_case(dec),
            (Some(_), None) => true,
            (None, _) => false,
        };
        if has_custom_color {
            if let Some(ref c) = edge.color {
                let formatted_c = Self::format_color(c, color_to_var);
                out.push(' ');
                out.push_str(&formatted_c);
            }
        }
        if has_tail_or_head {
            if let Some(ref hl) = edge.head_label {
                out.push_str(" \"");
                out.push_str(hl);
                out.push('"');
            }
        }
        out.push(' ');

        // Right node
        let right_name = if !edge.right.is_empty() && edge.right.chars().all(|c| c.is_ascii_digit()) {
            format!("Group_{}", edge.right)
        } else {
            edge.right.clone()
        };
        out.push_str(&right_name);

        // Edge label, textcolor, and url if present
        if let Some(ref lbl) = edge.label {
            out.push_str("; ");
            if let Some(ref etc) = edge.textcolor {
                let has_custom_etc = match &defaults.edgetextcolor {
                    Some(detc) => !etc.eq_ignore_ascii_case(detc),
                    None => true,
                };
                if has_custom_etc {
                    out.push_str(&Self::format_color(etc, color_to_var));
                }
            }
            out.push_str(lbl);
            if let Some(ref u) = edge.url {
                out.push('[');
                out.push_str(u);
                out.push(']');
            }
        } else if let Some(ref etc) = edge.textcolor {
            let has_custom_etc = match &defaults.edgetextcolor {
                Some(detc) => !etc.eq_ignore_ascii_case(detc),
                None => true,
            };
            if has_custom_etc {
                out.push_str("; ");
                out.push_str(&Self::format_color(etc, color_to_var));
                if let Some(ref u) = edge.url {
                    out.push('[');
                    out.push_str(u);
                    out.push(']');
                }
            } else if let Some(ref u) = edge.url {
                out.push_str("; [");
                out.push_str(u);
                out.push(']');
            }
        } else if let Some(ref u) = edge.url {
            out.push_str("; [");
            out.push_str(u);
            out.push(']');
        }
    }
}
