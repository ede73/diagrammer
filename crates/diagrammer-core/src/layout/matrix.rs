//! Native pure-Rust SVG layout engine for Relationship Matrix, RACI Matrix,
//! Square Adjacency Matrix, and Weighted Heatmap diagrams.
//!
//! Zero new syntax required:
//! - Bipartite graphs (`sources ∩ targets == ∅`) render as L-shaped Relationship / RACI / Heatmap matrices.
//! - General / cyclic graphs render as Square `N × N` Adjacency / Dependency matrices (shaded diagonal).
//! - Unweighted edges render as `●` (`>`), `○` (`.>` / `->`), or `◎` (`<>`).
//! - Labeled edges render as crisp centered badges (RACI / feature comparison).
//! - Weighted edges (`visualizer heatmap` or `data { ... }` / inline weights) render a perceptual heatmap ramp + legend bar.

use std::collections::{HashMap, HashSet};

use crate::ast::GraphCanvas;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixMode {
    Matrix,
    Heatmap,
}

#[derive(Debug, Clone)]
struct CellData {
    label: Option<String>,
    weight: Option<(f64, bool)>,
    color: Option<String>,
    line_type: String,
    is_bidirectional: bool,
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

fn contrast_text(hex: &str) -> &'static str {
    if let Some((r, g, b)) = parse_hex_rgb(hex) {
        let lum = 0.299 * (r as f64) + 0.587 * (g as f64) + 0.114 * (b as f64);
        if lum > 155.0 {
            "#0f172a"
        } else {
            "#ffffff"
        }
    } else {
        "#ffffff"
    }
}

/// Smooth 5-stop perceptual heatmap ramp (Deep Indigo -> Teal -> Emerald -> Amber -> Coral Red).
fn heatmap_color(t: f64) -> String {
    const STOPS: &[(f64, (f64, f64, f64))] = &[
        (0.00, (30.0, 58.0, 138.0)),  // #1e3a8a
        (0.25, (13.0, 148.0, 136.0)), // #0d9488
        (0.50, (34.0, 197.0, 94.0)),  // #22c55e
        (0.75, (245.0, 158.0, 11.0)), // #f59e0b
        (1.00, (239.0, 68.0, 68.0)),  // #ef4444
    ];
    let tc = t.clamp(0.0, 1.0);
    for w in STOPS.windows(2) {
        let (t0, c0) = w[0];
        let (t1, c1) = w[1];
        if tc <= t1 || (t1 - 1.0).abs() < 1e-6 {
            let f = if (t1 - t0).abs() < 1e-6 {
                0.0
            } else {
                (tc - t0) / (t1 - t0)
            };
            let r = (c0.0 + (c1.0 - c0.0) * f).round().clamp(0.0, 255.0) as u8;
            let g = (c0.1 + (c1.1 - c0.1) * f).round().clamp(0.0, 255.0) as u8;
            let b = (c0.2 + (c1.2 - c0.2) * f).round().clamp(0.0, 255.0) as u8;
            return format!("#{:02x}{:02x}{:02x}", r, g, b);
        }
    }
    "#ef4444".to_string()
}

fn format_num(v: f64, is_pct: bool) -> String {
    let s = if (v - v.round()).abs() < 1e-6 {
        format!("{:.0}", v.round())
    } else {
        format!("{:.1}", v)
    };
    if is_pct {
        format!("{}%", s)
    } else {
        s
    }
}

fn raci_badge_color(label: &str) -> Option<&'static str> {
    match label.trim().to_ascii_uppercase().as_str() {
        "R" => Some("#ef4444"),
        "A" => Some("#f59e0b"),
        "C" => Some("#3b82f6"),
        "I" => Some("#10b981"),
        _ => None,
    }
}

pub fn render_matrix_svg(canvas: &GraphCanvas, mode: MatrixMode) -> String {
    let mut labels: HashMap<String, String> = HashMap::new();
    let mut all_nodes: Vec<String> = Vec::new();
    let mut seen_nodes: HashSet<String> = HashSet::new();

    for v in canvas.get_flattened_vertices() {
        let id = v.get_name().to_string();
        if id.is_empty() {
            continue;
        }
        let lbl = v.get_label().unwrap_or(&id).replace('\n', " ");
        if seen_nodes.insert(id.clone()) {
            all_nodes.push(id.clone());
            labels.insert(id, lbl);
        } else if let Some(existing) = labels.get_mut(&id) {
            if existing == &id && lbl != id {
                *existing = lbl;
            }
        }
    }

    let mut source_order: Vec<String> = Vec::new();
    let mut source_set: HashSet<String> = HashSet::new();
    let mut target_order: Vec<String> = Vec::new();
    let mut target_set: HashSet<String> = HashSet::new();
    let mut cells: HashMap<(String, String), CellData> = HashMap::new();
    let mut any_weighted = false;

    for e in canvas.get_edges() {
        let is_bi = e.edge_type.contains('<') && e.edge_type.contains('>');
        let (row, col) = if e.edge_type.starts_with('<') && !e.edge_type.ends_with('>') {
            (e.right.clone(), e.left.clone())
        } else {
            (e.left.clone(), e.right.clone())
        };
        if source_set.insert(row.clone()) {
            source_order.push(row.clone());
        }
        if target_set.insert(col.clone()) {
            target_order.push(col.clone());
        }
        let weight = e.weight.map(|w| (w, e.weight_is_percent.unwrap_or(false)));
        if weight.is_some() {
            any_weighted = true;
        }
        let data = CellData {
            label: e.label.clone(),
            weight,
            color: if e.has_explicit_color {
                e.color.clone()
            } else {
                None
            },
            line_type: e.line_type().to_string(),
            is_bidirectional: is_bi,
        };
        cells.insert((row.clone(), col.clone()), data.clone());
        if is_bi {
            cells.insert((col, row), data);
        }
    }

    let is_bipartite = !source_set.is_empty()
        && !target_set.is_empty()
        && source_set.is_disjoint(&target_set);

    let (rows, cols, is_square) = if is_bipartite {
        (source_order, target_order, false)
    } else {
        (all_nodes.clone(), all_nodes.clone(), true)
    };

    let is_heatmap = mode == MatrixMode::Heatmap || any_weighted;

    // Compute min/max for heatmap scaling
    let mut min_w = f64::INFINITY;
    let mut max_w = f64::NEG_INFINITY;
    for c in cells.values() {
        if let Some((w, _)) = c.weight {
            if w < min_w {
                min_w = w;
            }
            if w > max_w {
                max_w = w;
            }
        }
    }
    if !min_w.is_finite() {
        min_w = 0.0;
        max_w = 100.0;
    }
    if (max_w - min_w).abs() < 1e-9 {
        min_w = (min_w - 1.0).min(0.0);
    }

    // Theme detection: default to `transparent` so the host canvas theme shines through cleanly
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
    let grid_stroke = if is_dark_bg { "#334155" } else { "#cbd5e1" };
    let header_bg = if is_dark_bg { "#1e293b" } else { "#f1f5f9" };
    let cell_bg = if is_dark_bg { "#0f172a" } else { "#ffffff" };
    let diag_bg = if is_dark_bg { "#1e293b80" } else { "#e2e8f080" };

    // Auto-size dimensions
    let max_row_len = rows
        .iter()
        .map(|id| labels.get(id).map(|s| s.len()).unwrap_or(id.len()))
        .max()
        .unwrap_or(3);
    let max_col_len = cols
        .iter()
        .map(|id| labels.get(id).map(|s| s.len()).unwrap_or(id.len()))
        .max()
        .unwrap_or(3);

    let row_header_w = ((max_row_len as f64) * 8.2 + 28.0).clamp(64.0, 200.0);
    let cell_w = ((max_col_len as f64) * 7.8 + 20.0).clamp(58.0, 124.0);
    let cell_h = 48.0;
    let col_header_h = 46.0;
    let pad = 28.0;
    let legend_h = if is_heatmap { 48.0 } else { 0.0 };

    let total_w = pad * 2.0 + row_header_w + (cols.len().max(1) as f64) * cell_w;
    let total_h = pad * 2.0 + col_header_h + (rows.len().max(1) as f64) * cell_h + legend_h;
    let grid_x = pad + row_header_w;
    let grid_y = pad + col_header_h;

    let mut svg = String::new();
    svg.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {:.0} {:.0}" width="{:.0}" height="{:.0}" class="diagrammer-matrix-svg" style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background: {};">
  <style>
    .dm-cell {{ transition: filter 0.12s ease; cursor: pointer; }}
    .dm-cell:hover {{ filter: brightness(1.12); }}
  </style>
"##,
        total_w, total_h, total_w, total_h, bg_color
    ));

    // Column headers
    for (ci, col_id) in cols.iter().enumerate() {
        let x = grid_x + (ci as f64) * cell_w;
        let lbl = labels.get(col_id).map(|s| s.as_str()).unwrap_or(col_id);
        svg.push_str(&format!(
            r##"  <g class="dm-col-header" data-node-id="{}">
    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="{}" stroke="{}" stroke-width="1.2" />
    <text x="{:.1}" y="{:.1}" fill="{}" font-size="13" font-weight="600" text-anchor="middle" dominant-baseline="central">{}</text>
  </g>
"##,
            escape_xml(col_id),
            x,
            pad,
            cell_w,
            col_header_h,
            header_bg,
            grid_stroke,
            x + cell_w / 2.0,
            pad + col_header_h / 2.0,
            fg_text,
            escape_xml(lbl)
        ));
    }

    // Row headers + data cells
    for (ri, row_id) in rows.iter().enumerate() {
        let y = grid_y + (ri as f64) * cell_h;
        let row_lbl = labels.get(row_id).map(|s| s.as_str()).unwrap_or(row_id);
        svg.push_str(&format!(
            r##"  <g class="dm-row-header" data-node-id="{}">
    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="{}" stroke="{}" stroke-width="1.2" />
    <text x="{:.1}" y="{:.1}" fill="{}" font-size="13" font-weight="600" text-anchor="middle" dominant-baseline="central">{}</text>
  </g>
"##,
            escape_xml(row_id),
            pad,
            y,
            row_header_w,
            cell_h,
            header_bg,
            grid_stroke,
            pad + row_header_w / 2.0,
            y + cell_h / 2.0,
            fg_text,
            escape_xml(row_lbl)
        ));

        for (ci, col_id) in cols.iter().enumerate() {
            let x = grid_x + (ci as f64) * cell_w;
            let cx = x + cell_w / 2.0;
            let cy = y + cell_h / 2.0;
            let col_lbl = labels.get(col_id).map(|s| s.as_str()).unwrap_or(col_id);
            let is_diag = is_square && row_id == col_id;

            let cell_opt = cells.get(&(row_id.clone(), col_id.clone()));
            let Some(cell) = cell_opt else {
                let fill = if is_diag { diag_bg } else { cell_bg };
                svg.push_str(&format!(
                    r##"  <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="{}" stroke="{}" stroke-width="1.2" class="dm-empty-cell" />
"##,
                    x, y, cell_w, cell_h, fill, grid_stroke
                ));
                continue;
            };

            let tooltip = if let Some((w, is_pct)) = cell.weight {
                format!("{} → {}: {}", row_lbl, col_lbl, format_num(w, is_pct))
            } else if let Some(ref lbl) = cell.label {
                format!("{} → {}: {}", row_lbl, col_lbl, lbl)
            } else {
                format!("{} → {}", row_lbl, col_lbl)
            };

            if is_heatmap {
                if let Some((w, is_pct)) = cell.weight {
                    let t = (w - min_w) / (max_w - min_w).max(1e-9);
                    let fill = cell.color.clone().unwrap_or_else(|| heatmap_color(t));
                    let txt_clr = contrast_text(&fill);
                    let val_str = cell
                        .label
                        .clone()
                        .unwrap_or_else(|| format_num(w, is_pct));
                    svg.push_str(&format!(
                        r##"  <g class="dm-cell dm-heat-cell" data-row="{}" data-col="{}">
    <title>{}</title>
    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="{}" stroke="{}" stroke-width="1.2" />
    <text x="{:.1}" y="{:.1}" fill="{}" font-size="13" font-weight="700" text-anchor="middle" dominant-baseline="central">{}</text>
  </g>
"##,
                        escape_xml(row_id),
                        escape_xml(col_id),
                        escape_xml(&tooltip),
                        x,
                        y,
                        cell_w,
                        cell_h,
                        fill,
                        grid_stroke,
                        cx,
                        cy,
                        txt_clr,
                        escape_xml(&val_str)
                    ));
                    continue;
                }
            }

            if let Some(ref lbl) = cell.label {
                let badge_clr = cell
                    .color
                    .as_deref()
                    .or_else(|| raci_badge_color(lbl))
                    .unwrap_or("#3b82f6");
                let txt_clr = contrast_text(badge_clr);
                let bw = ((lbl.len() as f64) * 8.5 + 16.0).clamp(28.0, cell_w - 10.0);
                let bh = 26.0;
                svg.push_str(&format!(
                    r##"  <g class="dm-cell dm-badge-cell" data-row="{}" data-col="{}">
    <title>{}</title>
    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="{}" stroke="{}" stroke-width="1.2" />
    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="6" fill="{}" />
    <text x="{:.1}" y="{:.1}" fill="{}" font-size="12.5" font-weight="700" text-anchor="middle" dominant-baseline="central">{}</text>
  </g>
"##,
                    escape_xml(row_id),
                    escape_xml(col_id),
                    escape_xml(&tooltip),
                    x,
                    y,
                    cell_w,
                    cell_h,
                    cell_bg,
                    grid_stroke,
                    cx - bw / 2.0,
                    cy - bh / 2.0,
                    bw,
                    bh,
                    badge_clr,
                    cx,
                    cy,
                    txt_clr,
                    escape_xml(lbl)
                ));
            } else {
                // Relationship dot: filled `●` for solid, hollow `○` for dotted/dashed, double `◎` for bidirectional
                let dot_clr = cell.color.as_deref().unwrap_or("#ef4444");
                let is_hollow = cell.line_type == "dotted" || cell.line_type == "dashed";
                svg.push_str(&format!(
                    r##"  <g class="dm-cell dm-dot-cell" data-row="{}" data-col="{}">
    <title>{}</title>
    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="{}" stroke="{}" stroke-width="1.2" />
"##,
                    escape_xml(row_id),
                    escape_xml(col_id),
                    escape_xml(&tooltip),
                    x,
                    y,
                    cell_w,
                    cell_h,
                    cell_bg,
                    grid_stroke
                ));
                if cell.is_bidirectional {
                    svg.push_str(&format!(
                        r##"    <circle cx="{:.1}" cy="{:.1}" r="10.5" fill="none" stroke="{}" stroke-width="2.2" />
    <circle cx="{:.1}" cy="{:.1}" r="5.5" fill="{}" />
  </g>
"##,
                        cx, cy, dot_clr, cx, cy, dot_clr
                    ));
                } else if is_hollow {
                    svg.push_str(&format!(
                        r##"    <circle cx="{:.1}" cy="{:.1}" r="8.5" fill="none" stroke="{}" stroke-width="2.6" />
  </g>
"##,
                        cx, cy, dot_clr
                    ));
                } else {
                    svg.push_str(&format!(
                        r##"    <circle cx="{:.1}" cy="{:.1}" r="9.0" fill="{}" />
  </g>
"##,
                        cx, cy, dot_clr
                    ));
                }
            }
        }
    }

    // Heatmap color-scale legend bar
    if is_heatmap {
        let bar_w = ((cols.len().max(1) as f64) * cell_w).min(260.0).max(120.0);
        let bar_x = grid_x;
        let bar_y = grid_y + (rows.len().max(1) as f64) * cell_h + 16.0;
        svg.push_str(&format!(
            r##"  <defs>
    <linearGradient id="dm-heat-grad" x1="0%" y1="0%" x2="100%" y2="0%">
      <stop offset="0%" stop-color="#1e3a8a" />
      <stop offset="25%" stop-color="#0d9488" />
      <stop offset="50%" stop-color="#22c55e" />
      <stop offset="75%" stop-color="#f59e0b" />
      <stop offset="100%" stop-color="#ef4444" />
    </linearGradient>
  </defs>
  <g class="dm-heatmap-legend">
    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="12" rx="4" fill="url(#dm-heat-grad)" />
    <text x="{:.1}" y="{:.1}" fill="{}" font-size="11.5" text-anchor="start">{}</text>
    <text x="{:.1}" y="{:.1}" fill="{}" font-size="11.5" text-anchor="end">{}</text>
  </g>
"##,
            bar_x,
            bar_y,
            bar_w,
            bar_x,
            bar_y + 25.0,
            fg_text,
            format_num(min_w, false),
            bar_x + bar_w,
            bar_y + 25.0,
            fg_text,
            format_num(max_w, false)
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
    fn test_relationship_raci_and_heatmap_matrices() {
        // 1. Relationship dot matrix
        let rel = "visualizer matrix\nA > ([1], [3])\nB .> [2]\nB > [3]\nC .> [1]\n";
        let c1 = AstBuilder::new().build(rel).unwrap();
        let s1 = render_matrix_svg(&c1, MatrixMode::Matrix);
        assert!(s1.contains("diagrammer-matrix-svg"));
        assert!(s1.contains("dm-dot-cell"));
        assert!(s1.contains("fill=\"none\"")); // hollow dot for `.>`

        // 2. RACI badge matrix
        let raci = "visualizer matrix\n[Auth API] > (\"R\" [Alice], \"A\" [Bob], \"C\" [Carol])\n";
        let c2 = AstBuilder::new().build(raci).unwrap();
        let s2 = render_matrix_svg(&c2, MatrixMode::Matrix);
        assert!(s2.contains("dm-badge-cell") && s2.contains(">R<") && s2.contains(">A<"));

        // 3. Heatmap from CSV
        let heat = r#"
visualizer heatmap
data {
    csv {
        Service,Day,Latency
        API,Mon,12
        API,Tue,45
        DB,Mon,88
        DB,Tue,95
    }
    map from "Service"
    map to "Day"
    map value "Latency"
}
"#;
        let c3 = AstBuilder::new().build(heat).unwrap();
        let s3 = render_matrix_svg(&c3, MatrixMode::Heatmap);
        assert!(s3.contains("dm-heat-cell") && s3.contains("dm-heatmap-legend") && s3.contains(">95<"));
    }
}

