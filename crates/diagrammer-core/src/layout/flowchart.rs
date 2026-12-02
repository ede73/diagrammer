//! Native pure-Rust ISO 5807 Flowchart layout engine (`visualizer flowchart` / `flow`).
//!
//! Compiles structured Diagrammer control flow (`if / else if / else / end if`,
//! `while ... end while`, `do ... until ...`) and sequential chains directly into
//! textbook flowcharts with:
//! - Rounded stadium Start / End terminators
//! - Diamond decision nodes (`<cond>?`) with crisp `"Yes"` / `"No"` labels
//! - Clean orthogonal loopback rails (zero crossings, arbitrary nesting depth!)
//! - Process boxes, multi-line `[...]` labels, and default `transparent` background.

use std::collections::{HashMap, HashSet};

use crate::ast::{GraphCanvas, GraphObject};

#[derive(Debug, Clone)]
enum FlowBlock {
    Empty,
    Seq(Vec<FlowBlock>),
    Step {
        id: String,
        label: String,
        shape: String,
        color: Option<String>,
        edge_label_in: Option<String>,
    },
    While {
        cond: String,
        body: Box<FlowBlock>,
    },
    DoUntil {
        body: Box<FlowBlock>,
        cond: String,
    },
    IfElse {
        cond: String,
        then_body: Box<FlowBlock>,
        else_body: Box<FlowBlock>,
    },
}

#[derive(Debug, Clone)]
struct BoxMetrics {
    width: f64,
    height: f64,
    /// Horizontal offset from this block's left edge (`x`) to its main spine (`entry/exit X`).
    spine_x: f64,
}

const STEP_MIN_W: f64 = 132.0;
const STEP_H: f64 = 44.0;
const DIAMOND_MIN_W: f64 = 148.0;
const DIAMOND_H: f64 = 66.0;
const V_GAP: f64 = 38.0;
const H_BRANCH_GAP: f64 = 48.0;
const LOOP_RAIL_PAD: f64 = 46.0;

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.trim().strip_prefix('#')?;
    match h.len() {
        6 | 8 => Some((
            u8::from_str_radix(&h[0..2], 16).ok()?,
            u8::from_str_radix(&h[2..4], 16).ok()?,
            u8::from_str_radix(&h[4..6], 16).ok()?,
        )),
        3 | 4 => Some((
            u8::from_str_radix(&h[0..1], 16).ok()? * 17,
            u8::from_str_radix(&h[1..2], 16).ok()? * 17,
            u8::from_str_radix(&h[2..3], 16).ok()? * 17,
        )),
        _ => None,
    }
}

fn contrast_text(hex: &str) -> &'static str {
    if let Some((r, g, b)) = parse_hex_rgb(hex) {
        let lum = 0.299 * (r as f64) + 0.587 * (g as f64) + 0.114 * (b as f64);
        if lum > 160.0 {
            "#0f172a"
        } else {
            "#ffffff"
        }
    } else {
        "#ffffff"
    }
}

fn step_size(label: &str) -> (f64, f64) {
    let lines: Vec<&str> = label.split('\n').collect();
    let max_len = lines.iter().map(|l| l.len()).max().unwrap_or(4);
    let w = ((max_len as f64) * 8.4 + 34.0).clamp(STEP_MIN_W, 240.0);
    let h = ((lines.len() as f64) * 18.0 + 24.0).max(STEP_H);
    (w, h)
}

fn diamond_size(cond: &str) -> (f64, f64) {
    let display = if cond.ends_with('?') {
        cond.to_string()
    } else {
        format!("{}?", cond)
    };
    let w = ((display.len() as f64) * 8.6 + 62.0).clamp(DIAMOND_MIN_W, 260.0);
    let h = (DIAMOND_H).max(w * 0.42).min(92.0);
    (w, h)
}

fn clean_cond_label(raw: &str) -> String {
    let t = raw.trim();
    let stripped = t
        .strip_prefix("while ")
        .or_else(|| t.strip_prefix("WHILE "))
        .or_else(|| t.strip_prefix("until "))
        .or_else(|| t.strip_prefix("UNTIL "))
        .unwrap_or(t)
        .trim();
    if stripped.ends_with('?') {
        stripped.to_string()
    } else {
        format!("{}?", stripped)
    }
}

/// Converts a slice of `GraphObject`s (at root or inside a loop/conditional group)
/// into a structured recursive `FlowBlock`.
fn build_flow_block(
    objects: &[GraphObject],
    incoming_edge_labels: &HashMap<String, String>,
) -> FlowBlock {
    let mut seq: Vec<FlowBlock> = Vec::new();
    let mut seen_steps: HashSet<String> = HashSet::new();
    let mut i = 0;

    while i < objects.len() {
        match &objects[i] {
            GraphObject::Vertex(v) => {
                if v.autoedge != Some(false) && seen_steps.insert(v.name.clone()) {
                    seq.push(FlowBlock::Step {
                        id: v.name.clone(),
                        label: v.label.clone().unwrap_or_else(|| v.name.clone()),
                        shape: v.shape.clone().unwrap_or_else(|| "rect".to_string()),
                        color: v.color.clone(),
                        edge_label_in: incoming_edge_labels.get(&v.name).cloned(),
                    });
                }
                i += 1;
            }
            GraphObject::VertexRef { vertex } => {
                if vertex.autoedge != Some(false) && seen_steps.insert(vertex.name.clone()) {
                    seq.push(FlowBlock::Step {
                        id: vertex.name.clone(),
                        label: vertex.label.clone().unwrap_or_else(|| vertex.name.clone()),
                        shape: vertex.shape.clone().unwrap_or_else(|| "rect".to_string()),
                        color: vertex.color.clone(),
                        edge_label_in: incoming_edge_labels.get(&vertex.name).cloned(),
                    });
                }
                i += 1;
            }
            GraphObject::Group(g) if g.pseudo_type == "GraphLoop" => {
                let raw_lbl = g.label.as_deref().unwrap_or("loop");
                let is_until = raw_lbl.to_ascii_lowercase().starts_with("until");
                let cond = clean_cond_label(raw_lbl);
                let body = build_flow_block(&g.objects, incoming_edge_labels);
                if is_until {
                    seq.push(FlowBlock::DoUntil {
                        body: Box::new(body),
                        cond,
                    });
                } else {
                    seq.push(FlowBlock::While {
                        cond,
                        body: Box::new(body),
                    });
                }
                i += 1;
            }
            GraphObject::Group(g) if g.pseudo_type == "GraphConditional" => {
                let ctype = g.conditional.as_deref().unwrap_or("");
                if ctype == "if" {
                    // Collect chained `if`, `elseif*`, `else?`, `endif?` siblings
                    let mut branches: Vec<(Option<String>, FlowBlock)> = Vec::new();
                    branches.push((
                        Some(clean_cond_label(g.label.as_deref().unwrap_or("condition"))),
                        build_flow_block(&g.objects, incoming_edge_labels),
                    ));
                    i += 1;
                    while i < objects.len() {
                        match &objects[i] {
                            GraphObject::Edge { .. } | GraphObject::Reference(_) => {
                                // Edges inside branches are pushed to canvas.objects during group construction
                                i += 1;
                                continue;
                            }
                            GraphObject::Group(next_g)
                                if next_g.pseudo_type == "GraphConditional" =>
                            {
                                match next_g.conditional.as_deref().unwrap_or("") {
                                    "elseif" => {
                                        branches.push((
                                            Some(clean_cond_label(
                                                next_g.label.as_deref().unwrap_or("condition"),
                                            )),
                                            build_flow_block(&next_g.objects, incoming_edge_labels),
                                        ));
                                        i += 1;
                                        continue;
                                    }
                                    "else" => {
                                        branches.push((
                                            None,
                                            build_flow_block(&next_g.objects, incoming_edge_labels),
                                        ));
                                        i += 1;
                                        continue;
                                    }
                                    "endif" => {
                                        i += 1;
                                        break;
                                    }
                                    _ => break,
                                }
                            }
                            _ => break,
                        }
                    }
                    // Fold branches right-to-left into nested IfElse nodes
                    let mut folded = FlowBlock::Empty;
                    for (cond_opt, body) in branches.into_iter().rev() {
                        if let Some(cond) = cond_opt {
                            folded = FlowBlock::IfElse {
                                cond,
                                then_body: Box::new(body),
                                else_body: Box::new(folded),
                            };
                        } else {
                            folded = body;
                        }
                    }
                    seq.push(folded);
                } else {
                    i += 1;
                }
            }
            GraphObject::Group(g) => {
                let inner = build_flow_block(&g.objects, incoming_edge_labels);
                if !matches!(inner, FlowBlock::Empty) {
                    seq.push(inner);
                }
                i += 1;
            }
            GraphObject::Edge { .. } | GraphObject::Reference(_) => {
                i += 1;
            }
        }
    }

    match seq.len() {
        0 => FlowBlock::Empty,
        1 => seq.pop().unwrap(),
        _ => FlowBlock::Seq(seq),
    }
}

fn measure(block: &FlowBlock) -> BoxMetrics {
    match block {
        FlowBlock::Empty => BoxMetrics {
            width: 0.0,
            height: 0.0,
            spine_x: 0.0,
        },
        FlowBlock::Step { label, shape, .. } => {
            let (w, h) = if shape == "diamond" || shape == "condition" {
                diamond_size(label)
            } else {
                step_size(label)
            };
            BoxMetrics {
                width: w,
                height: h,
                spine_x: w / 2.0,
            }
        }
        FlowBlock::Seq(items) => {
            let mut max_left = 0.0_f64;
            let mut max_right = 0.0_f64;
            let mut total_h = 0.0_f64;
            let mut count = 0usize;
            for item in items {
                let m = measure(item);
                if m.height <= 0.0 && m.width <= 0.0 {
                    continue;
                }
                if count > 0 {
                    total_h += V_GAP;
                }
                max_left = max_left.max(m.spine_x);
                max_right = max_right.max(m.width - m.spine_x);
                total_h += m.height;
                count += 1;
            }
            BoxMetrics {
                width: max_left + max_right,
                height: total_h,
                spine_x: max_left,
            }
        }
        FlowBlock::While { cond, body } => {
            let (dw, dh) = diamond_size(cond);
            let bm = measure(body);
            let left_half = (dw / 2.0).max(bm.spine_x) + LOOP_RAIL_PAD;
            let right_half = (dw / 2.0).max(bm.width - bm.spine_x) + LOOP_RAIL_PAD;
            let body_h = if bm.height > 0.0 { bm.height } else { 24.0 };
            let total_h = dh + V_GAP + body_h + 34.0;
            BoxMetrics {
                width: left_half + right_half,
                height: total_h,
                spine_x: left_half,
            }
        }
        FlowBlock::DoUntil { body, cond } => {
            let (dw, dh) = diamond_size(cond);
            let bm = measure(body);
            let left_half = (dw / 2.0).max(bm.spine_x) + LOOP_RAIL_PAD;
            let right_half = (dw / 2.0).max(bm.width - bm.spine_x) + 20.0;
            let body_h = if bm.height > 0.0 { bm.height } else { 24.0 };
            let total_h = 22.0 + body_h + V_GAP + dh;
            BoxMetrics {
                width: left_half + right_half,
                height: total_h,
                spine_x: left_half,
            }
        }
        FlowBlock::IfElse {
            cond,
            then_body,
            else_body,
        } => {
            let (dw, dh) = diamond_size(cond);
            let tm = measure(then_body);
            let em = measure(else_body);
            let left_w = tm.width.max(100.0);
            let right_w = if em.width > 0.0 { em.width } else { 70.0 };
            let total_w = (left_w + H_BRANCH_GAP + right_w).max(dw + 60.0);
            let spine_x = (left_w + H_BRANCH_GAP / 2.0).clamp(dw / 2.0 + 16.0, total_w - dw / 2.0 - 16.0);
            let branch_h = tm.height.max(em.height).max(32.0);
            let total_h = dh + V_GAP + branch_h + 34.0;
            BoxMetrics {
                width: total_w,
                height: total_h,
                spine_x,
            }
        }
    }
}

struct RenderTheme<'a> {
    stroke: &'a str,
    fg_text: &'a str,
    step_fill: &'a str,
    diamond_fill: &'a str,
    yes_color: &'a str,
    no_color: &'a str,
    pill_bg: &'a str,
    type_registry: &'a crate::ast::TypeRegistry,
}

fn draw_arrow(points: &[(f64, f64)], color: &str, label: Option<(&str, f64, f64)>, theme: &RenderTheme, out: &mut String) {
    if points.len() < 2 {
        return;
    }
    let mut d = format!("M {:.1} {:.1}", points[0].0, points[0].1);
    for p in &points[1..] {
        d.push_str(&format!(" L {:.1} {:.1}", p.0, p.1));
    }
    out.push_str(&format!(
        r##"  <path d="{}" fill="none" stroke="{}" stroke-width="2" stroke-linejoin="round" marker-end="url(#df-arrow)" class="df-edge" />
"##,
        d, color
    ));
    if let Some((txt, lx, ly)) = label {
        let bw = (txt.len() as f64) * 7.2 + 12.0;
        out.push_str(&format!(
            r##"  <rect x="{:.1}" y="{:.1}" width="{:.1}" height="18" rx="4" fill="{}" stroke="{}" stroke-width="1" />
  <text x="{:.1}" y="{:.1}" fill="{}" font-size="11" font-weight="700" text-anchor="middle" dominant-baseline="central" class="df-edge-label">{}</text>
"##,
            lx - bw / 2.0,
            ly - 9.0,
            bw,
            theme.pill_bg,
            color,
            lx,
            ly,
            color,
            escape_xml(txt)
        ));
    }
}

fn draw_text_lines(cx: f64, cy: f64, label: &str, fill: &str, font_size: f64, weight: &str, out: &mut String) {
    let lines: Vec<&str> = label.split('\n').collect();
    if lines.len() <= 1 {
        out.push_str(&format!(
            r##"    <text x="{:.1}" y="{:.1}" fill="{}" font-size="{:.1}" font-weight="{}" text-anchor="middle" dominant-baseline="central">{}</text>
"##,
            cx, cy, fill, font_size, weight, escape_xml(label)
        ));
    } else {
        let lh = font_size * 1.25;
        let first_y = cy - ((lines.len() - 1) as f64) * lh / 2.0;
        out.push_str(&format!(
            r##"    <text x="{:.1}" y="{:.1}" fill="{}" font-size="{:.1}" font-weight="{}" text-anchor="middle" dominant-baseline="central">"##,
            cx, first_y, fill, font_size, weight
        ));
        for (idx, line) in lines.iter().enumerate() {
            if idx == 0 {
                out.push_str(&format!(r##"<tspan x="{:.1}" y="{:.1}">{}</tspan>"##, cx, first_y, escape_xml(line)));
            } else {
                out.push_str(&format!(r##"<tspan x="{:.1}" dy="{:.1}">{}</tspan>"##, cx, lh, escape_xml(line)));
            }
        }
        out.push_str("</text>\n");
    }
}

fn draw_diamond(cx: f64, cy: f64, w: f64, h: f64, label: &str, fill: &str, out: &mut String) {
    let hw = w / 2.0;
    let hh = h / 2.0;
    let pts = format!(
        "{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}",
        cx, cy - hh, cx + hw, cy, cx, cy + hh, cx - hw, cy
    );
    let txt_clr = contrast_text(fill);
    out.push_str(&format!(
        r##"  <g class="df-diamond">
    <title>{}</title>
    <polygon points="{}" fill="{}" stroke="#f59e0b" stroke-width="2" stroke-linejoin="round" />
"##,
        escape_xml(label),
        pts,
        fill
    ));
    draw_text_lines(cx, cy, label, txt_clr, 12.5, "700", out);
    out.push_str("  </g>\n");
}

fn draw_step(
    cx: f64,
    y: f64,
    w: f64,
    h: f64,
    id: &str,
    label: &str,
    shape: &str,
    fill: &str,
    type_registry: &crate::ast::TypeRegistry,
    out: &mut String,
) {
    let cy = y + h / 2.0;
    let txt_clr = contrast_text(fill);
    if shape == "diamond" || shape == "condition" {
        draw_diamond(cx, cy, w, h, label, fill, out);
        return;
    }
    let is_basic_rect_or_pill = matches!(
        shape,
        "rect" | "default" | "roundedbox" | "beginpoint" | "endpoint" | "stadium" | "terminator"
    );
    if !is_basic_rect_or_pill {
        crate::layout::shapes::render_svg_node(
            id,
            label,
            shape,
            None,
            None,
            cx - w / 2.0,
            y,
            w,
            h,
            fill,
            txt_clr,
            "#38bdf8",
            None,
            Some(type_registry),
            out,
        );
        return;
    }
    let rx = if shape == "beginpoint" || shape == "endpoint" || shape == "stadium" || shape == "terminator" {
        h / 2.0
    } else {
        8.0
    };
    out.push_str(&format!(
        r##"  <g class="df-step" data-node-id="{}">
    <title>{}</title>
    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}" fill="{}" stroke="#38bdf8" stroke-width="1.8" />
"##,
        escape_xml(id),
        escape_xml(label),
        cx - w / 2.0,
        y,
        w,
        h,
        rx,
        fill
    ));
    draw_text_lines(cx, cy, label, txt_clr, 13.0, "600", out);
    out.push_str("  </g>\n");
}

/// Recursively renders `block` aligned to `spine_x` starting at `top_y`, returning its bottom `exit_y`.
fn render_block(
    block: &FlowBlock,
    spine_x: f64,
    top_y: f64,
    theme: &RenderTheme,
    step_boxes: &mut HashMap<String, (f64, f64, f64, f64)>,
    seq_pairs: &mut HashSet<(String, String)>,
    out: &mut String,
) -> f64 {
    match block {
        FlowBlock::Empty => top_y,
        FlowBlock::Step { id, label, shape, color, .. } => {
            let m = measure(block);
            let fill = color.as_deref().unwrap_or(theme.step_fill);
            step_boxes.insert(id.clone(), (spine_x - m.width / 2.0, top_y, m.width, m.height));
            draw_step(spine_x, top_y, m.width, m.height, id, label, shape, fill, theme.type_registry, out);
            top_y + m.height
        }
        FlowBlock::Seq(items) => {
            let mut cur_y = top_y;
            let mut prev_bottom: Option<f64> = None;
            let mut prev_step_id: Option<String> = None;
            for item in items {
                let m = measure(item);
                if m.height <= 0.0 && m.width <= 0.0 {
                    continue;
                }
                if let Some(pb) = prev_bottom {
                    let edge_lbl = match item {
                        FlowBlock::Step { edge_label_in: Some(l), .. } => {
                            Some((l.as_str(), spine_x, (pb + cur_y) / 2.0))
                        }
                        _ => None,
                    };
                    if let (Some(pid), FlowBlock::Step { id, .. }) = (&prev_step_id, item) {
                        seq_pairs.insert((pid.clone(), id.clone()));
                    }
                    draw_arrow(&[(spine_x, pb), (spine_x, cur_y)], theme.stroke, edge_lbl, theme, out);
                }
                let bottom = render_block(item, spine_x, cur_y, theme, step_boxes, seq_pairs, out);
                prev_step_id = match item {
                    FlowBlock::Step { id, .. } => Some(id.clone()),
                    _ => None,
                };
                prev_bottom = Some(bottom);
                cur_y = bottom + V_GAP;
            }
            prev_bottom.unwrap_or(top_y)
        }
        FlowBlock::While { cond, body } => {
            let (dw, dh) = diamond_size(cond);
            let bm = measure(body);
            let d_cy = top_y + dh / 2.0;
            draw_diamond(spine_x, d_cy, dw, dh, cond, theme.diamond_fill, out);

            // "Yes" straight down into body
            let body_top = top_y + dh + V_GAP;
            draw_arrow(
                &[(spine_x, top_y + dh), (spine_x, body_top)],
                theme.yes_color,
                Some(("Yes", spine_x + 22.0, top_y + dh + V_GAP * 0.48)),
                theme,
                out,
            );

            let body_bottom = render_block(body, spine_x, body_top, theme, step_boxes, seq_pairs, out);

            // Left-side orthogonal loopback rail: body_bottom -> left gutter -> diamond left tip
            let left_x = spine_x - (dw / 2.0).max(bm.spine_x) - LOOP_RAIL_PAD + 14.0;
            let loop_turn_y = body_bottom + 18.0;
            draw_arrow(
                &[
                    (spine_x, body_bottom),
                    (spine_x, loop_turn_y),
                    (left_x, loop_turn_y),
                    (left_x, d_cy),
                    (spine_x - dw / 2.0, d_cy),
                ],
                theme.yes_color,
                None,
                theme,
                out,
            );

            // Right-side "No" exit rail: diamond right tip -> right gutter -> merge below loop
            let right_x = spine_x + (dw / 2.0).max(bm.width - bm.spine_x) + LOOP_RAIL_PAD - 14.0;
            let exit_y = body_bottom + 34.0;
            draw_arrow(
                &[
                    (spine_x + dw / 2.0, d_cy),
                    (right_x, d_cy),
                    (right_x, exit_y),
                    (spine_x, exit_y),
                ],
                theme.no_color,
                Some(("No", spine_x + dw / 2.0 + 22.0, d_cy - 12.0)),
                theme,
                out,
            );
            out.push_str(&format!(
                r##"  <circle cx="{:.1}" cy="{:.1}" r="3.5" fill="{}" />
"##,
                spine_x, exit_y, theme.stroke
            ));
            exit_y
        }
        FlowBlock::DoUntil { body, cond } => {
            let (dw, dh) = diamond_size(cond);
            let bm = measure(body);

            // Entry merge dot above body
            let merge_y = top_y + 4.0;
            let body_top = top_y + 22.0;
            out.push_str(&format!(
                r##"  <circle cx="{:.1}" cy="{:.1}" r="3.5" fill="{}" />
"##,
                spine_x, merge_y, theme.stroke
            ));
            draw_arrow(&[(spine_x, merge_y), (spine_x, body_top)], theme.stroke, None, theme, out);

            let body_bottom = render_block(body, spine_x, body_top, theme, step_boxes, seq_pairs, out);

            // Arrow down into post-test diamond
            let d_top = body_bottom + V_GAP;
            let d_cy = d_top + dh / 2.0;
            draw_arrow(&[(spine_x, body_bottom), (spine_x, d_top)], theme.stroke, None, theme, out);
            draw_diamond(spine_x, d_cy, dw, dh, cond, theme.diamond_fill, out);

            // Left-side "No" loopback rail from diamond left tip -> left gutter -> top merge dot
            let left_x = spine_x - (dw / 2.0).max(bm.spine_x) - LOOP_RAIL_PAD + 14.0;
            draw_arrow(
                &[
                    (spine_x - dw / 2.0, d_cy),
                    (left_x, d_cy),
                    (left_x, merge_y),
                    (spine_x - 4.0, merge_y),
                ],
                theme.no_color,
                Some(("No", spine_x - dw / 2.0 - 22.0, d_cy - 12.0)),
                theme,
                out,
            );

            // Small "Yes" badge right under diamond bottom tip
            let exit_y = d_top + dh;
            out.push_str(&format!(
                r##"  <text x="{:.1}" y="{:.1}" fill="{}" font-size="11" font-weight="700" text-anchor="start">Yes</text>
"##,
                spine_x + 8.0,
                exit_y + 15.0,
                theme.yes_color
            ));
            exit_y
        }
        FlowBlock::IfElse {
            cond,
            then_body,
            else_body,
        } => {
            let m = measure(block);
            let (dw, dh) = diamond_size(cond);
            let tm = measure(then_body);
            let em = measure(else_body);
            let d_cy = top_y + dh / 2.0;
            draw_diamond(spine_x, d_cy, dw, dh, cond, theme.diamond_fill, out);

            let branch_top = top_y + dh + V_GAP;
            let left_spine = spine_x - (H_BRANCH_GAP / 2.0) - (tm.width - tm.spine_x).max(40.0);
            let right_spine = spine_x + (H_BRANCH_GAP / 2.0) + em.spine_x.max(36.0);
            let merge_y = top_y + m.height;

            // Left "Yes" branch
            draw_arrow(
                &[
                    (spine_x - dw / 2.0, d_cy),
                    (left_spine, d_cy),
                    (left_spine, branch_top),
                ],
                theme.yes_color,
                Some(("Yes", (spine_x - dw / 2.0 + left_spine) / 2.0, d_cy - 12.0)),
                theme,
                out,
            );
            let left_bottom = render_block(then_body, left_spine, branch_top, theme, step_boxes, seq_pairs, out);
            draw_arrow(
                &[(left_spine, left_bottom), (left_spine, merge_y), (spine_x - 4.0, merge_y)],
                theme.stroke,
                None,
                theme,
                out,
            );

            // Right "No" branch (either else_body or clean bypass rail)
            if matches!(**else_body, FlowBlock::Empty) {
                draw_arrow(
                    &[
                        (spine_x + dw / 2.0, d_cy),
                        (right_spine, d_cy),
                        (right_spine, merge_y),
                        (spine_x + 4.0, merge_y),
                    ],
                    theme.no_color,
                    Some(("No", (spine_x + dw / 2.0 + right_spine) / 2.0, d_cy - 12.0)),
                    theme,
                    out,
                );
            } else {
                draw_arrow(
                    &[
                        (spine_x + dw / 2.0, d_cy),
                        (right_spine, d_cy),
                        (right_spine, branch_top),
                    ],
                    theme.no_color,
                    Some(("No", (spine_x + dw / 2.0 + right_spine) / 2.0, d_cy - 12.0)),
                    theme,
                    out,
                );
                let right_bottom = render_block(else_body, right_spine, branch_top, theme, step_boxes, seq_pairs, out);
                draw_arrow(
                    &[(right_spine, right_bottom), (right_spine, merge_y), (spine_x + 4.0, merge_y)],
                    theme.stroke,
                    None,
                    theme,
                    out,
                );
            }

            out.push_str(&format!(
                r##"  <circle cx="{:.1}" cy="{:.1}" r="3.5" fill="{}" />
"##,
                spine_x, merge_y, theme.stroke
            ));
            merge_y
        }
    }
}

pub fn render_flowchart_svg(canvas: &GraphCanvas) -> String {
    // Map target -> incoming edge label so `a > "ok" b` displays cleanly
    let mut incoming_edge_labels: HashMap<String, String> = HashMap::new();
    for e in canvas.get_edges() {
        if let Some(ref lbl) = e.label {
            incoming_edge_labels
                .entry(e.right.clone())
                .or_insert_with(|| lbl.clone());
        }
    }

    let body = build_flow_block(&canvas.objects, &incoming_edge_labels);

    // Wrap with Start / End stadium terminators
    let wrapped = FlowBlock::Seq(vec![
        FlowBlock::Step {
            id: "__flow_start".to_string(),
            label: "Start".to_string(),
            shape: "stadium".to_string(),
            color: Some("#059669".to_string()),
            edge_label_in: None,
        },
        body,
        FlowBlock::Step {
            id: "__flow_end".to_string(),
            label: "End".to_string(),
            shape: "stadium".to_string(),
            color: Some("#dc2626".to_string()),
            edge_label_in: None,
        },
    ]);

    let bg_color = canvas
        .theme
        .as_ref()
        .and_then(|t| t.background.as_deref())
        .unwrap_or("transparent");
    let is_transparent = bg_color.eq_ignore_ascii_case("transparent")
        || bg_color
            .trim()
            .strip_prefix('#')
            .map(|h| h.len() == 8 && &h[6..8] == "00")
            .unwrap_or(false);
    let is_dark_bg = if is_transparent {
        true
    } else {
        parse_hex_rgb(bg_color)
            .map(|(r, g, b)| 0.299 * (r as f64) + 0.587 * (g as f64) + 0.114 * (b as f64) < 128.0)
            .unwrap_or(false)
    };

    let theme = RenderTheme {
        stroke: if is_dark_bg { "#94a3b8" } else { "#475569" },
        fg_text: if is_dark_bg { "#e2e8f0" } else { "#0f172a" },
        step_fill: if is_dark_bg { "#1e293b" } else { "#2563eb" },
        diamond_fill: if is_dark_bg { "#78350f" } else { "#fef3c7" },
        yes_color: "#22c55e",
        no_color: "#f97316",
        pill_bg: if is_dark_bg { "#0f172a" } else { "#ffffff" },
        type_registry: &canvas.type_registry,
    };

    let m = measure(&wrapped);
    let pad_x = 44.0;
    let pad_y = 32.0;
    let spine_x = pad_x + m.spine_x;

    let mut body_svg = String::new();
    let mut step_boxes: HashMap<String, (f64, f64, f64, f64)> = HashMap::new();
    let mut seq_pairs: HashSet<(String, String)> = HashSet::new();
    let _ = theme.fg_text; // retained for future theme extensions
    render_block(&wrapped, spine_x, pad_y, &theme, &mut step_boxes, &mut seq_pairs, &mut body_svg);

    // Place any `auto { edge off }` detached vertices in a clean right-hand side lane
    // so they are never auto-chained between Start and End, yet can be targets of explicit edges.
    let mut detached_nodes: Vec<(String, String, String, Option<String>)> = Vec::new();
    let mut seen_detached: HashSet<String> = HashSet::new();
    for obj in &canvas.objects {
        match obj {
            GraphObject::Vertex(v) if v.autoedge == Some(false) && !step_boxes.contains_key(&v.name) => {
                if seen_detached.insert(v.name.clone()) {
                    detached_nodes.push((
                        v.name.clone(),
                        v.label.clone().unwrap_or_else(|| v.name.clone()),
                        v.shape.clone().unwrap_or_else(|| "rect".to_string()),
                        v.color.clone(),
                    ));
                }
            }
            GraphObject::VertexRef { vertex } if vertex.autoedge == Some(false) && !step_boxes.contains_key(&vertex.name) => {
                if seen_detached.insert(vertex.name.clone()) {
                    detached_nodes.push((
                        vertex.name.clone(),
                        vertex.label.clone().unwrap_or_else(|| vertex.name.clone()),
                        vertex.shape.clone().unwrap_or_else(|| "rect".to_string()),
                        vertex.color.clone(),
                    ));
                }
            }
            _ => {}
        }
    }

    let mut extra_right = 0.0_f64;
    let mut extra_bottom = 0.0_f64;
    if !detached_nodes.is_empty() {
        let base_right = step_boxes
            .values()
            .map(|(x, _, w, _)| x + w)
            .fold(pad_x + m.width, f64::max);
        let side_left = base_right + 56.0;
        let mut side_y = pad_y + 44.0;
        for (id, label, shape, color) in &detached_nodes {
            let step_blk = FlowBlock::Step {
                id: id.clone(),
                label: label.clone(),
                shape: shape.clone(),
                color: color.clone(),
                edge_label_in: None,
            };
            let sm = measure(&step_blk);
            let cx = side_left + sm.width / 2.0;
            let fill = color.as_deref().unwrap_or(theme.step_fill);
            step_boxes.insert(id.clone(), (side_left, side_y, sm.width, sm.height));
            draw_step(cx, side_y, sm.width, sm.height, id, label, shape, fill, theme.type_registry, &mut body_svg);
            extra_right = extra_right.max((side_left + sm.width + pad_x) - (m.width + pad_x * 2.0));
            extra_bottom = extra_bottom.max((side_y + sm.height + pad_y) - (m.height + pad_y * 2.0));
            side_y += sm.height + V_GAP;
        }
    }

    // Render explicit jump / cross edges (`a > b`) that aren't already direct sequential links
    let mut seen_jump_edges: HashSet<(String, String)> = HashSet::new();
    let mut jump_edges: Vec<(String, String, Option<String>)> = Vec::new();
    for e in canvas.get_edges() {
        if e.left == e.right {
            continue;
        }
        if seq_pairs.contains(&(e.left.clone(), e.right.clone())) {
            continue;
        }
        if step_boxes.contains_key(&e.left)
            && step_boxes.contains_key(&e.right)
            && seen_jump_edges.insert((e.left.clone(), e.right.clone()))
        {
            jump_edges.push((e.left.clone(), e.right.clone(), e.label.clone()));
        }
    }

    let max_box_right = step_boxes
        .values()
        .map(|(x, _, w, _)| x + w)
        .fold(pad_x + m.width, f64::max);

    for (idx, (src_id, dst_id, lbl)) in jump_edges.iter().enumerate() {
        if let (Some(&(sx, sy, sw, sh)), Some(&(dx, dy, dw, dh))) =
            (step_boxes.get(src_id), step_boxes.get(dst_id))
        {
            let s_cy = sy + sh / 2.0;
            let d_cy = dy + dh / 2.0;
            if seen_detached.contains(dst_id) && sx + sw < dx {
                // Clean direct orthogonal connection into the left edge of the side-lane node
                let mid_x = (sx + sw + dx) / 2.0;
                let pts = [(sx + sw, s_cy), (mid_x, s_cy), (mid_x, d_cy), (dx, d_cy)];
                let label_spec = lbl.as_deref().map(|t| (t, mid_x, (s_cy + d_cy) / 2.0));
                draw_arrow(&pts, "#38bdf8", label_spec, &theme, &mut body_svg);
            } else {
                let gutter_x = max_box_right + 28.0 + (idx as f64) * 20.0;
                extra_right = extra_right.max((gutter_x + 28.0) - (m.width + pad_x * 2.0));
                let pts = [
                    (sx + sw, s_cy),
                    (gutter_x, s_cy),
                    (gutter_x, d_cy),
                    (dx + dw, d_cy),
                ];
                let label_spec = lbl
                    .as_deref()
                    .map(|t| (t, gutter_x, (s_cy + d_cy) / 2.0));
                draw_arrow(&pts, "#38bdf8", label_spec, &theme, &mut body_svg);
            }
        }
    }

    let total_w = (m.width + pad_x * 2.0 + extra_right.max(0.0)).max(320.0);
    let total_h = (m.height + pad_y * 2.0 + extra_bottom.max(0.0)).max(240.0);

    let mut svg = String::new();
    svg.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {:.0} {:.0}" width="{:.0}" height="{:.0}" class="diagrammer-flowchart-svg" style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background: {};">
  <defs>
    <marker id="df-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
      <path d="M 0 1.5 L 10 5 L 0 8.5 z" fill="{}" />
    </marker>
  </defs>
  <style>
    .df-step, .df-diamond {{ transition: filter 0.15s ease; cursor: pointer; }}
    .df-step:hover, .df-diamond:hover {{ filter: brightness(1.12); }}
  </style>
"##,
        total_w, total_h, total_w, total_h, bg_color, theme.stroke
    ));
    svg.push_str(&body_svg);
    svg.push_str("</svg>\n");
    svg
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::AstBuilder;

    #[test]
    fn test_flowchart_while_do_until_and_if_else() {
        let src = r#"
visualizer flowchart

while happy
    clap[Clap Hands]
end while

do
    clapmore[Clap More]
until exhausted

if energy > 0 then
    encore[Take a Bow]
else
    rest[Rest]
end if
"#;
        let canvas = AstBuilder::new().build(src).expect("flowchart parse failed");
        let svg = render_flowchart_svg(&canvas);
        assert!(svg.contains("diagrammer-flowchart-svg"));
        assert!(svg.contains("happy?"), "Missing while diamond");
        assert!(svg.contains("exhausted?"), "Missing do-until diamond");
        assert!(svg.contains("energy &gt; 0?"), "Missing if diamond");
        assert!(svg.contains("Clap Hands") && svg.contains("Clap More"));
        assert!(svg.contains("Yes") && svg.contains("No"));
    }

    #[test]
    fn test_flowchart_renders_explicit_jump_edges() {
        let src = r#"
visualizer flowchart
newNode[New Node] #2563eb
build[Build & Package] #2563eb
if unit tests pass then
    stage[Deploy to Staging]
else
    rollback[Keep Previous Build]
end if
rollback > newNode
"#;
        let canvas = AstBuilder::new().build(src).expect("flowchart parse failed");
        let svg = render_flowchart_svg(&canvas);
        assert!(svg.contains(r##"stroke="#38bdf8""##), "Expected explicit jump edge stroke=#38bdf8 in flowchart SVG");
    }

    #[test]
    fn test_auto_block_edge_off_detaches_node_in_flowchart_and_edge_on_chains_in_layered() {
        // 1. Flowchart with `auto { edge { connect off } node { shape roundedbox } }` detaches `newNode` into side lane
        let flow_src = r#"
visualizer flowchart
auto {
    edge {
        connect off
    }
    node {
        shape roundedbox
    }
}
newNode[Side Target] #2563eb
auto {
    edge {
        connect on
    }
}
build[Build & Package]
if tests pass then
    stage[Deploy]
else
    rollback[Rollback]
end if
rollback > newNode
"#;
        let flow_canvas = AstBuilder::new().build(flow_src).expect("auto flowchart parse failed");
        let flow_svg = render_flowchart_svg(&flow_canvas);
        assert!(flow_svg.contains("Side Target"));
        assert!(flow_svg.contains(r##"stroke="#38bdf8""##));

        // 2. Layered with nested `auto { node { shape database } edge { connect on } future_block { x 42 } }`
        let layered_src = r#"
visualizer layered
auto {
    node {
        shape database
    }
    edge {
        connect on
    }
    future_section {
        unknown_opt 42
    }
}
a[Step A]
b[Step B]
c[Step C]
auto {
    edge {
        connect off
    }
}
standalone[Standalone]
"#;
        let layered_canvas = AstBuilder::new().build(layered_src).expect("auto layered parse failed");
        let edges = layered_canvas.get_edges();
        assert!(edges.iter().any(|e| e.left == "a" && e.right == "b"), "Expected auto edge a > b");
        assert!(edges.iter().any(|e| e.left == "b" && e.right == "c"), "Expected auto edge b > c");
        assert!(!edges.iter().any(|e| e.left == "c" && e.right == "standalone"), "standalone must NOT be auto-chained after auto {{ edge {{ connect off }} }}");
        let va_shape = layered_canvas
            .get_flattened_vertices()
            .into_iter()
            .find_map(|obj| match obj {
                GraphObject::Vertex(v) if v.name == "a" => v.shape.clone(),
                GraphObject::VertexRef { vertex } if vertex.name == "a" => vertex.shape.clone(),
                _ => None,
            });
        assert_eq!(va_shape.as_deref(), Some("database"));

        // 3. User-defined custom shape via `define MySensor { ... }` inside `auto { node { shape MySensor } }`
        let custom_src = r#"
visualizer layered
define MySensor(width=120, height=48) {
    rectangle(x=0, y=0, w=120, h=48, rx=6)
}
auto {
    node {
        shape MySensor
    }
    edge {
        connect on
    }
}
s1[Temp Sensor]
s2[Humidity Sensor]
"#;
        let custom_canvas = AstBuilder::new().build(custom_src).expect("auto custom shape parse failed");
        let s1_shape = custom_canvas
            .get_flattened_vertices()
            .into_iter()
            .find_map(|obj| match obj {
                GraphObject::Vertex(v) if v.name == "s1" => v.shape.clone(),
                GraphObject::VertexRef { vertex } if vertex.name == "s1" => vertex.shape.clone(),
                _ => None,
            });
        assert_eq!(s1_shape.as_deref(), Some("MySensor"), "Expected user-defined custom shape MySensor");
        assert!(custom_canvas.get_edges().iter().any(|e| e.left == "s1" && e.right == "s2"));

        // 4. Lenient flat block + one-liner forms (`auto { node shape taxi; edge connect on }` & `auto edge connect off`)
        let lenient_src = r#"
visualizer layered
define taxi(width=80, height=40) {
    rectangle(x=0, y=0, w=80, h=40, rx=6)
}
auto {
    node shape taxi
    edge connect on
}
t1[Cab 1]
t2[Cab 2]
auto edge connect off
auto node shape cloud
t3[Cloud Node]
auto connect off
auto shape diamond
t4[Diamond Node]
"#;
        let lenient_canvas = AstBuilder::new().build(lenient_src).expect("lenient auto syntax parse failed");
        assert!(lenient_canvas.get_edges().iter().any(|e| e.left == "t1" && e.right == "t2"));
        assert!(!lenient_canvas.get_edges().iter().any(|e| e.left == "t2" && e.right == "t3"));
        assert!(!lenient_canvas.get_edges().iter().any(|e| e.left == "t3" && e.right == "t4"));
        let t1_shape = lenient_canvas.get_flattened_vertices().into_iter().find_map(|obj| match obj {
            GraphObject::Vertex(v) if v.name == "t1" => v.shape.clone(),
            GraphObject::VertexRef { vertex } if vertex.name == "t1" => vertex.shape.clone(),
            _ => None,
        });
        let t3_shape = lenient_canvas.get_flattened_vertices().into_iter().find_map(|obj| match obj {
            GraphObject::Vertex(v) if v.name == "t3" => v.shape.clone(),
            GraphObject::VertexRef { vertex } if vertex.name == "t3" => vertex.shape.clone(),
            _ => None,
        });
        let t4_shape = lenient_canvas.get_flattened_vertices().into_iter().find_map(|obj| match obj {
            GraphObject::Vertex(v) if v.name == "t4" => v.shape.clone(),
            GraphObject::VertexRef { vertex } if vertex.name == "t4" => vertex.shape.clone(),
            _ => None,
        });
        assert_eq!(t1_shape.as_deref(), Some("taxi"));
        assert_eq!(t3_shape.as_deref(), Some("cloud"));
        assert_eq!(t4_shape.as_deref(), Some("diamond"));
    }
}
