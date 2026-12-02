//! Native Pure-Rust Sankey Flow Layout Engine.
//!
//! Computes topological columns (with sink right-alignment), uniform flow-proportional
//! node heights, iterative barycentric vertical relaxation to minimize ribbon crossings,
//! and emits standalone pure-vector SVG with `<linearGradient>` cubic Bezier flow ribbons.
//! Zero D3.js or external runtime dependencies.

use crate::ast::GraphCanvas;
use crate::generators::sankey::extract_sankey_graph;

const SANKEY_PALETTE: &[&str] = &[
    "#38bdf8", // Sky Blue
    "#818cf8", // Indigo
    "#34d399", // Emerald
    "#fbbf24", // Amber
    "#f472b6", // Pink
    "#a78bfa", // Purple
    "#2dd4bf", // Teal
    "#fb923c", // Orange
    "#60a5fa", // Blue
    "#e879f9", // Fuchsia
    "#4ade80", // Mint
    "#c084fc", // Violet
];

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn format_val(v: f64) -> String {
    if (v - v.round()).abs() < 1e-6 {
        let n = v.round() as i64;
        let s = n.abs().to_string();
        let mut out = String::new();
        for (i, ch) in s.chars().rev().enumerate() {
            if i > 0 && i % 3 == 0 {
                out.push(',');
            }
            out.push(ch);
        }
        if n < 0 {
            out.push('-');
        }
        out.chars().rev().collect()
    } else {
        format!("{:.1}", v)
    }
}

/// Resolve vertical overlaps within a single column while keeping nodes within `[y_min, y_max]`.
fn resolve_collisions(
    col_nodes: &mut [usize],
    y0: &mut [f64],
    heights: &[f64],
    gap: f64,
    y_min: f64,
    y_max: f64,
) {
    col_nodes.sort_by(|&a, &b| y0[a].partial_cmp(&y0[b]).unwrap_or(std::cmp::Ordering::Equal));

    // Push downward
    let mut y = y_min;
    for &idx in col_nodes.iter() {
        let dy = y - y0[idx];
        if dy > 0.0 {
            y0[idx] += dy;
        }
        y = y0[idx] + heights[idx] + gap;
    }

    // Push upward if bottom overflowed y_max
    let mut y_bot = y_max;
    for &idx in col_nodes.iter().rev() {
        let overflow = (y0[idx] + heights[idx]) - y_bot;
        if overflow > 0.0 {
            y0[idx] -= overflow;
        }
        y_bot = y0[idx] - gap;
    }

    // Final top clamp
    let mut y = y_min;
    for &idx in col_nodes.iter() {
        if y0[idx] < y {
            y0[idx] = y;
        }
        y = y0[idx] + heights[idx] + gap;
    }
}

pub fn render_sankey_svg(canvas: &GraphCanvas) -> String {
    let graph = extract_sankey_graph(canvas);
    let n = graph.nodes.len();
    if n == 0 {
        return r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 120" width="400" height="120" class="diagrammer-sankey-svg"><text x="200" y="60" text-anchor="middle" fill="#94a3b8" font-family="sans-serif" font-size="14">Empty Sankey diagram</text></svg>"##.to_string();
    }

    // Filter valid positive links (fallback NaN -> 1.0 so unweighted graphs still render)
    let links: Vec<(usize, usize, f64)> = graph
        .links
        .iter()
        .filter_map(|lk| {
            if lk.source >= n || lk.target >= n || lk.source == lk.target {
                return None;
            }
            let v = if lk.value.is_finite() && lk.value > 0.0 {
                lk.value
            } else if lk.value.is_nan() {
                1.0
            } else {
                return None;
            };
            Some((lk.source, lk.target, v))
        })
        .collect();

    // 1. Longest-path topological column assignment
    let mut depth = vec![0usize; n];
    for _ in 0..n {
        let mut changed = false;
        for &(s, t, _) in &links {
            if depth[t] < depth[s] + 1 {
                depth[t] = depth[s] + 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let mut out_links: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
    let mut in_links: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
    for &(s, t, v) in &links {
        out_links[s].push((t, v));
        in_links[t].push((s, v));
    }

    let max_col = depth.iter().copied().max().unwrap_or(0);
    // Right-align pure sinks (no outgoing links, at least 1 incoming link)
    for i in 0..n {
        if out_links[i].is_empty() && !in_links[i].is_empty() {
            depth[i] = max_col;
        }
    }

    let num_cols = max_col + 1;
    let mut cols: Vec<Vec<usize>> = vec![Vec::new(); num_cols];
    for (i, &d) in depth.iter().enumerate() {
        cols[d].push(i);
    }

    // 2. Node flow totals
    let mut node_val = vec![0.0_f64; n];
    for i in 0..n {
        let s_in: f64 = in_links[i].iter().map(|(_, v)| *v).sum();
        let s_out: f64 = out_links[i].iter().map(|(_, v)| *v).sum();
        node_val[i] = s_in.max(s_out).max(1.0);
    }

    // Compute dynamic left & right margins so edge labels never clip
    let max_label_len = |col_idx: usize| -> usize {
        cols.get(col_idx)
            .map(|c| {
                c.iter()
                    .map(|&i| {
                        graph.nodes[i]
                            .name
                            .replace("\\n", "\n")
                            .lines()
                            .map(|l| l.chars().count())
                            .max()
                            .unwrap_or(0)
                    })
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0)
    };

    let pad_left = ((max_label_len(0) as f64) * 7.6 + 24.0).clamp(90.0, 210.0);
    let pad_right = ((max_label_len(max_col) as f64) * 7.6 + 24.0).clamp(90.0, 220.0);
    let pad_y = 26.0;
    let node_w = 18.0;
    let gap_y = 16.0;
    let inner_w = (num_cols.saturating_sub(1) as f64 * 165.0).clamp(520.0, 960.0);
    let total_w = pad_left + inner_w + pad_right;
    let total_h = 540.0;
    let usable_h = total_h - 2.0 * pad_y;

    // Uniform vertical scale across all columns
    let ky = cols
        .iter()
        .filter(|c| !c.is_empty())
        .map(|c| {
            let sum_v: f64 = c.iter().map(|&i| node_val[i]).sum();
            let avail = (usable_h - gap_y * (c.len().saturating_sub(1) as f64)).max(40.0);
            avail / sum_v.max(1.0)
        })
        .fold(f64::INFINITY, f64::min);
    let ky = if ky.is_finite() { ky } else { 1.0 };

    let heights: Vec<f64> = node_val.iter().map(|&v| (v * ky).max(4.0)).collect();

    // Initial X and Y positions
    let col_step = if max_col > 0 {
        (inner_w - node_w) / (max_col as f64)
    } else {
        0.0
    };
    let mut x0 = vec![0.0_f64; n];
    let mut y0 = vec![0.0_f64; n];

    for (c, c_nodes) in cols.iter_mut().enumerate() {
        c_nodes.sort_by(|&a, &b| {
            node_val[b]
                .partial_cmp(&node_val[a])
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let col_h: f64 =
            c_nodes.iter().map(|&i| heights[i]).sum::<f64>() + gap_y * (c_nodes.len().saturating_sub(1) as f64);
        let mut y = pad_y + ((usable_h - col_h) / 2.0).max(0.0);
        let x = pad_left + (c as f64) * col_step;
        for &i in c_nodes.iter() {
            x0[i] = x;
            y0[i] = y;
            y += heights[i] + gap_y;
        }
    }

    // 3. Iterative barycentric vertical relaxation (24 passes)
    let y_min = pad_y;
    let y_max = total_h - pad_y;
    for iter in 0..24 {
        let alpha = (0.99_f64).powi(iter) * 0.6;

        // Forward pass (left to right)
        for c in 1..num_cols {
            for &i in &cols[c] {
                if in_links[i].is_empty() {
                    continue;
                }
                let mut weighted_y = 0.0;
                let mut total_w_in = 0.0;
                for &(s, v) in &in_links[i] {
                    let s_mid = y0[s] + heights[s] / 2.0;
                    weighted_y += s_mid * v;
                    total_w_in += v;
                }
                if total_w_in > 0.0 {
                    let target_y = (weighted_y / total_w_in) - heights[i] / 2.0;
                    y0[i] += (target_y - y0[i]) * alpha;
                }
            }
            resolve_collisions(&mut cols[c], &mut y0, &heights, gap_y, y_min, y_max);
        }

        // Backward pass (right to left)
        for c in (0..num_cols.saturating_sub(1)).rev() {
            for &i in &cols[c] {
                if out_links[i].is_empty() {
                    continue;
                }
                let mut weighted_y = 0.0;
                let mut total_w_out = 0.0;
                for &(t, v) in &out_links[i] {
                    let t_mid = y0[t] + heights[t] / 2.0;
                    weighted_y += t_mid * v;
                    total_w_out += v;
                }
                if total_w_out > 0.0 {
                    let target_y = (weighted_y / total_w_out) - heights[i] / 2.0;
                    y0[i] += (target_y - y0[i]) * alpha;
                }
            }
            resolve_collisions(&mut cols[c], &mut y0, &heights, gap_y, y_min, y_max);
        }
    }

    // Assign colors (respect custom node #color if provided, else palette)
    let node_colors: Vec<String> = graph
        .nodes
        .iter()
        .enumerate()
        .map(|(i, nd)| {
            nd.color
                .clone()
                .unwrap_or_else(|| SANKEY_PALETTE[i % SANKEY_PALETTE.len()].to_string())
        })
        .collect();

    // Sort links for non-crossing port stacking at both source and target
    let mut indexed_links: Vec<(usize, usize, usize, f64)> = links
        .iter()
        .enumerate()
        .map(|(idx, &(s, t, v))| (idx, s, t, v))
        .collect();

    let mut src_order = indexed_links.clone();
    src_order.sort_by(|a, b| {
        let ya = y0[a.2] + heights[a.2] / 2.0;
        let yb = y0[b.2] + heights[b.2] / 2.0;
        ya.partial_cmp(&yb).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut link_src_y = vec![0.0_f64; links.len()];
    let mut src_off = vec![0.0_f64; n];
    for &(idx, s, _, v) in &src_order {
        let lw = (v * ky).max(1.5);
        link_src_y[idx] = y0[s] + src_off[s] + lw / 2.0;
        src_off[s] += lw;
    }

    indexed_links.sort_by(|a, b| {
        let ya = y0[a.1] + heights[a.1] / 2.0;
        let yb = y0[b.1] + heights[b.1] / 2.0;
        ya.partial_cmp(&yb).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut link_dst_y = vec![0.0_f64; links.len()];
    let mut dst_off = vec![0.0_f64; n];
    for &(idx, _, t, v) in &indexed_links {
        let lw = (v * ky).max(1.5);
        link_dst_y[idx] = y0[t] + dst_off[t] + lw / 2.0;
        dst_off[t] += lw;
    }

    let bg = canvas
        .theme
        .as_ref()
        .and_then(|t| t.get("background"))
        .unwrap_or("transparent");

    let mut svg = String::with_capacity(8192);
    svg.push_str(&format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {:.0} {:.0}" width="{:.0}" height="{:.0}" class="diagrammer-sankey-svg" style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background: {};">"#,
        total_w, total_h, total_w, total_h, bg
    ));
    svg.push('\n');

    // Styles & Gradients
    svg.push_str("  <defs>\n");
    for (idx, &(s, t, _)) in links.iter().enumerate() {
        let x1 = x0[s] + node_w;
        let x2 = x0[t];
        svg.push_str(&format!(
            "    <linearGradient id=\"sk-grad-{}\" gradientUnits=\"userSpaceOnUse\" x1=\"{:.1}\" x2=\"{:.1}\">\n",
            idx, x1, x2
        ));
        svg.push_str(&format!(
            "      <stop offset=\"0%\" stop-color=\"{}\" />\n",
            node_colors[s]
        ));
        svg.push_str(&format!(
            "      <stop offset=\"100%\" stop-color=\"{}\" />\n",
            node_colors[t]
        ));
        svg.push_str("    </linearGradient>\n");
    }
    svg.push_str("  </defs>\n");
    svg.push_str("  <style>\n");
    svg.push_str("    .sankey-link { transition: stroke-opacity 0.18s ease; cursor: pointer; }\n");
    svg.push_str("    .sankey-link:hover { stroke-opacity: 0.88; }\n");
    svg.push_str("    .sankey-node rect { transition: filter 0.15s ease; cursor: pointer; }\n");
    svg.push_str("    .sankey-node:hover rect { filter: brightness(1.15); }\n");
    svg.push_str("  </style>\n");

    // Links Layer
    svg.push_str("  <g class=\"sankey-links\" fill=\"none\">\n");
    for (idx, &(s, t, v)) in links.iter().enumerate() {
        let lw = (v * ky).max(1.5);
        let x1 = x0[s] + node_w;
        let y1 = link_src_y[idx];
        let x2 = x0[t];
        let y2 = link_dst_y[idx];
        let cx = (x1 + x2) / 2.0;
        let s_name = escape_xml(&graph.nodes[s].name.replace("\\n", " ").replace('\n', " "));
        let t_name = escape_xml(&graph.nodes[t].name.replace("\\n", " ").replace('\n', " "));
        svg.push_str(&format!(
            "    <path class=\"sankey-link\" d=\"M {:.1} {:.1} C {:.1} {:.1}, {:.1} {:.1}, {:.1} {:.1}\" stroke=\"url(#sk-grad-{})\" stroke-width=\"{:.2}\" stroke-opacity=\"0.48\"><title>{} &#8594; {}\n{}</title></path>\n",
            x1, y1, cx, y1, cx, y2, x2, y2, idx, lw, s_name, t_name, format_val(v)
        ));
    }
    svg.push_str("  </g>\n");

    // Nodes Layer
    svg.push_str("  <g class=\"sankey-nodes\">\n");
    for i in 0..n {
        let clean_name = escape_xml(&graph.nodes[i].name.replace("\\n", " ").replace('\n', " "));
        svg.push_str(&format!(
            "    <g class=\"sankey-node\" data-node-id=\"{}\">\n",
            escape_xml(&graph.nodes[i].id)
        ));
        svg.push_str(&format!(
            "      <rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"4\" ry=\"4\" fill=\"{}\" stroke=\"rgba(255,255,255,0.22)\" stroke-width=\"1\"><title>{}\n{}</title></rect>\n",
            x0[i], y0[i], node_w, heights[i], node_colors[i], clean_name, format_val(node_val[i])
        ));
        svg.push_str("    </g>\n");
    }
    svg.push_str("  </g>\n");

    // Labels Layer (crisp halo so readable on dark and light backgrounds)
    svg.push_str("  <g class=\"sankey-labels\">\n");
    for i in 0..n {
        let is_start = in_links[i].is_empty();
        let is_end = out_links[i].is_empty();
        let (lx, anchor) = if is_start {
            (x0[i] - 9.0, "end")
        } else if is_end {
            (x0[i] + node_w + 9.0, "start")
        } else if x0[i] < total_w / 2.0 {
            (x0[i] + node_w + 9.0, "start")
        } else {
            (x0[i] - 9.0, "end")
        };
        let ly = y0[i] + heights[i] / 2.0;
        let raw = graph.nodes[i].name.replace("\\n", "\n");
        let lines: Vec<&str> = raw.lines().collect();
        if lines.len() <= 1 {
            let txt = escape_xml(lines.first().copied().unwrap_or(&graph.nodes[i].id));
            svg.push_str(&format!(
                "    <text x=\"{:.1}\" y=\"{:.1}\" fill=\"#ffffff\" stroke=\"#090d16\" stroke-width=\"3\" stroke-linejoin=\"round\" style=\"paint-order: stroke fill;\" font-size=\"13\" font-weight=\"600\" text-anchor=\"{}\" dominant-baseline=\"central\">{}</text>\n",
                lx, ly, anchor, txt
            ));
        } else {
            svg.push_str(&format!(
                "    <text x=\"{:.1}\" y=\"{:.1}\" fill=\"#ffffff\" stroke=\"#090d16\" stroke-width=\"3\" stroke-linejoin=\"round\" style=\"paint-order: stroke fill;\" font-size=\"13\" font-weight=\"600\" text-anchor=\"{}\" dominant-baseline=\"central\">",
                lx, ly, anchor
            ));
            let line_h = 15.5;
            let start_dy = -((lines.len() - 1) as f64) * (line_h / 2.0);
            for (li, line) in lines.iter().enumerate() {
                let dy = if li == 0 { start_dy } else { line_h };
                svg.push_str(&format!(
                    "<tspan x=\"{:.1}\" dy=\"{:.1}\">{}</tspan>",
                    lx,
                    dy,
                    escape_xml(line)
                ));
            }
            svg.push_str("</text>\n");
        }
    }
    svg.push_str("  </g>\n");
    svg.push_str("</svg>\n");
    svg
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cst::CstDocument;

    #[test]
    fn test_native_rust_sankey_svg_renders_all_4_data_styles() {
        for fixture in &[
            "sankey.txt",
            "sankey_weights.txt",
            "sankey_csv.txt",
            "sankey_json.txt",
            "sankey_xml.txt",
        ] {
            let path = format!("../../tests/test_inputs/{}", fixture);
            let src = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("Failed reading {}: {}", path, e));
            let cst = CstDocument::parse(&src).expect("CST parse failed");
            let canvas = cst.desugar_to_canvas().expect("Desugar failed");
            let svg = render_sankey_svg(&canvas);
            assert!(svg.starts_with("<svg "), "{}: must output SVG", fixture);
            assert!(
                svg.contains("class=\"diagrammer-sankey-svg\""),
                "{}: missing diagrammer-sankey-svg class",
                fixture
            );
            assert!(
                svg.contains("<linearGradient"),
                "{}: must emit linear gradients for ribbons",
                fixture
            );
            assert!(
                svg.contains("class=\"sankey-node\""),
                "{}: must emit sankey-node groups",
                fixture
            );
            assert!(
                svg.contains("class=\"sankey-link\""),
                "{}: must emit sankey-link paths",
                fixture
            );
        }
    }

    #[test]
    fn test_native_rust_sankey_custom_colors_multiline_and_empty() {
        // Empty graph
        let empty_cst = CstDocument::parse("visualizer sankey\n").unwrap();
        let empty_svg = render_sankey_svg(&empty_cst.desugar_to_canvas().unwrap());
        assert!(empty_svg.contains("Empty Sankey diagram"));

        // Custom node colors + multi-line bracket label + unweighted fallback
        let src = "visualizer sankey\na[Source\nNode] #ff5500 > b[Target] #00aa88\n";
        let cst = CstDocument::parse(src).unwrap();
        let svg = render_sankey_svg(&cst.desugar_to_canvas().unwrap());
        assert!(svg.contains("#ff5500"), "Must preserve custom source color");
        assert!(svg.contains("#00aa88"), "Must preserve custom target color");
        assert!(svg.contains("<tspan"), "Must render multi-line label with <tspan>");
        assert!(svg.contains("class=\"sankey-link\""), "Must render unweighted link gracefully");
    }
}
