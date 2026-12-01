//! Native pure-Rust SVG layout engine for Weighted Chord Diagrams and
//! Grouped Circular (Hierarchical Edge Bundling) Diagrams.
//!
//! Two seamless modes from standard Diagrammer graphs:
//! 1. **Weighted Chord Diagram** (flat directed/weighted graph):
//!    - Outer colored arcs sized by each node's total flow (`Alfa`, `Bravo`, `Charlie`, `Delta`).
//!    - Inner translucent quadratic Bezier ribbons connecting source & target sub-arcs via center.
//! 2. **Grouped Circular Bundling** (when `{Group ...}` blocks contain leaf nodes):
//!    - Outer colored category arcs per group (`TRAFFIC`, `CHANNELS`, `PAYMENT`, `FULFILLMENT`).
//!    - Leaf nodes arranged radially around the ring with bundled interior Bezier curves.

use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

use crate::ast::{GraphCanvas, GraphObject};

const CHORD_PALETTE: &[&str] = &[
    "#0072bc", "#a800b8", "#eb7800", "#12a146", "#38bdf8", "#ec4899", "#f59e0b", "#6366f1",
    "#14b8a6", "#ef4444",
];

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

fn polar(cx: f64, cy: f64, r: f64, a: f64) -> (f64, f64) {
    (cx + r * a.cos(), cy + r * a.sin())
}

fn arc_path(cx: f64, cy: f64, r_in: f64, r_out: f64, a0: f64, a1: f64) -> String {
    let large = if (a1 - a0).abs() > PI { 1 } else { 0 };
    let (ox0, oy0) = polar(cx, cy, r_out, a0);
    let (ox1, oy1) = polar(cx, cy, r_out, a1);
    let (ix1, iy1) = polar(cx, cy, r_in, a1);
    let (ix0, iy0) = polar(cx, cy, r_in, a0);
    format!(
        "M {:.2} {:.2} A {:.2} {:.2} 0 {} 1 {:.2} {:.2} L {:.2} {:.2} A {:.2} {:.2} 0 {} 0 {:.2} {:.2} Z",
        ox0, oy0, r_out, r_out, large, ox1, oy1, ix1, iy1, r_in, r_in, large, ix0, iy0
    )
}

/// Quadratic Bezier ribbon connecting source arc `(sa0..sa1)` to target arc `(ta0..ta1)` on radius `r`.
fn chord_ribbon_path(cx: f64, cy: f64, r: f64, sa0: f64, sa1: f64, ta0: f64, ta1: f64) -> String {
    let (sx0, sy0) = polar(cx, cy, r, sa0);
    let (sx1, sy1) = polar(cx, cy, r, sa1);
    let (tx0, ty0) = polar(cx, cy, r, ta0);
    let (tx1, ty1) = polar(cx, cy, r, ta1);
    let s_large = if (sa1 - sa0).abs() > PI { 1 } else { 0 };
    let t_large = if (ta1 - ta0).abs() > PI { 1 } else { 0 };
    format!(
        "M {:.2} {:.2} A {:.2} {:.2} 0 {} 1 {:.2} {:.2} Q {:.2} {:.2} {:.2} {:.2} A {:.2} {:.2} 0 {} 1 {:.2} {:.2} Q {:.2} {:.2} {:.2} {:.2} Z",
        sx0, sy0, r, r, s_large, sx1, sy1,
        cx, cy, tx0, ty0,
        r, r, t_large, tx1, ty1,
        cx, cy, sx0, sy0
    )
}

#[derive(Debug, Clone)]
struct GroupInfo {
    id: String,
    label: String,
    color: String,
    members: Vec<String>,
}

pub fn render_chord_svg(canvas: &GraphCanvas) -> String {
    let mut labels: HashMap<String, String> = HashMap::new();
    let mut colors: HashMap<String, String> = HashMap::new();
    let mut node_order: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for v in canvas.get_flattened_vertices() {
        let id = v.get_name().to_string();
        if id.is_empty() {
            continue;
        }
        let lbl = v.get_label().unwrap_or(&id).replace('\n', " ");
        if seen.insert(id.clone()) {
            node_order.push(id.clone());
            labels.insert(id.clone(), lbl);
        } else if let Some(existing) = labels.get_mut(&id) {
            if existing == &id && lbl != id {
                *existing = lbl;
            }
        }
        if let Some(c) = v.get_color() {
            colors.insert(id, c.to_string());
        }
    }

    // Collect explicit user groups (excluding anonymous `is_inner_graph` fan-out containers)
    let mut groups: Vec<GroupInfo> = Vec::new();
    for (gi, obj) in canvas.objects.iter().enumerate() {
        if let GraphObject::Group(g) = obj {
            if g.is_inner_graph {
                continue;
            }
            let mut members = Vec::new();
            for v in g.get_flattened_vertices() {
                let vid = v.get_name().to_string();
                if !vid.is_empty() && !members.contains(&vid) {
                    members.push(vid);
                }
            }
            if !members.is_empty() {
                groups.push(GroupInfo {
                    id: g.name.clone(),
                    label: g.label.clone().unwrap_or_else(|| g.name.clone()),
                    color: g
                        .color
                        .clone()
                        .unwrap_or_else(|| CHORD_PALETTE[gi % CHORD_PALETTE.len()].to_string()),
                    members,
                });
            }
        }
    }

    // Theme detection: default to `transparent`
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
    let fg_text = if is_dark_bg { "#e2e8f0" } else { "#1e293b" };
    let divider_stroke = if is_dark_bg { "#0f172a" } else { "#ffffff" };

    if groups.len() >= 2 {
        return render_grouped_radial_bundling(
            canvas,
            &groups,
            &labels,
            bg_color,
            fg_text,
            divider_stroke,
        );
    }

    render_weighted_chord(
        canvas,
        &node_order,
        &labels,
        &colors,
        bg_color,
        fg_text,
        divider_stroke,
    )
}

fn render_weighted_chord(
    canvas: &GraphCanvas,
    node_order: &[String],
    labels: &HashMap<String, String>,
    colors: &HashMap<String, String>,
    bg_color: &str,
    fg_text: &str,
    divider_stroke: &str,
) -> String {
    let mut edges: Vec<(String, String, f64, Option<String>)> = Vec::new();
    let mut totals: HashMap<String, f64> = HashMap::new();

    for e in canvas.get_edges() {
        let (src, dst) = if e.edge_type.starts_with('<') && !e.edge_type.ends_with('>') {
            (e.right.clone(), e.left.clone())
        } else {
            (e.left.clone(), e.right.clone())
        };
        let w = e.weight.unwrap_or(10.0).max(0.5);
        *totals.entry(src.clone()).or_insert(0.0) += w;
        if src != dst {
            *totals.entry(dst.clone()).or_insert(0.0) += w;
        }
        let clr = if e.has_explicit_color {
            e.color.clone()
        } else {
            None
        };
        edges.push((src, dst, w, clr));
    }

    let active_nodes: Vec<String> = node_order
        .iter()
        .filter(|id| totals.get(*id).copied().unwrap_or(0.0) > 0.0 || edges.is_empty())
        .cloned()
        .collect();

    let n = active_nodes.len().max(1);
    let pad_angle = if n <= 1 { 0.0 } else { (0.045_f64).min(PI / (n as f64 * 2.0)) };
    let usable_angle = (2.0 * PI - pad_angle * (n as f64)).max(0.1);
    let grand_total: f64 = active_nodes
        .iter()
        .map(|id| totals.get(id).copied().unwrap_or(1.0))
        .sum::<f64>()
        .max(1e-6);

    let width = 700.0;
    let height = 620.0;
    let cx = width / 2.0;
    let cy = height / 2.0;
    let r_out = 225.0;
    let r_in = 198.0;

    let mut node_arcs: HashMap<String, (f64, f64, String)> = HashMap::new();
    let mut node_cursor: HashMap<String, f64> = HashMap::new();
    let mut angle_cursor = -PI / 2.0;

    for (idx, id) in active_nodes.iter().enumerate() {
        let tot = totals.get(id).copied().unwrap_or(1.0);
        let span = (tot / grand_total) * usable_angle;
        let a0 = angle_cursor;
        let a1 = angle_cursor + span;
        angle_cursor = a1 + pad_angle;
        let clr = colors
            .get(id)
            .cloned()
            .unwrap_or_else(|| CHORD_PALETTE[idx % CHORD_PALETTE.len()].to_string());
        node_arcs.insert(id.clone(), (a0, a1, clr));
        node_cursor.insert(id.clone(), a0);
    }

    let mut svg = String::new();
    svg.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {:.0} {:.0}" width="{:.0}" height="{:.0}" class="diagrammer-chord-svg" style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background: {};">
  <style>
    .dc-ribbon {{ fill-opacity: 0.48; transition: fill-opacity 0.15s ease; cursor: pointer; }}
    .dc-ribbon:hover {{ fill-opacity: 0.85; }}
    .dc-arc {{ transition: filter 0.15s ease; cursor: pointer; }}
    .dc-arc:hover {{ filter: brightness(1.1); }}
  </style>
"##,
        width, height, width, height, bg_color
    ));

    // Render ribbons first so outer arcs sit crisply on top
    svg.push_str("  <g class=\"dc-ribbons\">\n");
    for (src, dst, w, explicit_clr) in &edges {
        let Some(&(sa_start, sa_end, ref src_clr)) = node_arcs.get(src) else { continue };
        let Some(&(ta_start, ta_end, _)) = node_arcs.get(dst) else { continue };
        let s_tot = totals.get(src).copied().unwrap_or(1.0).max(1e-6);
        let t_tot = totals.get(dst).copied().unwrap_or(1.0).max(1e-6);
        let s_span = (w / s_tot) * (sa_end - sa_start);
        let t_span = (w / t_tot) * (ta_end - ta_start);

        let sa0 = *node_cursor.get(src).unwrap_or(&sa_start);
        let sa1 = (sa0 + s_span).min(sa_end);
        node_cursor.insert(src.clone(), sa1);

        let (ta0, ta1) = if src == dst {
            (sa0, sa1)
        } else {
            let t0 = *node_cursor.get(dst).unwrap_or(&ta_start);
            let t1 = (t0 + t_span).min(ta_end);
            node_cursor.insert(dst.clone(), t1);
            (t0, t1)
        };

        let fill = explicit_clr.as_deref().unwrap_or(src_clr.as_str());
        let s_lbl = labels.get(src).map(|s| s.as_str()).unwrap_or(src);
        let t_lbl = labels.get(dst).map(|s| s.as_str()).unwrap_or(dst);
        let d = chord_ribbon_path(cx, cy, r_in - 1.5, sa0, sa1, ta0, ta1);
        svg.push_str(&format!(
            r##"    <path d="{}" fill="{}" stroke="{}" stroke-width="0.6" stroke-opacity="0.45" class="dc-ribbon" data-from="{}" data-to="{}"><title>{} → {}: {:.0}</title></path>
"##,
            d,
            fill,
            fill,
            escape_xml(src),
            escape_xml(dst),
            escape_xml(s_lbl),
            escape_xml(t_lbl),
            w
        ));
    }
    svg.push_str("  </g>\n");

    // Render outer arcs & labels
    svg.push_str("  <g class=\"dc-arcs\">\n");
    for id in &active_nodes {
        let Some(&(a0, a1, ref clr)) = node_arcs.get(id) else { continue };
        let lbl = labels.get(id).map(|s| s.as_str()).unwrap_or(id);
        let d = arc_path(cx, cy, r_in, r_out, a0, a1);
        let mid = (a0 + a1) / 2.0;
        let (lx, ly) = polar(cx, cy, r_out + 18.0, mid);
        let anchor = if mid.cos() > 0.15 {
            "start"
        } else if mid.cos() < -0.15 {
            "end"
        } else {
            "middle"
        };
        svg.push_str(&format!(
            r##"    <g class="dc-arc" data-node-id="{}">
      <title>{}</title>
      <path d="{}" fill="{}" stroke="{}" stroke-width="2" />
      <text x="{:.1}" y="{:.1}" fill="{}" font-size="14" font-weight="600" text-anchor="{}" dominant-baseline="central">{}</text>
    </g>
"##,
            escape_xml(id),
            escape_xml(lbl),
            d,
            clr,
            divider_stroke,
            lx,
            ly,
            fg_text,
            anchor,
            escape_xml(lbl)
        ));
    }
    svg.push_str("  </g>\n");
    svg.push_str("</svg>\n");
    svg
}

/// Renders a Grouped Circular / Hierarchical Edge Bundling diagram when `{Group ...}` blocks exist.
fn render_grouped_radial_bundling(
    canvas: &GraphCanvas,
    groups: &[GroupInfo],
    labels: &HashMap<String, String>,
    bg_color: &str,
    fg_text: &str,
    divider_stroke: &str,
) -> String {
    let width = 820.0;
    let height = 760.0;
    let cx = width / 2.0;
    let cy = height / 2.0;
    let r_ring_in = 200.0;
    let r_ring_out = 218.0;
    let r_bundle = 92.0; // group radial control-point radius (creates Holten bundling!)

    let total_members: usize = groups.iter().map(|g| g.members.len()).sum::<usize>().max(1);
    let group_gap = 0.06;
    let usable = (2.0 * PI - group_gap * (groups.len() as f64)).max(0.2);

    let mut node_angle: HashMap<String, f64> = HashMap::new();
    let mut node_group_mid: HashMap<String, f64> = HashMap::new();
    let mut node_group_color: HashMap<String, String> = HashMap::new();
    let mut group_arcs: Vec<(&GroupInfo, f64, f64)> = Vec::new();

    let mut cursor = -PI / 2.0;
    for g in groups {
        let span = (g.members.len() as f64 / total_members as f64) * usable;
        let a0 = cursor;
        let a1 = cursor + span;
        let g_mid = (a0 + a1) / 2.0;
        cursor = a1 + group_gap;
        group_arcs.push((g, a0, a1));

        let m_count = g.members.len();
        for (mi, mid_id) in g.members.iter().enumerate() {
            let frac = (mi as f64 + 0.5) / (m_count as f64);
            let na = a0 + frac * (a1 - a0);
            node_angle.insert(mid_id.clone(), na);
            node_group_mid.insert(mid_id.clone(), g_mid);
            node_group_color.insert(mid_id.clone(), g.color.clone());
        }
    }

    let mut svg = String::new();
    svg.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {:.0} {:.0}" width="{:.0}" height="{:.0}" class="diagrammer-chord-svg diagrammer-radial-bundling" style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background: {};">
  <style>
    .dc-bundle-edge {{ fill: none; stroke-opacity: 0.58; transition: stroke-opacity 0.15s ease, stroke-width 0.15s ease; cursor: pointer; }}
    .dc-bundle-edge:hover {{ stroke-opacity: 1.0; stroke-width: 3.2; }}
    .dc-arc {{ transition: filter 0.15s ease; cursor: pointer; }}
    .dc-arc:hover {{ filter: brightness(1.1); }}
  </style>
"##,
        width, height, width, height, bg_color
    ));

    // Bundled interior cubic Bezier curves pulling through each endpoint's group radial hub
    svg.push_str("  <g class=\"dc-ribbons\">\n");
    for e in canvas.get_edges() {
        let (src, dst) = if e.edge_type.starts_with('<') && !e.edge_type.ends_with('>') {
            (&e.right, &e.left)
        } else {
            (&e.left, &e.right)
        };
        let (Some(&sa), Some(&ta)) = (node_angle.get(src), node_angle.get(dst)) else {
            continue;
        };
        let (sx, sy) = polar(cx, cy, r_ring_in - 6.0, sa);
        let (tx, ty) = polar(cx, cy, r_ring_in - 6.0, ta);
        let (c1x, c1y) = polar(cx, cy, r_bundle, *node_group_mid.get(src).unwrap_or(&sa));
        let (c2x, c2y) = polar(cx, cy, r_bundle, *node_group_mid.get(dst).unwrap_or(&ta));
        let stroke = if e.has_explicit_color {
            e.color.as_deref().unwrap_or("#38bdf8")
        } else {
            node_group_color.get(src).map(|s| s.as_str()).unwrap_or("#38bdf8")
        };
        let sw = e.weight.map(|w| (w.sqrt() * 0.6).clamp(1.4, 5.5)).unwrap_or(1.8);
        let s_lbl = labels.get(src).map(|s| s.as_str()).unwrap_or(src);
        let t_lbl = labels.get(dst).map(|s| s.as_str()).unwrap_or(dst);
        svg.push_str(&format!(
            r##"    <path d="M {:.2} {:.2} C {:.2} {:.2}, {:.2} {:.2}, {:.2} {:.2}" stroke="{}" stroke-width="{:.1}" class="dc-bundle-edge dc-ribbon" data-from="{}" data-to="{}"><title>{} → {}</title></path>
"##,
            sx, sy, c1x, c1y, c2x, c2y, tx, ty, stroke, sw,
            escape_xml(src), escape_xml(dst), escape_xml(s_lbl), escape_xml(t_lbl)
        ));
    }
    svg.push_str("  </g>\n");

    // Outer category group arcs + radial member nodes & labels
    svg.push_str("  <g class=\"dc-arcs\">\n");
    for &(g, a0, a1) in &group_arcs {
        let d = arc_path(cx, cy, r_ring_in, r_ring_out, a0, a1);
        let g_mid = (a0 + a1) / 2.0;
        let (gx, gy) = polar(cx, cy, r_ring_out + 115.0, g_mid);
        let g_anchor = if g_mid.cos() > 0.15 {
            "start"
        } else if g_mid.cos() < -0.15 {
            "end"
        } else {
            "middle"
        };
        svg.push_str(&format!(
            r##"    <g class="dc-arc" data-group-id="{}">
      <title>{}</title>
      <path d="{}" fill="{}" stroke="{}" stroke-width="2" />
      <text x="{:.1}" y="{:.1}" fill="{}" font-size="13.5" font-weight="700" text-anchor="{}" dominant-baseline="central">{}</text>
    </g>
"##,
            escape_xml(&g.id),
            escape_xml(&g.label),
            d,
            g.color,
            divider_stroke,
            gx,
            gy,
            g.color,
            g_anchor,
            escape_xml(&g.label)
        ));

        for mid_id in &g.members {
            let Some(&na) = node_angle.get(mid_id) else { continue };
            let (nx, ny) = polar(cx, cy, r_ring_in - 6.0, na);
            let (lx, ly) = polar(cx, cy, r_ring_out + 14.0, na);
            let deg = na.to_degrees();
            let (rot, anchor) = if na.cos() < 0.0 {
                (deg + 180.0, "end")
            } else {
                (deg, "start")
            };
            let lbl = labels.get(mid_id).map(|s| s.as_str()).unwrap_or(mid_id);
            svg.push_str(&format!(
                r##"    <g class="dc-member" data-node-id="{}">
      <circle cx="{:.1}" cy="{:.1}" r="3.8" fill="{}" stroke="{}" stroke-width="1.2" />
      <text x="{:.1}" y="{:.1}" fill="{}" font-size="11.5" text-anchor="{}" dominant-baseline="central" transform="rotate({:.1} {:.1} {:.1})">{}</text>
    </g>
"##,
                escape_xml(mid_id),
                nx,
                ny,
                g.color,
                divider_stroke,
                lx,
                ly,
                fg_text,
                anchor,
                rot,
                lx,
                ly,
                escape_xml(lbl)
            ));
        }
    }
    svg.push_str("  </g>\n");
    svg.push_str("</svg>\n");
    svg
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::AstBuilder;

    #[test]
    fn test_weighted_chord_and_grouped_radial_bundling() {
        // 1. Weighted Chord Diagram
        let src = r#"
visualizer chord
Alfa #0072bc
Bravo #a800b8
Charlie #eb7800
Delta #12a146
data {
    Alfa > Bravo 42
    Bravo > Charlie 28
    Charlie > Delta 19
    Delta > Alfa 35
}
"#;
        let c = AstBuilder::new().build(src).unwrap();
        let svg = render_chord_svg(&c);
        assert!(svg.contains("diagrammer-chord-svg"));
        assert!(svg.contains("dc-ribbon") && svg.contains("Alfa") && svg.contains("Delta"));

        // 2. Grouped Circular Bundling
        let grp_src = r#"
visualizer chord
{TRAFFIC #0ea5e9; TRAFFIC SOURCES
    seo[SEO]
    ads[Paid Ads]
}
{CHANNELS #f59e0b; RETAIL CHANNELS
    web[Web Store]
    mobile[Mobile App]
}
seo > web
ads > mobile
"#;
        let c2 = AstBuilder::new().build(grp_src).unwrap();
        let svg2 = render_chord_svg(&c2);
        assert!(svg2.contains("diagrammer-radial-bundling"));
        assert!(svg2.contains("dc-bundle-edge") && svg2.contains("TRAFFIC SOURCES"));
    }
}

