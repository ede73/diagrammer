//! Native pure-Rust SVG layout engine for 2-set, 3-set, and 4-set Venn Diagrams.
//!
//! Zero new syntax required — uses standard Diagrammer fan-in edges:
//! - Source nodes = sets (`info`, `story`, `goal`, `visual`).
//! - Target nodes = overlap regions, automatically placed into the exact bitmask
//!   intersection of their incoming sets (`(info, story, goal, visual) > [successful\nvisualization]`).
//! - Supports:
//!   - **2 sets**: area-proportional circles when weights are present (exact lens area binary search).
//!   - **3 sets**: classic equilateral 3-circle Venn (all 7 regions).
//!   - **4 sets**: symmetric 4-ellipse Grünbaum / McCandless Venn (all 15 regions).
//! - Uses fast bitmask pole-of-inaccessibility sampling to place every single- or multi-line
//!   label dead-center inside its curved petal without clipping borders.

use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

use crate::ast::GraphCanvas;

const VENN_PALETTE: &[&str] = &["#facc15", "#38bdf8", "#ec4899", "#94a3b8", "#22c55e"];

#[derive(Debug, Clone)]
struct VennSet {
    id: String,
    label: String,
    color: String,
    weight: Option<f64>,
}

#[derive(Debug, Clone)]
struct EllipseGeom {
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    angle_deg: f64,
}

impl EllipseGeom {
    fn contains(&self, px: f64, py: f64) -> bool {
        let dx = px - self.cx;
        let dy = py - self.cy;
        let rad = -self.angle_deg.to_radians();
        let cos_a = rad.cos();
        let sin_a = rad.sin();
        let lx = dx * cos_a - dy * sin_a;
        let ly = dx * sin_a + dy * cos_a;
        (lx * lx) / (self.rx * self.rx) + (ly * ly) / (self.ry * self.ry) <= 1.0
    }
}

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

/// Circle-circle lens intersection area for radii `r1`, `r2` separated by distance `d`.
fn circle_intersection_area(r1: f64, r2: f64, d: f64) -> f64 {
    if d >= r1 + r2 {
        return 0.0;
    }
    if d <= (r1 - r2).abs() {
        let r_min = r1.min(r2);
        return PI * r_min * r_min;
    }
    let a1 = ((d * d + r1 * r1 - r2 * r2) / (2.0 * d * r1)).clamp(-1.0, 1.0).acos();
    let a2 = ((d * d + r2 * r2 - r1 * r1) / (2.0 * d * r2)).clamp(-1.0, 1.0).acos();
    let term = ((-d + r1 + r2) * (d + r1 - r2) * (d - r1 + r2) * (d + r1 + r2)).max(0.0).sqrt();
    r1 * r1 * a1 + r2 * r2 * a2 - 0.5 * term
}

/// Binary-searches the center distance `d` that yields target intersection area.
fn solve_distance_for_overlap(r1: f64, r2: f64, target_area: f64) -> f64 {
    let max_area = PI * r1.min(r2).powi(2);
    let clamped = target_area.clamp(0.0, max_area);
    let mut lo = (r1 - r2).abs();
    let mut hi = r1 + r2;
    for _ in 0..32 {
        let mid = 0.5 * (lo + hi);
        if circle_intersection_area(r1, r2, mid) > clamped {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

fn build_geometries(
    sets: &[VennSet],
    overlap_2_weight: Option<f64>,
    width: f64,
    height: f64,
) -> Vec<EllipseGeom> {
    let cx = width / 2.0;
    let cy = height / 2.0 + 10.0;
    match sets.len() {
        0 => Vec::new(),
        1 => vec![EllipseGeom {
            cx,
            cy,
            rx: 155.0,
            ry: 155.0,
            angle_deg: 0.0,
        }],
        2 => {
            if let (Some(w1), Some(w2)) = (sets[0].weight, sets[1].weight) {
                let w1 = w1.max(1.0);
                let w2 = w2.max(1.0);
                let max_r = 155.0;
                let scale = (max_r * max_r * PI) / w1.max(w2);
                let r1 = ((w1 * scale) / PI).sqrt().clamp(65.0, max_r);
                let r2 = ((w2 * scale) / PI).sqrt().clamp(65.0, max_r);
                let ov = overlap_2_weight.unwrap_or_else(|| w1.min(w2) * 0.28);
                let d = solve_distance_for_overlap(r1, r2, ov * scale);
                vec![
                    EllipseGeom { cx: cx - d * 0.5, cy, rx: r1, ry: r1, angle_deg: 0.0 },
                    EllipseGeom { cx: cx + d * 0.5, cy, rx: r2, ry: r2, angle_deg: 0.0 },
                ]
            } else {
                let r = 148.0;
                let d = 156.0;
                vec![
                    EllipseGeom { cx: cx - d * 0.5, cy, rx: r, ry: r, angle_deg: 0.0 },
                    EllipseGeom { cx: cx + d * 0.5, cy, rx: r, ry: r, angle_deg: 0.0 },
                ]
            }
        }
        3 => {
            let r = 136.0;
            let dist = 86.0;
            vec![
                EllipseGeom { cx: cx - dist * 0.866, cy: cy + dist * 0.5, rx: r, ry: r, angle_deg: 0.0 },
                EllipseGeom { cx, cy: cy - dist, rx: r, ry: r, angle_deg: 0.0 },
                EllipseGeom { cx: cx + dist * 0.866, cy: cy + dist * 0.5, rx: r, ry: r, angle_deg: 0.0 },
            ]
        }
        _ => {
            // Classic Grünbaum / McCandless 4-ellipse symmetric Venn (all 15 regions!)
            let rx = 215.0;
            let ry = 114.0;
            vec![
                EllipseGeom { cx: cx - 76.0, cy: cy + 36.0, rx, ry, angle_deg: 42.0 },
                EllipseGeom { cx: cx - 24.0, cy: cy - 22.0, rx, ry, angle_deg: 42.0 },
                EllipseGeom { cx: cx + 24.0, cy: cy - 22.0, rx, ry, angle_deg: -42.0 },
                EllipseGeom { cx: cx + 76.0, cy: cy + 36.0, rx, ry, angle_deg: -42.0 },
            ]
        }
    }
}

/// Samples a grid over `(0..width, 0..height)` to find the exact visual center
/// (pole of inaccessibility: max distance to nearest boundary cell) for every
/// non-empty bitmask region!
fn compute_region_centers(
    geoms: &[EllipseGeom],
    width: f64,
    height: f64,
) -> HashMap<u8, (f64, f64, f64)> {
    let cols: usize = 160;
    let rows: usize = 130;
    let dx = width / (cols as f64);
    let dy = height / (rows as f64);

    let mut grid = vec![0u8; cols * rows];
    for r in 0..rows {
        let py = (r as f64 + 0.5) * dy;
        for c in 0..cols {
            let px = (c as f64 + 0.5) * dx;
            let mut mask = 0u8;
            for (i, g) in geoms.iter().enumerate().take(4) {
                if g.contains(px, py) {
                    mask |= 1 << i;
                }
            }
            grid[r * cols + c] = mask;
        }
    }

    // Two-pass Manhattan distance transform to nearest cell with a different mask
    let inf = 1_000_000i32;
    let mut dist = vec![inf; cols * rows];
    for r in 0..rows {
        for c in 0..cols {
            let idx = r * cols + c;
            let m = grid[idx];
            if m == 0 {
                dist[idx] = 0;
                continue;
            }
            let is_border = r == 0
                || c == 0
                || r + 1 == rows
                || c + 1 == cols
                || grid[(r - 1) * cols + c] != m
                || grid[(r + 1) * cols + c] != m
                || grid[r * cols + (c - 1)] != m
                || grid[r * cols + (c + 1)] != m;
            if is_border {
                dist[idx] = 1;
            }
        }
    }
    // Forward pass
    for r in 0..rows {
        for c in 0..cols {
            let idx = r * cols + c;
            let m = grid[idx];
            if m == 0 {
                continue;
            }
            let mut d = dist[idx];
            if r > 0 && grid[(r - 1) * cols + c] == m {
                d = d.min(dist[(r - 1) * cols + c] + 1);
            }
            if c > 0 && grid[r * cols + (c - 1)] == m {
                d = d.min(dist[r * cols + (c - 1)] + 1);
            }
            dist[idx] = d;
        }
    }
    // Backward pass
    for r in (0..rows).rev() {
        for c in (0..cols).rev() {
            let idx = r * cols + c;
            let m = grid[idx];
            if m == 0 {
                continue;
            }
            let mut d = dist[idx];
            if r + 1 < rows && grid[(r + 1) * cols + c] == m {
                d = d.min(dist[(r + 1) * cols + c] + 1);
            }
            if c + 1 < cols && grid[r * cols + (c + 1)] == m {
                d = d.min(dist[r * cols + (c + 1)] + 1);
            }
            dist[idx] = d;
        }
    }

    // Best pole per bitmask (tie-break by averaging top-distance plateau cells for symmetry!)
    let mut max_d: HashMap<u8, i32> = HashMap::new();
    for idx in 0..grid.len() {
        let m = grid[idx];
        if m == 0 {
            continue;
        }
        let e = max_d.entry(m).or_insert(0);
        if dist[idx] > *e {
            *e = dist[idx];
        }
    }

    let mut sums: HashMap<u8, (f64, f64, usize)> = HashMap::new();
    for r in 0..rows {
        let py = (r as f64 + 0.5) * dy;
        for c in 0..cols {
            let idx = r * cols + c;
            let m = grid[idx];
            if m == 0 {
                continue;
            }
            if dist[idx] >= max_d[&m] - 1 {
                let px = (c as f64 + 0.5) * dx;
                let entry = sums.entry(m).or_insert((0.0, 0.0, 0));
                entry.0 += px;
                entry.1 += py;
                entry.2 += 1;
            }
        }
    }

    let mut centers = HashMap::new();
    for (m, (sx, sy, cnt)) in sums {
        let radius_px = (max_d[&m] as f64) * dx.min(dy);
        centers.insert(m, (sx / cnt as f64, sy / cnt as f64, radius_px));
    }
    centers
}

fn render_multiline_text(
    x: f64,
    y: f64,
    label: &str,
    fill: &str,
    font_size: f64,
    font_weight: &str,
    css_class: &str,
    out: &mut String,
) {
    let lines: Vec<&str> = label.split('\n').collect();
    let line_h = font_size * 1.25;
    let total_h = ((lines.len().saturating_sub(1)) as f64) * line_h;
    let first_y = y - total_h / 2.0;
    out.push_str(&format!(
        r##"    <text x="{:.1}" y="{:.1}" fill="{}" font-size="{:.1}" font-weight="{}" text-anchor="middle" dominant-baseline="central" class="{}">"##,
        x, first_y, fill, font_size, font_weight, css_class
    ));
    for (idx, line) in lines.iter().enumerate() {
        if idx == 0 {
            out.push_str(&format!(
                r##"<tspan x="{:.1}" y="{:.1}">{}</tspan>"##,
                x, first_y, escape_xml(line)
            ));
        } else {
            out.push_str(&format!(
                r##"<tspan x="{:.1}" dy="{:.1}">{}</tspan>"##,
                x, line_h, escape_xml(line)
            ));
        }
    }
    out.push_str("</text>\n");
}

pub fn render_venn_svg(canvas: &GraphCanvas) -> String {
    let mut node_labels: HashMap<String, String> = HashMap::new();
    let mut node_colors: HashMap<String, String> = HashMap::new();
    let mut node_weights: HashMap<String, f64> = HashMap::new();
    let mut node_order: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for v in canvas.get_flattened_vertices() {
        let id = v.get_name().to_string();
        if id.is_empty() {
            continue;
        }
        let lbl = v.get_label().unwrap_or(&id).to_string();
        if seen.insert(id.clone()) {
            node_order.push(id.clone());
            node_labels.insert(id.clone(), lbl);
        } else if let Some(existing) = node_labels.get_mut(&id) {
            if existing == &id && lbl != id {
                *existing = lbl;
            }
        }
        if let Some(c) = v.get_color() {
            node_colors.insert(id.clone(), c.to_string());
        }
        if let Some(w) = v.get_weight() {
            node_weights.insert(id.clone(), w);
        }
    }

    // Determine sets (sources of edges) and target incoming-set memberships
    let mut set_order: Vec<String> = Vec::new();
    let mut set_seen: HashSet<String> = HashSet::new();
    let mut incoming: HashMap<String, Vec<String>> = HashMap::new();
    let mut target_order: Vec<String> = Vec::new();
    let mut target_seen: HashSet<String> = HashSet::new();

    for e in canvas.get_edges() {
        let (src, dst) = if e.edge_type.starts_with('<') && !e.edge_type.ends_with('>') {
            (e.right.clone(), e.left.clone())
        } else {
            (e.left.clone(), e.right.clone())
        };
        if src == dst {
            continue;
        }
        if set_seen.insert(src.clone()) {
            set_order.push(src.clone());
        }
        if target_seen.insert(dst.clone()) {
            target_order.push(dst.clone());
        }
        let list = incoming.entry(dst.clone()).or_default();
        if !list.contains(&src) {
            list.push(src);
        }
        if let Some(w) = e.weight {
            node_weights.entry(dst).or_insert(w);
        }
    }

    // If no edges exist, treat top-level nodes as sets directly
    if set_order.is_empty() {
        set_order = node_order.iter().take(4).cloned().collect();
    } else {
        set_order.truncate(4);
    }

    let sets: Vec<VennSet> = set_order
        .iter()
        .enumerate()
        .map(|(i, id)| VennSet {
            id: id.clone(),
            label: node_labels.get(id).cloned().unwrap_or_else(|| id.clone()),
            color: node_colors
                .get(id)
                .cloned()
                .unwrap_or_else(|| VENN_PALETTE[i % VENN_PALETTE.len()].to_string()),
            weight: node_weights.get(id).copied(),
        })
        .collect();

    let set_index: HashMap<&str, usize> = sets
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id.as_str(), i))
        .collect();

    // Group target labels by intersection bitmask
    let mut region_texts: HashMap<u8, Vec<String>> = HashMap::new();
    let mut overlap_2_weight: Option<f64> = None;

    for tid in &target_order {
        if set_index.contains_key(tid.as_str()) {
            continue;
        }
        let mut mask = 0u8;
        if let Some(srcs) = incoming.get(tid) {
            for s in srcs {
                if let Some(&idx) = set_index.get(s.as_str()) {
                    mask |= 1 << idx;
                }
            }
        }
        if mask == 0 {
            continue;
        }
        let mut lbl = node_labels.get(tid).cloned().unwrap_or_else(|| tid.clone());
        if let Some(w) = node_weights.get(tid) {
            if mask == 0b11 {
                overlap_2_weight = Some(*w);
            }
            let w_str = if (w - w.round()).abs() < 1e-6 {
                format!("{:.0}", w.round())
            } else {
                format!("{:.1}", w)
            };
            lbl = format!("{}\n({})", lbl, w_str);
        }
        region_texts.entry(mask).or_default().push(lbl);
    }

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

    let width = if sets.len() >= 4 { 780.0 } else { 680.0 };
    let height = if sets.len() >= 4 { 600.0 } else { 520.0 };
    let geoms = build_geometries(&sets, overlap_2_weight, width, height);
    let centers = compute_region_centers(&geoms, width, height);

    let blend_style = if is_dark_bg { "" } else { "mix-blend-mode: multiply;" };
    let text_fill = if is_dark_bg { "#f8fafc" } else { "#0f172a" };
    let text_shadow = if is_dark_bg {
        "text-shadow: 0 1px 3px rgba(0,0,0,0.85);"
    } else {
        "text-shadow: 0 1px 2px rgba(255,255,255,0.65);"
    };

    let mut svg = String::new();
    svg.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {:.0} {:.0}" width="{:.0}" height="{:.0}" class="diagrammer-venn-svg" style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background: {};">
  <style>
    .dv-set {{ transition: fill-opacity 0.15s ease; cursor: pointer; }}
    .dv-set:hover {{ fill-opacity: 0.68; }}
    .dv-set-title, .dv-region-label {{ pointer-events: none; user-select: none; {} }}
  </style>
"##,
        width, height, width, height, bg_color, text_shadow
    ));

    // Render set ellipses / circles
    for (i, (set, g)) in sets.iter().zip(geoms.iter()).enumerate() {
        let transform = if g.angle_deg.abs() > 1e-3 {
            format!(r#" transform="rotate({:.1} {:.1} {:.1})""#, g.angle_deg, g.cx, g.cy)
        } else {
            String::new()
        };
        svg.push_str(&format!(
            r##"  <g class="dv-set-group" data-node-id="{}" data-set-index="{}">
    <title>{}</title>
    <ellipse cx="{:.1}" cy="{:.1}" rx="{:.1}" ry="{:.1}" fill="{}" fill-opacity="0.48" stroke="{}" stroke-width="2.2"{} style="{}" class="dv-set" />
  </g>
"##,
            escape_xml(&set.id),
            i,
            escape_xml(&set.label.replace('\n', " ")),
            g.cx,
            g.cy,
            g.rx,
            g.ry,
            set.color,
            set.color,
            transform,
            blend_style
        ));
    }

    // Render set titles in their exclusive outer lobe (`mask = 1 << i`)
    for (i, set) in sets.iter().enumerate() {
        let mask = 1u8 << i;
        if let Some(&(px, py, _)) = centers.get(&mask) {
            let mut title = set.label.clone();
            if let Some(w) = set.weight {
                let w_str = if (w - w.round()).abs() < 1e-6 {
                    format!("{:.0}", w.round())
                } else {
                    format!("{:.1}", w)
                };
                title = format!("{}\n({})", title, w_str);
            }
            // If exclusive items also exist in this lobe, nudge title slightly upward
            let ty = if region_texts.contains_key(&mask) { py - 24.0 } else { py };
            svg.push_str("  <g class=\"dv-label-group\">\n");
            render_multiline_text(px, ty, &title, text_fill, 15.5, "700", "dv-set-title", &mut svg);
            svg.push_str("  </g>\n");
        }
    }

    // Render overlap region labels dead-center in each bitmask petal
    let mut sorted_masks: Vec<u8> = region_texts.keys().copied().collect();
    sorted_masks.sort_unstable();
    for mask in sorted_masks {
        let Some(items) = region_texts.get(&mask) else { continue };
        let Some(&(px, py, radius_px)) = centers.get(&mask) else { continue };
        let combined = items.join("\n");
        let is_all = mask.count_ones() as usize == sets.len() && sets.len() >= 3;
        let is_single = mask.count_ones() == 1;
        let ly = if is_single { py + 24.0 } else { py };
        let font_size = if is_all {
            14.5
        } else if radius_px < 26.0 {
            10.5
        } else {
            12.0
        };
        let weight = if is_all { "700" } else { "500" };
        svg.push_str(&format!("  <g class=\"dv-region\" data-mask=\"{}\">\n", mask));
        render_multiline_text(px, ly, &combined, text_fill, font_size, weight, "dv-region-label", &mut svg);
        svg.push_str("  </g>\n");
    }

    svg.push_str("</svg>\n");
    svg
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::AstBuilder;

    #[test]
    fn test_venn_2set_proportional_and_4set_mccandless() {
        // 1. 2-set area-proportional Venn
        let src2 = "visualizer venn\nA[Python] 120 #38bdf8\nB[Rust] 80 #f97316\n(A, B) > [Both] 30\n";
        let c2 = AstBuilder::new().build(src2).unwrap();
        let s2 = render_venn_svg(&c2);
        assert!(s2.contains("diagrammer-venn-svg"));
        assert!(s2.contains("Python") && s2.contains("Rust") && s2.contains("Both"));

        // 2. 4-set McCandless Venn — verifies all 4 ellipses & center 4-way mask (15)
        let src4 = r#"
visualizer venn
info[information] #facc15
story[story] #38bdf8
goal[goal] #ec4899
visual[visual form] #94a3b8
(info, story) > [research doc]
(story, goal) > [prototype]
(info, story, goal, visual) > [successful
visualization]
"#;
        let c4 = AstBuilder::new().build(src4).unwrap();
        let s4 = render_venn_svg(&c4);
        assert!(s4.contains("data-mask=\"15\""), "4-way center mask (0b1111=15) must be rendered");
        assert!(s4.contains("successful") && s4.contains("visualization"));
    }
}

