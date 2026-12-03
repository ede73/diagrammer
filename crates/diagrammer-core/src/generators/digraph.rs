//! LEGACY / OBSOLETE: Graphviz DOT text transpiler.
//!
//! Kept for CLI DOT transpilation (`./diagrammer dot`) only; browser Emscripten
//! Graphviz rendering (`viz.js` / `full.render.js`) and Web UI support have been
//! removed. Prefer Diagrammer's native pure-Rust layout engines (`layered`,
//! `flowchart`, `state`, `native_sequence`, `tree`, `radialdendrogram`, etc.).

use std::collections::BTreeMap;

use super::{Generator, OutputFormatter};
use crate::ast::{GraphCanvas, GraphGroup, GraphObject};

pub struct DiGraph;

impl Generator for DiGraph {
    fn generate(&self, canvas: &GraphCanvas) -> String {
        let mut formatter = OutputFormatter::new();

        formatter.lout("digraph {", Some(true));
        formatter.lout("compound=true;", None);
        if crate::ast::is_landscape_direction(canvas.direction.as_deref()) {
            formatter.lout("rankdir=LR;", None);
        } else {
            formatter.lout("rankdir=TD;", None);
        }

        if let Some(ref start) = canvas.start {
            // Find start vertex or forward declare
            let mut found = false;
            let default_shape = canvas.shape.as_deref();
            for obj in canvas.get_objects(false) {
                if obj.get_name() == start {
                    process_a_vertex(&mut formatter, obj, default_shape, &canvas.type_registry);
                    found = true;
                    break;
                }
            }
            if !found {
                formatter.lout(&format!("{};", start), None);
            }
            formatter.lout("//startnode setup", None);
            formatter.lout(&format!("{{rank = same;null}} {{rank = same; {}}}", start), Some(true));
            formatter.lout("null [shape=plaintext, label=\"\"];", None);
            formatter.lout(&format!("{}[shape=doublecircle];", start), None);
            formatter.lout(&format!("null->{};\n", start), None);
            formatter.dedent();
        }

        if !canvas.equal.is_empty() {
            formatter.lout("{rank=same;", Some(true));
            for eq in &canvas.equal {
                formatter.lout(&format!("{};", eq.get_name()), None);
            }
            formatter.lout("}", Some(false));
        }

        let default_shape = canvas.shape.as_deref();
        let mut cond_state = ConditionalState::default();
        for obj in canvas.get_objects(false) {
            traverse_object(&mut formatter, obj, default_shape, canvas, &mut cond_state);
        }

        formatter.lout("//links start", None);

        // Pre-compute group mappings recursively
        fn collect_groups<'a>(objs: &'a [GraphObject], map: &mut BTreeMap<&'a str, &'a GraphGroup>) {
            for obj in objs {
                if let GraphObject::Group(g) = obj {
                    map.insert(g.name.as_str(), g.as_ref());
                    collect_groups(&g.objects, map);
                }
            }
        }
        let mut groups: BTreeMap<&str, &GraphGroup> = BTreeMap::new();
        collect_groups(&canvas.objects, &mut groups);

        for edge in canvas.get_edges() {
            let mut attrs: Vec<String> = Vec::new();
            let mut lhs_name = edge.left.clone();
            let mut rhs_name = edge.right.clone();

            if let Some(ref l) = edge.label {
                if l.contains("::") {
                    let mut parts = l.splitn(2, "::");
                    let left_part = parts.next().unwrap_or("").trim();
                    let right_part = parts.next().unwrap_or("").trim();
                    attrs.push(format!("label=\"{}\"", left_part));
                    attrs.push(format!("xlabel=\"{}\"", right_part));
                } else {
                    attrs.push(format!("label=\"{}\"", l.trim()));
                }
            }

            if let Some(ref tl) = edge.tail_label {
                attrs.push(format!("taillabel=\"{}\"", tl.trim().replace('"', "\\\"")));
            }
            if let Some(ref hl) = edge.head_label {
                attrs.push(format!("headlabel=\"{}\"", hl.trim().replace('"', "\\\"")));
            }

            if let Some(ref c) = edge.color {
                attrs.push(format!("color=\"{}\"", c));
            }

            if let Some(ref tc) = edge.textcolor {
                attrs.push(format!("fontcolor=\"{}\"", tc));
            }

            if let Some(ref u) = edge.url {
                attrs.push(format!("URL=\"{}\"", u));
            }

            // Arrow tails/heads
            let left_arrow = edge.left_arrow_type();
            let right_arrow = edge.right_arrow_type();

            if left_arrow == crate::ast::ArrowType::Double {
                attrs.push("arrowtail=\"diamond\"".to_string());
            } else if left_arrow == crate::ast::ArrowType::Flat {
                attrs.push("arrowtail=\"tee\"".to_string());
            }

            if right_arrow == crate::ast::ArrowType::Double {
                attrs.push("arrowhead=\"diamond\"".to_string());
            } else if right_arrow == crate::ast::ArrowType::Flat {
                attrs.push("arrowhead=\"tee\"".to_string());
            }

            // Line type
            let lt = edge.line_type();
            if lt == "broken" {
                attrs.push("arrowhead=\"tee\"".to_string());
            } else if lt == "dashed" {
                attrs.push("style=\"dashed\"".to_string());
            } else if lt == "dotted" {
                attrs.push("style=\"dotted\"".to_string());
            } else if lt == "double" {
                attrs.push("peripheries=2".to_string());
                let c = edge.color.as_deref().unwrap_or("white");
                attrs.push(format!("color=\"{}:{}:invis\"", c, c));
            }

            // Direction
            let is_bidirectional = edge.edge_type.contains('<') && edge.edge_type.contains('>');
            let is_unidirectional = !edge.edge_type.contains('<') && !edge.edge_type.contains('>');
            let is_left_only = edge.edge_type.contains('<') && !edge.edge_type.contains('>');

            if is_bidirectional {
                attrs.push("dir=both".to_string());
            } else if is_unidirectional {
                attrs.push("dir=none".to_string());
            } else if is_left_only {
                std::mem::swap(&mut lhs_name, &mut rhs_name);
            }

            if let Some(grp) = groups.get(rhs_name.as_str()) {
                if !grp.is_inner_graph {
                    attrs.push(format!(" lhead=cluster_{}", grp.name));
                }
                if let Some(first_obj) = grp.get_flattened_vertices().first().copied().or_else(|| grp.get_objects(false).first().copied()) {
                    rhs_name = first_obj.get_name().to_string();
                }
            }

            if let Some(grp) = groups.get(lhs_name.as_str()) {
                if !grp.is_inner_graph {
                    attrs.push(format!(" ltail=cluster_{}", grp.name));
                }
                if let Some(first_obj) = grp.get_flattened_vertices().first().copied().or_else(|| grp.get_objects(false).first().copied()) {
                    lhs_name = first_obj.get_name().to_string();
                }
            }

            let mut t = String::new();
            if !attrs.is_empty() {
                attrs.sort();
                t = format!("[ {} ]", attrs.join(", "));
            }

            let lcompass = edge.lcompass.as_deref().unwrap_or("").trim();
            let rcompass = edge.rcompass.as_deref().unwrap_or("").trim();
            let ldir = if !lcompass.is_empty() {
                if lcompass.starts_with(':') { lcompass.to_string() } else { format!(":{}", lcompass) }
            } else { String::new() };
            let rdir = if !rcompass.is_empty() {
                if rcompass.starts_with(':') { rcompass.to_string() } else { format!(":{}", rcompass) }
            } else { String::new() };

            formatter.lout(&format!("{}{ldir}->{}{rdir}{t};", lhs_name, rhs_name, ldir = ldir, rdir = rdir, t = t), None);
        }

        formatter.lout("}", Some(false));
        formatter.finish()
    }
}

#[derive(Default, Debug, Clone)]
struct ConditionalFrame {
    lastexit: Option<String>,
    lastendif: Option<String>,
}

#[derive(Default, Debug)]
struct ConditionalState {
    stack: Vec<ConditionalFrame>,
}

fn traverse_object(
    formatter: &mut OutputFormatter,
    obj: &GraphObject,
    default_shape: Option<&str>,
    canvas: &GraphCanvas,
    cond_state: &mut ConditionalState,
) {
    match obj {
        GraphObject::Group(grp) => process_a_group(formatter, grp, default_shape, canvas, cond_state),
        _ => process_a_vertex(formatter, obj, default_shape, &canvas.type_registry),
    }
}

fn get_first_lhs_referred_node_from_group(canvas: &GraphCanvas, grp: &GraphGroup) -> Option<String> {
    let grp_objs: std::collections::HashSet<String> = grp.get_objects(true).iter().map(|o| o.get_name().to_string()).collect();
    for edge in canvas.get_edges() {
        if grp_objs.contains(&edge.left) {
            return Some(edge.left.clone());
        }
    }
    grp.get_objects(false).first().map(|o| o.get_name().to_string())
}

fn get_last_lhs_or_rhs_referred_node_in_group(canvas: &GraphCanvas, grp: &GraphGroup) -> Option<String> {
    let grp_objs: std::collections::HashSet<String> = grp.get_objects(true).iter().map(|o| o.get_name().to_string()).collect();
    let mut last_node = None;
    for edge in canvas.get_edges() {
        if grp_objs.contains(&edge.left) {
            last_node = Some(edge.left.clone());
        }
        if grp_objs.contains(&edge.right) {
            last_node = Some(edge.right.clone());
        }
    }
    last_node.or_else(|| grp.get_objects(false).last().map(|o| o.get_name().to_string()))
}

fn process_a_group(
    formatter: &mut OutputFormatter,
    grp: &GraphGroup,
    default_shape: Option<&str>,
    canvas: &GraphCanvas,
    cond_state: &mut ConditionalState,
) {
    formatter.lout(&format!("subgraph cluster_{} {{", grp.name), Some(true));

    if grp.is_inner_graph {
        formatter.lout("graph[ style=invis ];", None);
    }
    if let Some(ref l) = grp.label {
        formatter.lout(&format!("label=\"{}\";", l), None);
    }
    if let Some(ref c) = grp.color {
        formatter.lout("style=filled;", None);
        formatter.lout(&format!("color=\"{}\";", c), None);
    }

    for inner in grp.get_objects(false) {
        traverse_object(formatter, inner, default_shape, canvas, cond_state);
    }

    let cond_str = grp.conditional.as_deref().unwrap_or("");
    formatter.lout(&format!("}}//end of {} {}", grp.name, cond_str), Some(false));

    if let Some(ref cond) = grp.conditional {
        formatter.lout(&format!("//COND {} {}", grp.name, cond), None);
        if cond == "endif" {
            if let Some(frame) = cond_state.stack.pop() {
                if let Some(ref exit_edge) = grp.conditional_exit_edge {
                    if let (Some(lexit), Some(lendif)) = (&frame.lastexit, &frame.lastendif) {
                        formatter.lout(&format!("{}->{}[ color=red ];", lexit, lendif), None);
                        formatter.lout(&format!("{}->{};", lendif, exit_edge), None);
                    }
                }
            }
        } else {
            if cond == "if" {
                cond_state.stack.push(ConditionalFrame::default());
            }

            let exit_idx = grp.exitvertex.unwrap_or(1);
            let exit_vertex_in_conditional = format!("conditional_{}_{}", cond, exit_idx);

            if cond_state.stack.is_empty() {
                cond_state.stack.push(ConditionalFrame::default());
            }

            let frame = cond_state.stack.last_mut().unwrap();

            if frame.lastendif.is_none() {
                let last_endif = format!("conditional_endif_{}", exit_idx);
                formatter.lout(&format!("{}[ shape=circle, label=\"\", width=0.01, height=0.01 ];", last_endif), None);
                frame.lastendif = Some(last_endif);
            }
            let grp_lbl = grp.label.as_deref().unwrap_or("");
            formatter.lout(&format!("{}[ shape=diamond, fixedsize=true, width=1, height=1, label=\"{}\" ];", exit_vertex_in_conditional, grp_lbl), None);

            if cond == "if" {
                if let Some(ref entry) = grp.conditional_entry_edge {
                    formatter.lout(&format!("{}->{};", entry, exit_vertex_in_conditional), None);
                }
            }

            if let Some(ref prev_exit) = frame.lastexit {
                formatter.lout(&format!("{}->{}[ label=\"NO\", color=red ];", prev_exit, exit_vertex_in_conditional), None);
            }

            let first_node = get_first_lhs_referred_node_from_group(canvas, grp);
            let last_node = get_last_lhs_or_rhs_referred_node_in_group(canvas, grp);

            if let Some(ref first) = first_node {
                formatter.lout(
                    &format!("{exit}->{node}[ label=\"YES\", color=green, lhead=cluster_{gname} ];",
                        exit = exit_vertex_in_conditional,
                        node = first,
                        gname = grp.name
                    ),
                    None
                );
            }
            if let (Some(ref last), Some(lendif)) = (last_node, &frame.lastendif) {
                formatter.lout(&format!("{}->{}[ label=\"\" ];", last, lendif), None);
            }
            frame.lastexit = Some(exit_vertex_in_conditional);
        }
    }
}

fn process_a_vertex(
    formatter: &mut OutputFormatter,
    obj: &GraphObject,
    default_shape: Option<&str>,
    type_registry: &crate::ast::TypeRegistry,
) {
    let mut nattrs: Vec<String> = Vec::new();
    let mut styles: Vec<String> = Vec::new();

    let raw_shape_opt = obj.get_shape().or(default_shape);
    let sub_opt = raw_shape_opt.and_then(|s| type_registry.resolve_substitute(s));

    let effective_color = obj
        .get_color()
        .or_else(|| sub_opt.as_ref().and_then(|sub| sub.color.as_deref()));
    if let Some(c) = effective_color {
        nattrs.push(format!("fillcolor=\"{}\"", c));
        styles.push("filled".to_string());
    }

    if let Some(s) = obj.get_style() {
        styles.push(s.to_string());
    } else if let Some(s) = sub_opt.as_ref().and_then(|sub| sub.style.as_deref()) {
        if !styles.iter().any(|existing| existing == s) {
            styles.push(s.to_string());
        }
    }

    if let Some(url) = obj.get_url() {
        nattrs.push(format!("URL=\"{}\"", url));
    }

    let effective_textcolor = obj
        .get_textcolor()
        .or_else(|| sub_opt.as_ref().and_then(|sub| sub.textcolor.as_deref()));
    if let Some(tc) = effective_textcolor {
        nattrs.push(format!("fontcolor=\"{}\"", tc));
    }

    if !styles.is_empty() {
        if styles.iter().any(|s| s.contains("singularity")) {
            nattrs.push("shape=\"circle\"".to_string());
            nattrs.push("label=\"\"".to_string());
            nattrs.push("width=0.01".to_string());
            nattrs.push("weight=0.01".to_string());
        } else {
            styles.sort();
            styles.dedup();
            nattrs.push(format!("style=\"{}\"", styles.join(",")));
        }
    }

    if let Some(img) = obj.get_image() {
        nattrs.push(format!("image=\"icons{}\"", img));
        nattrs.push("penwidth=0".to_string());
    }

    let effective_shape = sub_opt
        .as_ref()
        .and_then(|sub| sub.shape.as_deref())
        .or(raw_shape_opt);
    if let Some(shape) = effective_shape {
        let (mapped, extras) = get_digraph_shape(shape);
        nattrs.push(format!("shape=\"{}\"", mapped));
        for (k, v) in extras {
            nattrs.push(format!("{}=\"{}\"", k, v));
        }
    }

    let effective_label = obj
        .get_label()
        .or_else(|| sub_opt.as_ref().and_then(|sub| sub.text.as_deref()));
    if let Some(lbl) = effective_label {
        nattrs.push(format!("label=\"{}\"", lbl.replace('\n', "\\n")));
    }

    let mut t = String::new();
    if !nattrs.is_empty() {
        nattrs.sort();
        t = format!("[ {} ]", nattrs.join(", "));
    }

    formatter.lout(&format!("{}{};", obj.get_name(), t), None);
}

fn get_digraph_shape(shape: &str) -> (&'static str, Vec<(&'static str, &'static str)>) {
    match shape {
        "actor" => ("cds", vec![]),
        "beginpoint" | "terminator" | "stadium" => ("box", vec![("style", "rounded")]),
        "circle" => ("circle", vec![]),
        "cloud" => ("tripleoctagon", vec![]),
        "condition" => ("Mdiamond", vec![]),
        "database" => ("cylinder", vec![]),
        "diamond" => ("diamond", vec![]),
        "dots" => ("point", vec![]),
        "doublecircle" => ("doublecircle", vec![]),
        "ellipse" => ("ellipse", vec![]),
        "endpoint" => ("box", vec![("style", "rounded")]),
        "folder" => ("folder", vec![]),
        "input" => ("parallelogram", vec![]),
        "left" => ("house", vec![("orientation", "90")]),
        "loop" => ("invtrapezium", vec![]),
        "loopin" => ("house", vec![]),
        "loopout" => ("invhouse", vec![]),
        "mail" => ("tab", vec![]),
        "document" => ("polygon", vec![("style", "diagonals"), ("peripheries", "3"), ("skew", "-0.5"), ("distortion", "-0.9"), ("sides", "4")]),
        "display" => ("egg", vec![("width", "2"), ("peripheries", "1"), ("orientation", "90")]),
        "note" => ("note", vec![]),
        "preparation" => ("polygon", vec![("shape", "polygon"), ("sides", "6")]),
        "record" => ("record", vec![]),
        "rect" => ("box", vec![]),
        "right" => ("house", vec![("orientation", "-90")]),
        "roundedbox" => ("box", vec![("style", "rounded")]),
        "square" => ("square", vec![]),
        "subroutine" => ("rect", vec![("peripheries", "2")]),
        _ => ("box", vec![]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::AstBuilder;

    #[test]
    fn test_nested_conditionals_scoped_state() {
        let input = r#"
visualizer dot
start_node > q
if outer_cond then
  if inner_cond then
    a > b
  else
    c > d
  endif
elseif outer_cond_2 then
  e > f
else
  g > h
endif
q > end_node
"#;
        let canvas = AstBuilder::new().build(input).expect("Failed to build AST with nested conditionals");
        let dot = DiGraph.generate(&canvas);

        // Verify outer conditional routing to outer_cond_2 is preserved and not clobbered by inner endif
        assert!(dot.contains("conditional_if_1"), "Outer diamond if must exist: {}", dot);
        assert!(dot.contains("conditional_if_2"), "Inner diamond if must exist: {}", dot);
        assert!(dot.contains("conditional_elseif_5"), "Outer elseif diamond must exist: {}", dot);
        assert!(dot.contains("conditional_else_6"), "Outer else diamond must exist: {}", dot);
        // Outer NO transition must link outer if to outer elseif
        assert!(dot.contains("conditional_if_1->conditional_elseif_5[ label=\"NO\", color=red ];"), "Outer NO link must connect to outer elseif: {}", dot);
    }

    #[test]
    fn test_compass_ports_parsing_and_dot_generation() {
        let input = r#"
visualizer dot
a:se.>b:s,c:se
q:ne>b:n
q:e>c:ne
"#;
        let canvas = AstBuilder::new().build(input).expect("Failed to build AST with compass directions");
        let dot = DiGraph.generate(&canvas);
        assert!(dot.contains("a:se->b:s[ style=\"dotted\" ];"), "Must include compass ports for dotted chain: {}", dot);
        assert!(dot.contains("a:se->c:se[ style=\"dotted\" ];"), "Must include compass ports for dotted chain 2: {}", dot);
        assert!(dot.contains("q:ne->b:n;"), "Must include compass ports for q:ne->b:n: {}", dot);
        assert!(dot.contains("q:e->c:ne;"), "Must include compass ports for q:e->c:ne: {}", dot);
    }

    #[test]
    fn test_define_substitute_fallback_in_dot_and_mermaid() {
        let input = r##"
define taxi {
    <svg viewBox="0 0 60 32">
        <rect x="2" y="10" width="56" height="16" rx="4"/>
    </svg>
    substitute {
        shape rect
        text taxi
        theme {
            color #facc15
            textcolor #000000
            style filled
        }
    }
}

define plainbox {
    <svg viewBox="0 0 60 32">
        <rect x="2" y="2" width="56" height="28"/>
    </svg>
}

taxi x > taxi y[taksi] > plainbox z
"##;
        let canvas = AstBuilder::new().build(input).expect("Failed to parse define with substitute");

        // 1. DOT output
        let dot = DiGraph.generate(&canvas);
        assert!(
            dot.contains("x[ fillcolor=\"#facc15\", fontcolor=\"#000000\", label=\"taxi\", shape=\"box\", style=\"filled\" ];"),
            "DOT must apply substitute shape, default text, and theme for `taxi x`: {}",
            dot
        );
        assert!(
            dot.contains("y[ fillcolor=\"#facc15\", fontcolor=\"#000000\", label=\"taksi\", shape=\"box\", style=\"filled\" ];"),
            "DOT must let explicit [taksi] override substitute text: {}",
            dot
        );
        assert!(
            dot.contains("z[ shape=\"box\" ];"),
            "DOT must default custom shape without substitute to rect (box) with no text override: {}",
            dot
        );

        // 2. Mermaid Flowchart output
        let mmd = crate::generators::mermaid_flowchart::MermaidFlowchart.generate(&canvas);
        assert!(mmd.contains("x[\"taxi\"]"), "Mermaid must use substitute default text: {}", mmd);
        assert!(mmd.contains("y[\"taksi\"]"), "Mermaid must let explicit [taksi] override substitute text: {}", mmd);
        assert!(mmd.contains("z[\"z\"]"), "Mermaid must fall back to rect with node ID when no substitute: {}", mmd);
        assert!(mmd.contains("style x fill:#facc15,color:#000000"), "Mermaid must emit substitute theme colors: {}", mmd);

        // 3. Diagrammer roundtrip preserves substitute block
        let roundtrip = crate::generators::diagrammer::DiagrammerGenerator.generate(&canvas);
        assert!(roundtrip.contains("substitute {"), "Roundtrip must emit substitute block: {}", roundtrip);
        let canvas2 = AstBuilder::new().build(&roundtrip).expect("Roundtrip must re-parse cleanly");
        assert_eq!(
            canvas.type_registry.get_shape("taxi").unwrap().substitute,
            canvas2.type_registry.get_shape("taxi").unwrap().substitute
        );
    }

    #[test]
    fn test_preloaded_standard_shape_library_works_without_include_and_avoids_collisions() {
        let input = r#"
documents docs[Monthly Reports] > operation op[Manual Review] > database db[Ledger] > document doc[Receipt] > input inp[User Form]
"#;
        let canvas = AstBuilder::new().build(input).expect("Failed to parse preloaded standard shapes");

        // DOT maps preloaded custom shapes via their `substitute {}` blocks
        let dot = DiGraph.generate(&canvas);
        assert!(dot.contains("docs["), "DOT must emit docs vertex: {}", dot);
        assert!(dot.contains("op["), "DOT must emit op vertex: {}", dot);
        assert!(dot.contains("shape=\"cylinder\""), "DOT must map database to cylinder: {}", dot);
        assert!(dot.contains("shape=\"parallelogram\""), "DOT must map input to parallelogram: {}", dot);

        // Native Flowchart SVG renders all of them cleanly
        let svg = crate::layout::flowchart::render_flowchart_svg(&canvas);
        assert!(svg.contains("<svg"), "Flowchart SVG must render: {}", svg);
        assert!(svg.contains("Monthly Reports"), "Flowchart SVG must include documents label");
        assert!(svg.contains("Manual Review"), "Flowchart SVG must include operation label");

        // Collision check: ordinary node names matching preloaded shapes (`process > merge > sort`) still parse as plain nodes
        let plain = "process > merge > sort";
        let plain_canvas = AstBuilder::new().build(plain).expect("Ordinary node names must not collide with preloaded shapes");
        let names: Vec<String> = plain_canvas
            .get_flattened_vertices()
            .into_iter()
            .map(|v| v.get_name().to_string())
            .collect();
        assert_eq!(names, vec!["process", "merge", "sort"]);
    }

    #[test]
    fn test_define_import_aliasing_and_svg_augmentation() {
        let input = r##"
define car_frame {
    <svg viewBox="0 0 60 32">
        <rect x="2" y="10" width="56" height="16" rx="4"/>
    </svg>
    substitute {
        shape rect
        theme {
            color #facc15
            style filled
        }
    }
}

define taxi {
    import car_frame
    <svg viewBox="0 0 60 32">
        <rect x="20" y="3" width="20" height="7" rx="2"/>
    </svg>
    substitute {
        text taxi
    }
}

taxi cab > documents docs
"##;
        let canvas = AstBuilder::new().build(input).expect("Failed to parse define with import");
        let taxi_tpl = canvas.type_registry.get_shape("taxi").expect("taxi shape must exist");
        match &taxi_tpl.body {
            crate::ast::NodeShapeBody::Svg(svg) => {
                assert!(svg.contains("width=\"56\""), "taxi must inherit car_frame SVG layer: {}", svg);
                assert!(svg.contains("width=\"20\""), "taxi must include its own augmented SVG layer: {}", svg);
            }
            _ => panic!("Expected composed SVG body for taxi"),
        }
        // DOT inherits shape + color + style from car_frame AND uses taxi's own substitute text!
        let dot = DiGraph.generate(&canvas);
        assert!(
            dot.contains("cab[ fillcolor=\"#facc15\", label=\"taxi\", shape=\"box\", style=\"filled\" ];"),
            "DOT must merge imported substitute theme/shape with child text: {}",
            dot
        );
        // Preloaded `documents` (which uses `import multidocument`) inherits document substitute!
        assert!(
            dot.contains("docs[ distortion=\"-0.9\""),
            "Preloaded `documents` via `import multidocument` must inherit document substitute: {}",
            dot
        );
    }

    #[test]
    fn test_define_bounds_textbox_ports_rotate_and_fleet_composition() {
        let input = r##"
define car_frame {
    <svg viewBox="0 0 60 32">
        <rect x="2" y="10" width="56" height="16" rx="4"/>
    </svg>
    bounds(x=0, y=0, width=60, height=32)
    textbox(x=8, y=12, width=44, height=14)
    ports {
        n (x=30, y=10)
        e (x=58, y=18)
        s (x=30, y=26)
        w (x=2, y=18)
    }
}

define taxi {
    import car_frame
    <svg viewBox="0 0 60 32">
        <rect x="20" y="3" width="20" height="7" rx="2"/>
    </svg>
    port n(x=30, y=3)
}

define rotated_taxi {
    import taxi
    rotate(90)
}

define police_blockage {
    import taxi(x=0, y=0)
    import taxi(x=64, y=0, rotate=45)
    bounds(x=0, y=0, width=124, height=40)
    textbox(x=0, y=28, width=124, height=12)
}

rotated_taxi t1[Cab 1] > police_blockage b1[Blockade]
"##;
        let canvas = AstBuilder::new().build(input).expect("Failed to parse bounds/textbox/ports/rotate");

        // 1. Last-definition-wins on port `n`: taxi overrides car_frame's (30, 10) -> (30, 3), keeps `e` = (58, 18)
        let taxi = canvas.type_registry.get_shape("taxi").unwrap();
        assert_eq!(taxi.ports.get("n").unwrap().y, 3.0);
        assert_eq!(taxi.ports.get("e").unwrap().x, 58.0);
        assert_eq!(taxi.bounds.unwrap().width, 60.0);
        assert_eq!(taxi.textbox.unwrap().x, 8.0);

        // 2. Clockwise 90-degree rotation rotates port `n` (30, 3) around center (30, 16) -> (43, 16)
        let rot_taxi = canvas.type_registry.get_shape("rotated_taxi").unwrap();
        assert_eq!(rot_taxi.rotate, Some(90.0));
        let (px, py) = rot_taxi.resolve_port("n", 0.0, 0.0, 60.0, 32.0).unwrap();
        assert!((px - 43.0).abs() < 1e-6 && (py - 16.0).abs() < 1e-6, "Expected rotated port (43, 16), got ({}, {})", px, py);

        // 3. Police blockage composes translated + rotated imports and overrides bounds/textbox
        let blk = canvas.type_registry.get_shape("police_blockage").unwrap();
        assert_eq!(blk.bounds.unwrap().width, 124.0);
        if let crate::ast::NodeShapeBody::Svg(ref s) = blk.body {
            assert!(s.contains("translate(64.00, 0.00)"), "Expected translated import layer: {}", s);
            assert!(s.contains("rotate(45.00"), "Expected rotated import layer: {}", s);
        } else {
            panic!("Expected SVG body for police_blockage");
        }

        // 4. Layered SVG renders rotate transform and custom textbox/ports cleanly
        let svg = crate::generators::layered::LayeredGenerator.generate(&canvas);
        assert!(svg.contains("transform=\"rotate(90.00, 30.00, 16.00)\""), "SVG must emit rotate transform: {}", svg);

        // 5. Roundtrip preserves bounds, textbox, rotate, and ports
        let rt = crate::generators::diagrammer::DiagrammerGenerator.generate(&canvas);
        assert!(rt.contains("bounds(x=0, y=0, width=60, height=32)"), "Roundtrip must emit bounds: {}", rt);
        assert!(rt.contains("textbox(x=8, y=12, width=44, height=14)"), "Roundtrip must emit textbox: {}", rt);
        assert!(rt.contains("rotate(90)"), "Roundtrip must emit rotate: {}", rt);
        assert!(rt.contains("ports {"), "Roundtrip must emit ports: {}", rt);
        let canvas2 = AstBuilder::new().build(&rt).expect("Roundtrip with bounds/textbox/ports/rotate must re-parse");
        assert_eq!(canvas2.type_registry.get_shape("rotated_taxi").unwrap().rotate, Some(90.0));
    }
}
