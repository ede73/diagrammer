//! Native pure-Rust SVG layout engine for Pie, Donut, and Multi-level Pie (Sunburst) charts.
//!
//! Supports two seamless modes from the same Diagrammer graph:
//! 1. **Single-level Pie / Donut** (standalone weighted nodes, e.g. from inline weights or `data { csv { ... } }`):
//!    - Clean legend row, outer radial percentage callout ticks, crisp slice dividers.
//! 2. **Multi-level Pie / Sunburst** (hierarchical tree `A > (B 62%, C)`, `B > (F, G, H, I)`):
//!    - Single root rendered as solid center circle; concentric annular rings per depth.
//!    - Auto-remainder math: omitted siblings absorb remaining budget (100% - sum) equally.
//!    - Parent-hue color inheritance with gentle lightness stepping unless overridden.

use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

use crate::ast::GraphCanvas;

const DEFAULT_PALETTE: &[&str] = &[
    "#4f81bd", "#92c553", "#ff8559", "#c093ff", "#38bdf8", "#f59e0b", "#ec4899", "#10b981",
    "#6366f1", "#ef4444", "#14b8a6", "#a855f7",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieStyle {
    Pie,
    Donut,
    MultiPie,
}

#[derive(Debug, Clone)]
struct PieNodeInfo {
    id: String,
    label: String,
    color: Option<String>,
    weight: Option<(f64, bool)>,
}

#[derive(Debug, Clone)]
struct SliceTree {
    id: String,
    label: String,
    color: String,
    /// Relative share within parent (normalized later)
    share: f64,
    /// Absolute raw value if known (for tooltip)
    raw_value: Option<(f64, bool)>,
    children: Vec<SliceTree>,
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
        6 | 8 => {
            let r = u8::from_str_radix(&h[0..2], 16).ok()?;
            let g = u8::from_str_radix(&h[2..4], 16).ok()?;
            let b = u8::from_str_radix(&h[4..6], 16).ok()?;
            Some((r, g, b))
        }
        3 | 4 => {
            let r = u8::from_str_radix(&h[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&h[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&h[2..3], 16).ok()? * 17;
            Some((r, g, b))
        }
        _ => None,
    }
}

/// Returns a light or dark readable text color for a given `#rgb`/`#rgba`/`#rrggbb`/`#rrggbbaa` background.
fn contrast_text_color(hex: &str) -> &'static str {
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

/// Shifts lightness of a hex color (`factor > 0` lightens toward white, `< 0` darkens toward black),
/// preserving any alpha suffix on 8-digit `#RRGGBBAA` colors.
fn shade_hex_color(hex: &str, factor: f64) -> String {
    let Some((r, g, b)) = parse_hex_rgb(hex) else {
        return hex.to_string();
    };
    let alpha_suffix = hex
        .trim()
        .strip_prefix('#')
        .and_then(|h| if h.len() == 8 { Some(&h[6..8]) } else { None });
    let adjust = |c: u8| -> u8 {
        let cf = c as f64;
        let out = if factor >= 0.0 {
            cf + (255.0 - cf) * factor.min(0.85)
        } else {
            cf * (1.0 + factor.max(-0.85))
        };
        out.round().clamp(0.0, 255.0) as u8
    };
    match alpha_suffix {
        Some(a) => format!("#{:02x}{:02x}{:02x}{}", adjust(r), adjust(g), adjust(b), a),
        None => format!("#{:02x}{:02x}{:02x}", adjust(r), adjust(g), adjust(b)),
    }
}

fn format_pct(pct: f64) -> String {
    let rounded = (pct * 10.0).round() / 10.0;
    if (rounded - rounded.round()).abs() < 1e-6 {
        format!("{:.0}%", rounded)
    } else {
        format!("{:.1}%", rounded)
    }
}

fn polar_to_cartesian(cx: f64, cy: f64, r: f64, angle_rad: f64) -> (f64, f64) {
    (cx + r * angle_rad.cos(), cy + r * angle_rad.sin())
}

/// Generates an SVG `<path d="...">` for an annular sector (or pie wedge when `r_in <= 0.01`).
fn annular_sector_path(
    cx: f64,
    cy: f64,
    r_in: f64,
    r_out: f64,
    start_angle: f64,
    end_angle: f64,
) -> String {
    let sweep = (end_angle - start_angle).abs();
    // Guard against degenerate 360-degree single-slice arc (split into two 180-degree arcs)
    if sweep >= 2.0 * PI - 1e-4 {
        let mid = start_angle + PI;
        let (ox0, oy0) = polar_to_cartesian(cx, cy, r_out, start_angle);
        let (ox1, oy1) = polar_to_cartesian(cx, cy, r_out, mid);
        if r_in <= 0.01 {
            return format!(
                "M {:.2} {:.2} A {:.2} {:.2} 0 1 1 {:.2} {:.2} A {:.2} {:.2} 0 1 1 {:.2} {:.2} Z",
                ox0, oy0, r_out, r_out, ox1, oy1, r_out, r_out, ox0, oy0
            );
        } else {
            let (ix0, iy0) = polar_to_cartesian(cx, cy, r_in, start_angle);
            let (ix1, iy1) = polar_to_cartesian(cx, cy, r_in, mid);
            return format!(
                "M {:.2} {:.2} A {:.2} {:.2} 0 1 1 {:.2} {:.2} A {:.2} {:.2} 0 1 1 {:.2} {:.2} Z M {:.2} {:.2} A {:.2} {:.2} 0 1 0 {:.2} {:.2} A {:.2} {:.2} 0 1 0 {:.2} {:.2} Z",
                ox0, oy0, r_out, r_out, ox1, oy1, r_out, r_out, ox0, oy0,
                ix0, iy0, r_in, r_in, ix1, iy1, r_in, r_in, ix0, iy0
            );
        }
    }

    let large_arc = if sweep > PI { 1 } else { 0 };
    let (ox0, oy0) = polar_to_cartesian(cx, cy, r_out, start_angle);
    let (ox1, oy1) = polar_to_cartesian(cx, cy, r_out, end_angle);

    if r_in <= 0.01 {
        format!(
            "M {:.2} {:.2} L {:.2} {:.2} A {:.2} {:.2} 0 {} 1 {:.2} {:.2} Z",
            cx, cy, ox0, oy0, r_out, r_out, large_arc, ox1, oy1
        )
    } else {
        let (ix1, iy1) = polar_to_cartesian(cx, cy, r_in, end_angle);
        let (ix0, iy0) = polar_to_cartesian(cx, cy, r_in, start_angle);
        format!(
            "M {:.2} {:.2} A {:.2} {:.2} 0 {} 1 {:.2} {:.2} L {:.2} {:.2} A {:.2} {:.2} 0 {} 0 {:.2} {:.2} Z",
            ox0, oy0, r_out, r_out, large_arc, ox1, oy1, ix1, iy1, r_in, r_in, large_arc, ix0, iy0
        )
    }
}

/// Computes normalized weights for a list of sibling items, applying the auto-remainder rule:
/// - If any sibling uses `%`: unspecified siblings split `max(0, 100 - sum_pct)` equally.
/// - Else if `parent_total` is given and exceeds `sum_explicit`: unspecified siblings split `parent_total - sum_explicit` equally.
/// - Else if some siblings have explicit raw values: unspecified siblings receive the average explicit value.
/// - Else (no weights at all): equal share (1.0 each).
fn resolve_sibling_shares(
    raw_weights: &[Option<(f64, bool)>],
    parent_total: Option<f64>,
) -> Vec<f64> {
    let n = raw_weights.len();
    if n == 0 {
        return Vec::new();
    }
    let any_pct = raw_weights.iter().any(|w| matches!(w, Some((_, true))));
    let any_explicit = raw_weights.iter().any(|w| w.is_some());
    let missing_count = raw_weights.iter().filter(|w| w.is_none()).count();

    if !any_explicit {
        return vec![1.0; n];
    }

    if any_pct {
        let sum_pct: f64 = raw_weights
            .iter()
            .filter_map(|w| w.map(|(v, _)| v.max(0.0)))
            .sum();
        let rem = (100.0 - sum_pct).max(0.0);
        let per_missing = if missing_count > 0 {
            if rem > 1e-6 {
                rem / (missing_count as f64)
            } else {
                10.0 / (missing_count as f64)
            }
        } else {
            0.0
        };
        return raw_weights
            .iter()
            .map(|w| w.map(|(v, _)| v.max(0.0)).unwrap_or(per_missing))
            .collect();
    }

    let sum_explicit: f64 = raw_weights
        .iter()
        .filter_map(|w| w.map(|(v, _)| v.max(0.0)))
        .sum();
    let explicit_count = n - missing_count;
    let per_missing = if missing_count > 0 {
        if let Some(pt) = parent_total {
            if pt > sum_explicit {
                (pt - sum_explicit) / (missing_count as f64)
            } else {
                (sum_explicit / (explicit_count.max(1) as f64)).max(1.0)
            }
        } else {
            (sum_explicit / (explicit_count.max(1) as f64)).max(1.0)
        }
    } else {
        0.0
    };

    raw_weights
        .iter()
        .map(|w| w.map(|(v, _)| v.max(0.0)).unwrap_or(per_missing))
        .collect()
}

fn tree_depth(nodes: &[SliceTree]) -> usize {
    nodes
        .iter()
        .map(|n| 1 + tree_depth(&n.children))
        .max()
        .unwrap_or(0)
}

fn render_centered_text(
    x: f64,
    y: f64,
    label: &str,
    fill: &str,
    font_size: f64,
    font_weight: &str,
    out: &mut String,
) {
    let lines: Vec<&str> = label.split('\n').collect();
    if lines.len() <= 1 {
        out.push_str(&format!(
            r##"    <text x="{:.1}" y="{:.1}" fill="{}" font-size="{:.1}" font-weight="{}" text-anchor="middle" dominant-baseline="central" class="dp-slice-label">{}</text>
"##,
            x, y, fill, font_size, font_weight, escape_xml(label)
        ));
    } else {
        let line_h = font_size * 1.2;
        let total_h = ((lines.len() - 1) as f64) * line_h;
        let first_y = y - total_h / 2.0;
        out.push_str(&format!(
            r##"    <text x="{:.1}" y="{:.1}" fill="{}" font-size="{:.1}" font-weight="{}" text-anchor="middle" dominant-baseline="central" class="dp-slice-label">"##,
            x, first_y, fill, font_size, font_weight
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
}

pub fn render_pie_svg(canvas: &GraphCanvas, style: PieStyle) -> String {
    let mut node_map: HashMap<String, PieNodeInfo> = HashMap::new();
    let mut node_order: Vec<String> = Vec::new();

    for v in canvas.get_flattened_vertices() {
        let id = v.get_name().to_string();
        if id.is_empty() {
            continue;
        }
        let label = v.get_label().unwrap_or(&id).to_string();
        let color = v.get_color().map(|s| s.to_string());
        let weight = v.get_weight().map(|w| (w, v.get_weight_is_percent()));
        if !node_map.contains_key(&id) {
            node_order.push(id.clone());
            node_map.insert(
                id.clone(),
                PieNodeInfo {
                    id,
                    label,
                    color,
                    weight,
                },
            );
        } else if let Some(existing) = node_map.get_mut(&id) {
            if existing.label == existing.id && label != id {
                existing.label = label;
            }
            if existing.color.is_none() && color.is_some() {
                existing.color = color;
            }
            if existing.weight.is_none() && weight.is_some() {
                existing.weight = weight;
            }
        }
    }

    // Build parent -> [(child_id, edge_weight)] adjacency from directed edges
    let mut children_map: HashMap<String, Vec<(String, Option<(f64, bool)>)>> = HashMap::new();
    let mut has_parent: HashSet<String> = HashSet::new();
    let mut edge_count = 0usize;

    for e in canvas.get_edges() {
        let (parent, child) = if e.edge_type.starts_with('<') && !e.edge_type.ends_with('>') {
            (e.right.clone(), e.left.clone())
        } else {
            (e.left.clone(), e.right.clone())
        };
        if parent == child {
            continue;
        }
        let ew = e.weight.map(|w| (w, e.weight_is_percent.unwrap_or(false)));
        let list = children_map.entry(parent).or_default();
        if !list.iter().any(|(c, _)| c == &child) {
            list.push((child.clone(), ew));
            has_parent.insert(child);
            edge_count += 1;
        }
    }

    // Theme detection: default to `transparent` so the host canvas theme shines through cleanly
    let bg_color = canvas
        .theme
        .as_ref()
        .and_then(|t| t.background.as_deref())
        .unwrap_or("transparent");
    let is_transparent = bg_color.eq_ignore_ascii_case("transparent")
        || bg_color.trim().strip_prefix('#').map(|h| h.len() == 8 && &h[6..8] == "00").unwrap_or(false);
    let is_dark_bg = if is_transparent {
        true
    } else {
        parse_hex_rgb(bg_color)
            .map(|(r, g, b)| 0.299 * (r as f64) + 0.587 * (g as f64) + 0.114 * (b as f64) < 128.0)
            .unwrap_or(false)
    };
    let fg_text = if is_dark_bg { "#e2e8f0" } else { "#1e293b" };
    let muted_text = if is_dark_bg { "#cbd5e1" } else { "#475569" };
    let divider_stroke = if is_transparent {
        "#0f172a"
    } else if is_dark_bg {
        "#0f172a"
    } else {
        "#ffffff"
    };

    // Determine single-level vs multi-level
    let is_hierarchical = edge_count > 0;

    if !is_hierarchical {
        return render_single_level_pie(
            &node_order,
            &node_map,
            style == PieStyle::Donut,
            bg_color,
            fg_text,
            muted_text,
            divider_stroke,
        );
    }

    // Multi-level pie / sunburst: find roots (in-degree 0)
    let mut roots: Vec<String> = node_order
        .iter()
        .filter(|id| !has_parent.contains(*id) && (children_map.contains_key(*id) || node_order.len() == 1))
        .cloned()
        .collect();
    if roots.is_empty() && !node_order.is_empty() {
        roots.push(node_order[0].clone());
    }

    // Recursive builder with cycle guard and harmonious parent-hue shading
    fn build_tree(
        id: &str,
        parent_color: Option<&str>,
        sibling_idx: usize,
        sibling_count: usize,
        depth: usize,
        node_map: &HashMap<String, PieNodeInfo>,
        children_map: &HashMap<String, Vec<(String, Option<(f64, bool)>)>>,
        visited: &mut HashSet<String>,
        raw_weight: Option<(f64, bool)>,
        share: f64,
    ) -> SliceTree {
        let info = node_map.get(id);
        let label = info.map(|n| n.label.clone()).unwrap_or_else(|| id.to_string());
        let color = if let Some(explicit) = info.and_then(|n| n.color.as_deref()) {
            explicit.to_string()
        } else if let Some(pc) = parent_color {
            // Inherit parent hue with subtle brightness progression per depth/sibling
            let step = if sibling_count <= 1 {
                0.14
            } else {
                0.08 + 0.16 * (sibling_idx as f64 / (sibling_count - 1) as f64)
            };
            shade_hex_color(pc, step)
        } else {
            DEFAULT_PALETTE[(sibling_idx + depth * 3) % DEFAULT_PALETTE.len()].to_string()
        };

        let mut children = Vec::new();
        if visited.insert(id.to_string()) {
            if let Some(ch_list) = children_map.get(id) {
                let raw_weights: Vec<Option<(f64, bool)>> = ch_list
                    .iter()
                    .map(|(cid, ew)| ew.or_else(|| node_map.get(cid).and_then(|n| n.weight)))
                    .collect();
                let parent_total = raw_weight.and_then(|(v, is_pct)| if !is_pct { Some(v) } else { None });
                let shares = resolve_sibling_shares(&raw_weights, parent_total);
                let ch_count = ch_list.len();
                for (idx, ((cid, _), (&sh, &rw))) in ch_list
                    .iter()
                    .zip(shares.iter().zip(raw_weights.iter()))
                    .enumerate()
                {
                    if !visited.contains(cid) {
                        // Top-level children of a single root without explicit root color get distinct palette colors
                        let inherited = if depth == 0 && info.and_then(|n| n.color.as_ref()).is_none() {
                            None
                        } else {
                            Some(color.as_str())
                        };
                        children.push(build_tree(
                            cid,
                            inherited,
                            idx,
                            ch_count,
                            depth + 1,
                            node_map,
                            children_map,
                            visited,
                            rw,
                            sh,
                        ));
                    }
                }
            }
            visited.remove(id);
        }

        SliceTree {
            id: id.to_string(),
            label,
            color,
            share,
            raw_value: raw_weight,
            children,
        }
    }

    let mut visited = HashSet::new();
    let root_raw_weights: Vec<Option<(f64, bool)>> = roots
        .iter()
        .map(|id| node_map.get(id).and_then(|n| n.weight))
        .collect();
    let root_shares = resolve_sibling_shares(&root_raw_weights, None);

    let root_trees: Vec<SliceTree> = roots
        .iter()
        .enumerate()
        .map(|(i, id)| {
            build_tree(
                id,
                None,
                i,
                roots.len(),
                0,
                &node_map,
                &children_map,
                &mut visited,
                root_raw_weights[i],
                root_shares[i],
            )
        })
        .collect();

    let single_center_root = root_trees.len() == 1 && !root_trees[0].children.is_empty();
    let ring_roots: &[SliceTree] = if single_center_root {
        &root_trees[0].children
    } else {
        &root_trees
    };
    let max_ring_depth = tree_depth(ring_roots).max(1);

    let width = 680.0;
    let height = 560.0;
    let cx = width / 2.0;
    let cy = height / 2.0;
    let center_r = if single_center_root { 62.0 } else { 54.0 };
    let max_r = 235.0;
    let ring_thickness = ((max_r - center_r) / (max_ring_depth as f64)).clamp(46.0, 92.0);

    let mut svg = String::new();
    svg.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {:.0} {:.0}" width="{:.0}" height="{:.0}" class="diagrammer-pie-svg" style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background: {};">
  <style>
    .dp-slice {{ transition: opacity 0.15s ease, filter 0.15s ease; cursor: pointer; }}
    .dp-slice:hover {{ filter: brightness(1.08); }}
    .dp-slice-label {{ pointer-events: none; user-select: none; }}
  </style>
"##,
        width, height, width, height, bg_color
    ));

    // Render solid center circle for single-root multi-level pie (like `A` in the screenshot)
    if single_center_root {
        let root = &root_trees[0];
        let center_fill = if node_map.get(&root.id).and_then(|n| n.color.as_ref()).is_some() {
            root.color.clone()
        } else if !root.children.is_empty() {
            shade_hex_color(&root.children[0].color, -0.12)
        } else {
            root.color.clone()
        };
        let txt_color = contrast_text_color(&center_fill);
        svg.push_str(&format!(
            r##"  <g class="dp-slice dp-center-node" data-node-id="{}">
    <title>{}</title>
    <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}" stroke="{}" stroke-width="2.5" />
"##,
            escape_xml(&root.id),
            escape_xml(&root.label),
            cx,
            cy,
            center_r,
            center_fill,
            divider_stroke
        ));
        render_centered_text(cx, cy, &root.label, txt_color, 16.0, "700", &mut svg);
        svg.push_str("  </g>\n");
    }

    // Recursively render concentric rings starting at 12 o'clock (-PI/2) going clockwise
    #[allow(clippy::too_many_arguments)]
    fn render_ring(
        nodes: &[SliceTree],
        depth: usize,
        start_angle: f64,
        end_angle: f64,
        cx: f64,
        cy: f64,
        center_r: f64,
        ring_thickness: f64,
        divider_stroke: &str,
        out: &mut String,
    ) {
        let total: f64 = nodes.iter().map(|n| n.share.max(0.0)).sum();
        if total <= 0.0 {
            return;
        }
        let span = end_angle - start_angle;
        let r_in = center_r + (depth as f64) * ring_thickness;
        let r_out = r_in + ring_thickness;
        let mut cursor = start_angle;

        for node in nodes {
            let frac = node.share.max(0.0) / total;
            if frac <= 1e-6 {
                continue;
            }
            let a0 = cursor;
            let a1 = cursor + frac * span;
            cursor = a1;

            let pct_of_circle = ((a1 - a0) / (2.0 * PI)) * 100.0;
            let tooltip = match node.raw_value {
                Some((v, true)) => format!("{}: {} ({} of total)", node.label, format_pct(v), format_pct(pct_of_circle)),
                Some((v, false)) => format!("{}: {} ({})", node.label, v, format_pct(pct_of_circle)),
                None => format!("{}: {}", node.label, format_pct(pct_of_circle)),
            };

            let d = annular_sector_path(cx, cy, r_in, r_out, a0, a1);
            out.push_str(&format!(
                r##"  <g class="dp-slice" data-node-id="{}" data-depth="{}">
    <title>{}</title>
    <path d="{}" fill="{}" stroke="{}" stroke-width="2.5" stroke-linejoin="round" />
"##,
                escape_xml(&node.id),
                depth + 1,
                escape_xml(&tooltip),
                d,
                node.color,
                divider_stroke
            ));

            // Place label inside sector if arc width is wide enough
            let mid_angle = (a0 + a1) / 2.0;
            let mid_r = (r_in + r_out) / 2.0;
            let arc_len = (a1 - a0) * mid_r;
            if arc_len >= 18.0 {
                let (lx, ly) = polar_to_cartesian(cx, cy, mid_r, mid_angle);
                let font_size = if arc_len < 36.0 { 11.0 } else { 14.0 };
                let txt_color = contrast_text_color(&node.color);
                render_centered_text(lx, ly, &node.label, txt_color, font_size, "600", out);
            }
            out.push_str("  </g>\n");

            if !node.children.is_empty() {
                render_ring(
                    &node.children,
                    depth + 1,
                    a0,
                    a1,
                    cx,
                    cy,
                    center_r,
                    ring_thickness,
                    divider_stroke,
                    out,
                );
            }
        }
    }

    render_ring(
        ring_roots,
        0,
        -PI / 2.0,
        -PI / 2.0 + 2.0 * PI,
        cx,
        cy,
        center_r,
        ring_thickness,
        divider_stroke,
        &mut svg,
    );

    svg.push_str("</svg>\n");
    svg
}

/// Renders a crisp single-level Pie or Donut chart with top legend row and outer `%` callout ticks.
fn render_single_level_pie(
    node_order: &[String],
    node_map: &HashMap<String, PieNodeInfo>,
    is_donut: bool,
    bg_color: &str,
    fg_text: &str,
    muted_text: &str,
    divider_stroke: &str,
) -> String {
    let items: Vec<&PieNodeInfo> = node_order
        .iter()
        .filter_map(|id| node_map.get(id))
        .collect();

    let raw_weights: Vec<Option<(f64, bool)>> = items.iter().map(|i| i.weight).collect();
    let shares = resolve_sibling_shares(&raw_weights, None);
    let total: f64 = shares.iter().sum::<f64>().max(1e-9);

    let width = 720.0;
    let legend_rows = ((items.len() + 3) / 4).max(1);
    let legend_h = 28.0 + (legend_rows as f64) * 24.0;
    let height = legend_h + 440.0;
    let cx = width / 2.0;
    let cy = legend_h + 215.0;
    let r_out = 152.0;
    let r_in = if is_donut { 86.0 } else { 0.0 };

    let mut svg = String::new();
    svg.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {:.0} {:.0}" width="{:.0}" height="{:.0}" class="diagrammer-pie-svg" style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background: {};">
  <style>
    .dp-slice {{ transition: opacity 0.15s ease, filter 0.15s ease; cursor: pointer; }}
    .dp-slice:hover {{ filter: brightness(1.07); }}
    .dp-slice-label {{ pointer-events: none; user-select: none; }}
  </style>
"##,
        width, height, width, height, bg_color
    ));

    // Top legend row (colored dots + clean names)
    svg.push_str("  <g class=\"dp-legend\">\n");
    let cols = items.len().clamp(1, 4);
    let col_w = (width - 64.0) / (cols as f64);
    for (idx, item) in items.iter().enumerate() {
        let color = item
            .color
            .as_deref()
            .unwrap_or(DEFAULT_PALETTE[idx % DEFAULT_PALETTE.len()]);
        let row = idx / 4;
        let col = idx % 4;
        let lx = 36.0 + (col as f64) * col_w;
        let ly = 28.0 + (row as f64) * 24.0;
        let single_line = item.label.replace('\n', " ");
        svg.push_str(&format!(
            r##"    <circle cx="{:.1}" cy="{:.1}" r="5.5" fill="{}" />
    <text x="{:.1}" y="{:.1}" fill="{}" font-size="13" dominant-baseline="central">{}</text>
"##,
            lx, ly, color, lx + 12.0, ly, fg_text, escape_xml(&single_line)
        ));
    }
    svg.push_str("  </g>\n");

    // Draw slices starting at 12 o'clock (-PI/2) clockwise
    let mut cursor = -PI / 2.0;
    for (idx, (item, &share)) in items.iter().zip(shares.iter()).enumerate() {
        let frac = share / total;
        if frac <= 1e-6 {
            continue;
        }
        let a0 = cursor;
        let a1 = cursor + frac * 2.0 * PI;
        cursor = a1;

        let color = item
            .color
            .as_deref()
            .unwrap_or(DEFAULT_PALETTE[idx % DEFAULT_PALETTE.len()]);
        let pct = frac * 100.0;
        let pct_str = format_pct(pct);
        let tooltip = match item.weight {
            Some((v, false)) => format!("{}: {} ({})", item.label, v, pct_str),
            _ => format!("{}: {}", item.label, pct_str),
        };

        let d = annular_sector_path(cx, cy, r_in, r_out, a0, a1);
        let mid_angle = (a0 + a1) / 2.0;
        svg.push_str(&format!(
            r##"  <g class="dp-slice" data-node-id="{}">
    <title>{}</title>
    <path d="{}" fill="{}" stroke="{}" stroke-width="2" stroke-linejoin="round" />
"##,
            escape_xml(&item.id),
            escape_xml(&tooltip),
            d,
            color,
            divider_stroke
        ));

        // Render slice label inside wide donut/pie arcs too (matching Multi-level Pie crispness!)
        let mid_r = if is_donut { (r_in + r_out) / 2.0 } else { r_out * 0.62 };
        let arc_len = (a1 - a0) * mid_r;
        if arc_len >= 52.0 {
            let (ix, iy) = polar_to_cartesian(cx, cy, mid_r, mid_angle);
            let txt_color = contrast_text_color(color);
            render_centered_text(ix, iy, &item.label, txt_color, 12.0, "600", &mut svg);
        }

        // Outer radial tick + percentage callout
        let (tx0, ty0) = polar_to_cartesian(cx, cy, r_out + 2.0, mid_angle);
        let (tx1, ty1) = polar_to_cartesian(cx, cy, r_out + 14.0, mid_angle);
        let (lx, ly) = polar_to_cartesian(cx, cy, r_out + 22.0, mid_angle);
        let anchor = if mid_angle.cos() > 0.15 {
            "start"
        } else if mid_angle.cos() < -0.15 {
            "end"
        } else {
            "middle"
        };
        svg.push_str(&format!(
            r##"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="1.2" />
    <text x="{:.1}" y="{:.1}" fill="{}" font-size="13" font-weight="500" text-anchor="{}" dominant-baseline="central" class="dp-callout-label">{}</text>
  </g>
"##,
            tx0, ty0, tx1, ty1, muted_text, lx, ly, muted_text, anchor, pct_str
        ));
    }

    svg.push_str("</svg>\n");
    svg
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::AstBuilder;

    #[test]
    fn test_single_level_donut_and_multilevel_pie_svg() {
        // 1. Single-level donut from inline CSV
        let donut_src = r#"
visualizer donut
data {
    csv {
        Function,Share,Color
        Machinist,14.9%,#4f81bd
        Welder,15.0%,#92c553
        Forklift Operators,26.4%,#ff8559
        Line Operators,43.6%,#c093ff
    }
    map name  "Function"
    map value "Share"
    map color "Color"
}
"#;
        let canvas = AstBuilder::new().build(donut_src).expect("donut parse failed");
        let svg = render_pie_svg(&canvas, PieStyle::Donut);
        assert!(svg.contains("diagrammer-pie-svg"));
        assert!(svg.contains("14.9%") && svg.contains("43.6%"));
        assert!(svg.contains("Forklift Operators"));

        // 2. Multi-level pie with auto-remainder + 8-digit #RRGGBBAA color + transparent theme background
        let multi_src = r#"
visualizer multipie
theme {
    background: transparent
}
A #166534e6 > (C 38% #052e16, B #15803d)
C > (D 65%, E)
B > (F 20%, G 32%, H 26%, I)
"#;
        let canvas2 = AstBuilder::new().build(multi_src).expect("multipie parse failed");
        let svg2 = render_pie_svg(&canvas2, PieStyle::MultiPie);
        assert!(svg2.contains("background: transparent;"), "Must honor transparent background");
        assert!(svg2.contains("#166534e6"), "Must preserve 8-digit #RRGGBBAA alpha color");
        assert!(svg2.contains("dp-center-node") && svg2.contains(">A<"));
        for lbl in ["B", "C", "D", "E", "F", "G", "H", "I"] {
            assert!(svg2.contains(&format!(">{}<", lbl)), "Missing slice label {}", lbl);
        }
    }
}

