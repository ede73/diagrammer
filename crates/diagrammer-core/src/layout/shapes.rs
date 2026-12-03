//! Common vector SVG shape, style, and icon rendering for native Diagrammer layout engines.

use crate::layout::layered::escape_xml;

/// Renders a full vector SVG node element according to shape, stroke style, and icon.
pub fn render_svg_node(
    id: &str,
    label: &str,
    shape: &str,
    style: Option<&str>,
    image: Option<&str>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    fill_color: &str,
    text_color: &str,
    stroke_color: &str,
    shadow_filter: Option<&str>,
    custom_shapes: Option<&crate::ast::TypeRegistry>,
    out: &mut String,
) {
    let shadow_attr = shadow_filter
        .map(|s| format!(r#" filter="{}""#, s))
        .unwrap_or_default();

    let is_bold = style.map(|s| s.contains("bold")).unwrap_or(false);
    let is_dashed = style.map(|s| s.contains("dashed")).unwrap_or(false);
    let is_dotted = style.map(|s| s.contains("dotted")).unwrap_or(false);
    let is_invis = style.map(|s| s.contains("invis")).unwrap_or(false);

    let stroke_width = if is_bold { "3.0" } else { "1.5" };
    let font_weight = if is_bold { "font-weight: 700; " } else { "" };

    let dash_attr = if is_dashed {
        r#" stroke-dasharray="6,4""#
    } else if is_dotted {
        r#" stroke-dasharray="2,3""#
    } else {
        ""
    };

    let invis_attr = if is_invis {
        r#" opacity="0""#
    } else {
        ""
    };

    let cx = x + width / 2.0;
    let cy = y + height / 2.0;
    let w = width;
    let h = height;

    out.push_str(&format!(
        r##"    <g class="dl-node" id="node-{}"{}{}>
"##,
        escape_xml(id),
        shadow_attr,
        invis_attr
    ));

    // Render underlying SVG geometric shape (custom template or built-in shape)
    let custom_template = custom_shapes.and_then(|reg| reg.get_shape(shape));
    if let Some(template) = custom_template {
        let tw = template.width.unwrap_or(w);
        let th = template.height.unwrap_or(h);
        match &template.body {
            crate::ast::NodeShapeBody::Svg(raw_svg) => {
                render_custom_svg_template(
                    raw_svg,
                    x,
                    y,
                    w,
                    h,
                    tw,
                    th,
                    template.bounds,
                    template.rotate,
                    fill_color,
                    stroke_color,
                    stroke_width,
                    dash_attr,
                    out,
                );
            }
            crate::ast::NodeShapeBody::Primitives(primitives) => {
                render_custom_primitives_template(
                    primitives,
                    x,
                    y,
                    w,
                    h,
                    tw,
                    th,
                    template.bounds,
                    template.rotate,
                    fill_color,
                    stroke_color,
                    stroke_width,
                    dash_attr,
                    out,
                );
            }
        }
    } else {
        match shape {
        "circle" => {
            let r = (w.min(h) / 2.0).max(18.0);
            out.push_str(&format!(
                r##"      <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
"##,
                cx, cy, r, fill_color, stroke_color, stroke_width, dash_attr
            ));
        }
        "doublecircle" => {
            let r = (w.min(h) / 2.0).max(18.0);
            let inner_r = (r - 4.0).max(12.0);
            out.push_str(&format!(
                r##"      <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
      <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="none" stroke="{}" stroke-width="{}"{} />
"##,
                cx, cy, r, fill_color, stroke_color, stroke_width, dash_attr,
                cx, cy, inner_r, stroke_color, stroke_width, dash_attr
            ));
        }
        "ellipse" => {
            let rx = (w / 2.0).max(20.0);
            let ry = (h / 2.0).max(16.0);
            out.push_str(&format!(
                r##"      <ellipse cx="{:.1}" cy="{:.1}" rx="{:.1}" ry="{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
"##,
                cx, cy, rx, ry, fill_color, stroke_color, stroke_width, dash_attr
            ));
        }
        "diamond" | "condition" => {
            out.push_str(&format!(
                r##"      <polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
"##,
                cx, y, x + w, cy, cx, y + h, x, cy,
                fill_color, stroke_color, stroke_width, dash_attr
            ));
        }
        "database" => {
            let ry = 7.0;
            out.push_str(&format!(
                r##"      <path d="M {:.1} {:.1} L {:.1} {:.1} A {:.1} {:.1} 0 0 0 {:.1} {:.1} L {:.1} {:.1} Z" fill="{}" stroke="{}" stroke-width="{}"{} />
      <ellipse cx="{:.1}" cy="{:.1}" rx="{:.1}" ry="{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
"##,
                x, y + ry, x, y + h - ry, w / 2.0, ry, x + w, y + h - ry, x + w, y + ry,
                fill_color, stroke_color, stroke_width, dash_attr,
                cx, y + ry, w / 2.0, ry,
                fill_color, stroke_color, stroke_width, dash_attr
            ));
        }
        "document" => {
            let fold = 12.0;
            out.push_str(&format!(
                r##"      <path d="M {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} Z" fill="{}" stroke="{}" stroke-width="{}"{} />
      <polyline points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="none" stroke="{}" stroke-width="{}" />
"##,
                x, y, x + w, y, x + w, y + h - fold, x + w - fold, y + h, x, y + h,
                fill_color, stroke_color, stroke_width, dash_attr,
                x + w, y + h - fold, x + w - fold, y + h - fold, x + w - fold, y + h,
                stroke_color, stroke_width
            ));
        }
        "note" => {
            let fold = 12.0;
            out.push_str(&format!(
                r##"      <path d="M {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} Z" fill="{}" stroke="{}" stroke-width="{}"{} />
      <polyline points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="none" stroke="{}" stroke-width="{}" />
"##,
                x, y, x + w - fold, y, x + w, y + fold, x + w, y + h, x, y + h,
                fill_color, stroke_color, stroke_width, dash_attr,
                x + w - fold, y, x + w - fold, y + fold, x + w, y + fold,
                stroke_color, stroke_width
            ));
        }
        "folder" | "mail" => {
            let tab_w = (w * 0.4).min(40.0);
            let tab_h = 7.0;
            out.push_str(&format!(
                r##"      <path d="M {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} Z" fill="{}" stroke="{}" stroke-width="{}"{} />
"##,
                x, y + tab_h, x + tab_w, y + tab_h, x + tab_w + 6.0, y, x + w, y, x + w, y + h, x, y + h,
                fill_color, stroke_color, stroke_width, dash_attr
            ));
        }
        "cloud" => {
            // Octagonal cloud boundary with soft geometry
            let off = 10.0;
            out.push_str(&format!(
                r##"      <polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
"##,
                x + off, y, x + w - off, y, x + w, y + off, x + w, y + h - off,
                x + w - off, y + h, x + off, y + h, x, y + h - off, x, y + off,
                fill_color, stroke_color, stroke_width, dash_attr
            ));
        }
        "input" => {
            let skew = 14.0;
            out.push_str(&format!(
                r##"      <polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
"##,
                x + skew, y, x + w, y, x + w - skew, y + h, x, y + h,
                fill_color, stroke_color, stroke_width, dash_attr
            ));
        }
        "left" => {
            let tip = 14.0;
            out.push_str(&format!(
                r##"      <polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
"##,
                x + tip, y, x + w, y, x + w, y + h, x + tip, y + h, x, cy,
                fill_color, stroke_color, stroke_width, dash_attr
            ));
        }
        "right" | "actor" => {
            let tip = 14.0;
            out.push_str(&format!(
                r##"      <polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
"##,
                x, y, x + w - tip, y, x + w, cy, x + w - tip, y + h, x, y + h,
                fill_color, stroke_color, stroke_width, dash_attr
            ));
        }
        "loop" => {
            let off = 14.0;
            out.push_str(&format!(
                r##"      <polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
"##,
                x, y, x + w, y, x + w - off, y + h, x + off, y + h,
                fill_color, stroke_color, stroke_width, dash_attr
            ));
        }
        "loopin" => {
            let tip = 12.0;
            out.push_str(&format!(
                r##"      <polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
"##,
                cx, y, x + w, y + tip, x + w, y + h, x, y + h, x, y + tip,
                fill_color, stroke_color, stroke_width, dash_attr
            ));
        }
        "loopout" => {
            let tip = 12.0;
            out.push_str(&format!(
                r##"      <polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
"##,
                x, y, x + w, y, x + w, y + h - tip, cx, y + h, x, y + h - tip,
                fill_color, stroke_color, stroke_width, dash_attr
            ));
        }
        "preparation" => {
            let off = 14.0;
            out.push_str(&format!(
                r##"      <polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
"##,
                x + off, y, x + w - off, y, x + w, cy, x + w - off, y + h, x + off, y + h, x, cy,
                fill_color, stroke_color, stroke_width, dash_attr
            ));
        }
        "subroutine" => {
            let inset = 8.0;
            out.push_str(&format!(
                r##"      <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
      <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="{}"{} />
      <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="{}"{} />
"##,
                x, y, w, h, fill_color, stroke_color, stroke_width, dash_attr,
                x + inset, y, x + inset, y + h, stroke_color, stroke_width, dash_attr,
                x + w - inset, y, x + w - inset, y + h, stroke_color, stroke_width, dash_attr
            ));
        }
        "dots" => {
            out.push_str(&format!(
                r##"      <circle cx="{:.1}" cy="{:.1}" r="3.5" fill="{}" />
"##,
                cx, cy, stroke_color
            ));
        }
        "rect" | "box" | "square" => {
            out.push_str(&format!(
                r##"      <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
"##,
                x, y, w, h, fill_color, stroke_color, stroke_width, dash_attr
            ));
        }
        // "rounded", "roundedbox", "beginpoint", "endpoint", default
        _ => {
            let rx = if shape == "beginpoint" || shape == "endpoint" || shape == "terminator" || shape == "stadium" { 20.0 } else { 8.0 };
            out.push_str(&format!(
                r##"      <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}" ry="{:.1}" fill="{}" stroke="{}" stroke-width="{}"{} />
"##,
                x, y, w, h, rx, rx, fill_color, stroke_color, stroke_width, dash_attr
            ));
        }
    }
    }

    // Render node image / icon if present
    if let Some(img_path) = image {
        let clean_name = img_path
            .trim_start_matches('/')
            .trim_start_matches("icons/")
            .trim_start_matches("web/icons/");

        let href = format!("web/icons/{}", clean_name);
        let icon_size = 28.0;

        let (icon_x, icon_y, text_y) = if label.is_empty() || label == id {
            (cx - icon_size / 2.0, cy - icon_size / 2.0, cy + 18.0)
        } else {
            (cx - icon_size / 2.0, y + 4.0, y + icon_size + 14.0)
        };

        out.push_str(&format!(
            r##"      <image href="{}" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" preserveAspectRatio="xMidYMid meet" />
"##,
            escape_xml(&href), icon_x, icon_y, icon_size, icon_size
        ));

        if !label.is_empty() && label != id {
            out.push_str(&format!(
                r##"      <text x="{:.1}" y="{:.1}" class="dl-node-label" fill="{}" style="{}text-anchor: middle;">{}</text>
"##,
                cx, text_y, text_color, font_weight, escape_xml(label)
            ));
        }
    } else if shape != "dots" {
        let (text_cx, text_cy) = custom_template
            .and_then(|t| t.resolve_textbox_center(x, y, w, h))
            .unwrap_or((cx, cy));
        if label.contains('\n') {
            let lines: Vec<&str> = label.split('\n').collect();
            let line_h = 18.0;
            let total_h = (lines.len().saturating_sub(1) as f64) * line_h;
            let first_y = text_cy - total_h / 2.0;
            out.push_str(&format!(
                r##"      <text x="{:.1}" y="{:.1}" class="dl-node-label" fill="{}" style="{}text-anchor: middle; dominant-baseline: central;">"##,
                text_cx, first_y, text_color, font_weight
            ));
            for (idx, line) in lines.iter().enumerate() {
                if idx == 0 {
                    out.push_str(&format!(
                        r##"<tspan x="{:.1}" y="{:.1}">{}</tspan>"##,
                        text_cx, first_y, escape_xml(line)
                    ));
                } else {
                    out.push_str(&format!(
                        r##"<tspan x="{:.1}" dy="{:.1}">{}</tspan>"##,
                        text_cx, line_h, escape_xml(line)
                    ));
                }
            }
            out.push_str("</text>\n");
        } else {
            out.push_str(&format!(
                r##"      <text x="{:.1}" y="{:.1}" class="dl-node-label" fill="{}" style="{}text-anchor: middle; dominant-baseline: central;">{}</text>
"##,
                text_cx, text_cy, text_color, font_weight, escape_xml(label)
            ));
        }
    }

    out.push_str("    </g>\n");
}

fn render_custom_svg_template(
    raw_svg: &str,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    tw: f64,
    th: f64,
    bounds: Option<crate::ast::ShapeRect>,
    rotate: Option<f64>,
    fill_color: &str,
    stroke_color: &str,
    stroke_width: &str,
    dash_attr: &str,
    out: &mut String,
) {
    let trimmed = raw_svg.trim();
    let (parsed_vb, inner_content) = if let Some(start_idx) = trimmed.to_lowercase().find("<svg") {
        if let Some(tag_end) = trimmed[start_idx..].find('>') {
            let open_tag = &trimmed[start_idx..start_idx + tag_end];
            let after_open = &trimmed[start_idx + tag_end + 1..];
            let content = if let Some(close_idx) = after_open.to_lowercase().rfind("</svg>") {
                &after_open[..close_idx]
            } else {
                after_open
            };
            let vb = if let Some(vb_idx) = open_tag.to_lowercase().find("viewbox") {
                let rest = open_tag[vb_idx + 7..].trim_start();
                if let Some(eq_idx) = rest.find('=') {
                    let after_eq = rest[eq_idx + 1..].trim();
                    let quote_char = after_eq.chars().next().unwrap_or('"');
                    if quote_char == '"' || quote_char == '\'' {
                        let val = &after_eq[1..];
                        if let Some(end_q) = val.find(quote_char) {
                            Some(val[..end_q].to_string())
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };
            (vb.unwrap_or_else(|| format!("0 0 {:.1} {:.1}", tw, th)), content.trim())
        } else {
            (format!("0 0 {:.1} {:.1}", tw, th), trimmed)
        }
    } else {
        (format!("0 0 {:.1} {:.1}", tw, th), trimmed)
    };

    let viewbox = if let Some(b) = bounds {
        format!("{:.1} {:.1} {:.1} {:.1}", b.x, b.y, b.width, b.height)
    } else {
        parsed_vb
    };

    let rot_attr = if let Some(deg) = rotate.filter(|d| d.abs() > 1e-9) {
        let nums: Vec<f64> = viewbox
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<f64>().ok())
            .collect();
        let (vcx, vcy) = if nums.len() == 4 {
            (nums[0] + nums[2] / 2.0, nums[1] + nums[3] / 2.0)
        } else {
            (tw / 2.0, th / 2.0)
        };
        format!(r#" transform="rotate({:.2}, {:.2}, {:.2})""#, deg, vcx, vcy)
    } else {
        String::new()
    };

    let preserve_ratio = if bounds.is_some() || (tw - w).abs() > 1e-6 || (th - h).abs() > 1e-6 {
        ""
    } else {
        r#" preserveAspectRatio="none""#
    };

    out.push_str(&format!(
        r##"      <svg x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" viewBox="{}"{}>
        <g fill="{}" stroke="{}" stroke-width="{}"{}{}>
          {}
        </g>
      </svg>
"##,
        x, y, w, h, viewbox, preserve_ratio, fill_color, stroke_color, stroke_width, dash_attr, rot_attr, inner_content
    ));
}

fn render_custom_primitives_template(
    primitives: &[crate::ast::GeometryPrimitive],
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    tw: f64,
    th: f64,
    bounds: Option<crate::ast::ShapeRect>,
    rotate: Option<f64>,
    fill_color: &str,
    stroke_color: &str,
    stroke_width: &str,
    dash_attr: &str,
    out: &mut String,
) {
    let (vx, vy, vw, vh) = if let Some(b) = bounds {
        (b.x, b.y, b.width, b.height)
    } else {
        (0.0, 0.0, tw, th)
    };
    let rot_attr = if let Some(deg) = rotate.filter(|d| d.abs() > 1e-9) {
        format!(
            r#" transform="rotate({:.2}, {:.2}, {:.2})""#,
            deg,
            vx + vw / 2.0,
            vy + vh / 2.0
        )
    } else {
        String::new()
    };
    out.push_str(&format!(
        r##"      <svg x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" viewBox="{:.1} {:.1} {:.1} {:.1}">
        <g fill="{}" stroke="{}" stroke-width="{}"{}{}>
"##,
        x, y, w, h, vx, vy, vw, vh, fill_color, stroke_color, stroke_width, dash_attr, rot_attr
    ));

    for prim in primitives {
        let p_fill = prim.attributes.get("fill").map(|s| s.as_str());
        let p_stroke = prim.attributes.get("stroke").map(|s| s.as_str());
        let p_sw = prim.attributes.get("stroke-width").map(|s| s.as_str());

        let fill_attr = p_fill.map(|f| format!(r#" fill="{}""#, f)).unwrap_or_default();
        let stroke_attr = p_stroke.map(|s| format!(r#" stroke="{}""#, s)).unwrap_or_default();
        let sw_attr = p_sw.map(|sw| format!(r#" stroke-width="{}""#, sw)).unwrap_or_default();

        match prim.kind.as_str() {
            "rectangle" | "rect" => {
                let px = prim.attributes.get("x").map(|s| s.as_str()).unwrap_or("0");
                let py = prim.attributes.get("y").map(|s| s.as_str()).unwrap_or("0");
                let pw = prim.attributes.get("w").or_else(|| prim.attributes.get("width")).map(|s| s.as_str()).unwrap_or("100%");
                let ph = prim.attributes.get("h").or_else(|| prim.attributes.get("height")).map(|s| s.as_str()).unwrap_or("100%");
                let rx_attr = prim.attributes.get("rx").map(|v| format!(r#" rx="{}""#, v)).unwrap_or_default();
                let ry_attr = prim.attributes.get("ry").or_else(|| prim.attributes.get("rx")).map(|v| format!(r#" ry="{}""#, v)).unwrap_or_default();
                out.push_str(&format!(
                    r##"          <rect x="{}" y="{}" width="{}" height="{}"{}{}{}{}{} />
"##,
                    px, py, pw, ph, rx_attr, ry_attr, fill_attr, stroke_attr, sw_attr
                ));
            }
            "circle" => {
                let cx = prim.attributes.get("cx").map(|s| s.as_str()).unwrap_or("0");
                let cy = prim.attributes.get("cy").map(|s| s.as_str()).unwrap_or("0");
                let r = prim.attributes.get("r").or_else(|| prim.attributes.get("radius")).map(|s| s.as_str()).unwrap_or("10");
                out.push_str(&format!(
                    r##"          <circle cx="{}" cy="{}" r="{}"{}{}{} />
"##,
                    cx, cy, r, fill_attr, stroke_attr, sw_attr
                ));
            }
            "ellipse" => {
                let cx = prim.attributes.get("cx").map(|s| s.as_str()).unwrap_or("0");
                let cy = prim.attributes.get("cy").map(|s| s.as_str()).unwrap_or("0");
                let rx = prim.attributes.get("rx").map(|s| s.as_str()).unwrap_or("10");
                let ry = prim.attributes.get("ry").map(|s| s.as_str()).unwrap_or("10");
                out.push_str(&format!(
                    r##"          <ellipse cx="{}" cy="{}" rx="{}" ry="{}"{}{}{} />
"##,
                    cx, cy, rx, ry, fill_attr, stroke_attr, sw_attr
                ));
            }
            "polygon" => {
                let pts = prim.attributes.get("points").map(|s| s.as_str()).unwrap_or("");
                out.push_str(&format!(
                    r##"          <polygon points="{}"{}{}{} />
"##,
                    pts, fill_attr, stroke_attr, sw_attr
                ));
            }
            "polyline" => {
                let pts = prim.attributes.get("points").map(|s| s.as_str()).unwrap_or("");
                let default_fill = if fill_attr.is_empty() { r#" fill="none""# } else { &fill_attr };
                out.push_str(&format!(
                    r##"          <polyline points="{}"{}{}{} />
"##,
                    pts, default_fill, stroke_attr, sw_attr
                ));
            }
            "line" => {
                let x1 = prim.attributes.get("x1").map(|s| s.as_str()).unwrap_or("0");
                let y1 = prim.attributes.get("y1").map(|s| s.as_str()).unwrap_or("0");
                let x2 = prim.attributes.get("x2").map(|s| s.as_str()).unwrap_or("0");
                let y2 = prim.attributes.get("y2").map(|s| s.as_str()).unwrap_or("0");
                out.push_str(&format!(
                    r##"          <line x1="{}" y1="{}" x2="{}" y2="{}"{}{}{} />
"##,
                    x1, y1, x2, y2, fill_attr, stroke_attr, sw_attr
                ));
            }
            "path" => {
                let d = prim.attributes.get("d").map(|s| s.as_str()).unwrap_or("");
                out.push_str(&format!(
                    r##"          <path d="{}"{}{}{} />
"##,
                    d, fill_attr, stroke_attr, sw_attr
                ));
            }
            _ => {}
        }
    }

    out.push_str("        </g>\n      </svg>\n");
}

/// Sanitizes an operator symbol (e.g. `<~>` or `<>`) into a valid XML/CSS identifier
pub fn sanitize_operator_id(symbol: &str) -> String {
    let mut s = String::new();
    for c in symbol.chars() {
        match c {
            '<' => s.push_str("lt_"),
            '>' => s.push_str("gt_"),
            '-' => s.push_str("dash_"),
            '.' => s.push_str("dot_"),
            '=' => s.push_str("eq_"),
            '~' => s.push_str("tilde_"),
            '*' => s.push_str("star_"),
            '|' => s.push_str("pipe_"),
            '/' => s.push_str("slash_"),
            c if c.is_ascii_alphanumeric() || c == '_' => s.push(c),
            _ => s.push('_'),
        }
    }
    s
}

/// Renders a dynamic SVG `<marker>` element in `<defs>` for a custom arrowhead
pub fn render_custom_marker(
    marker_id: &str,
    arrowhead: &crate::ast::ArrowheadSpec,
    custom_shapes: Option<&crate::ast::TypeRegistry>,
    default_stroke: &str,
    out: &mut String,
) {
    let w = arrowhead.width.unwrap_or(12.0);
    let h = arrowhead.height.unwrap_or(12.0);
    let rotation = arrowhead.rotation.unwrap_or(0.0);

    // Check if the shape is a custom template in the registry
    if let Some(template) = custom_shapes.and_then(|reg| reg.get_shape(&arrowhead.shape)) {
        let tw = template.width.unwrap_or(w);
        let th = template.height.unwrap_or(h);
        let ref_x = arrowhead.ref_x.unwrap_or(tw * 0.9);
        let ref_y = arrowhead.ref_y.unwrap_or(th / 2.0);

        out.push_str(&format!(
            r##"    <marker id="{}" viewBox="0 0 {:.1} {:.1}" refX="{:.1}" refY="{:.1}" markerWidth="{:.1}" markerHeight="{:.1}" orient="auto-start-reverse">
"##,
            marker_id, tw, th, ref_x, ref_y, w, h
        ));

        let rot_open = if rotation != 0.0 {
            format!(r#"      <g transform="rotate({:.1} {:.1} {:.1})">"#, rotation, ref_x, ref_y)
        } else {
            String::new()
        };
        let rot_close = if rotation != 0.0 { "      </g>\n" } else { "" };

        if !rot_open.is_empty() {
            out.push_str(&rot_open);
            out.push('\n');
        }

        match &template.body {
            crate::ast::NodeShapeBody::Svg(raw_svg) => {
                let trimmed = raw_svg.trim();
                let inner = if let Some(start) = trimmed.find('>') {
                    if let Some(end) = trimmed.rfind("</") {
                        &trimmed[start + 1..end]
                    } else {
                        trimmed
                    }
                } else {
                    trimmed
                };
                out.push_str(&format!(
                    r##"      <g fill="{}" stroke="{}">
        {}
      </g>
"##,
                    default_stroke, default_stroke, inner.trim()
                ));
            }
            crate::ast::NodeShapeBody::Primitives(primitives) => {
                out.push_str(&format!(
                    r##"      <g fill="{}" stroke="{}">
"##,
                    default_stroke, default_stroke
                ));
                for prim in primitives {
                    let p_fill = prim.attributes.get("fill").map(|s| s.as_str()).unwrap_or(default_stroke);
                    let p_stroke = prim.attributes.get("stroke").map(|s| s.as_str()).unwrap_or(default_stroke);
                    let p_sw = prim.attributes.get("stroke-width").map(|s| s.as_str()).unwrap_or("1.2");

                    match prim.kind.as_str() {
                        "rectangle" | "rect" => {
                            let px = prim.attributes.get("x").map(|s| s.as_str()).unwrap_or("0");
                            let py = prim.attributes.get("y").map(|s| s.as_str()).unwrap_or("0");
                            let pw = prim.attributes.get("w").or_else(|| prim.attributes.get("width")).map(|s| s.as_str()).unwrap_or("100%");
                            let ph = prim.attributes.get("h").or_else(|| prim.attributes.get("height")).map(|s| s.as_str()).unwrap_or("100%");
                            out.push_str(&format!(
                                r##"        <rect x="{}" y="{}" width="{}" height="{}" fill="{}" stroke="{}" stroke-width="{}" />
"##,
                                px, py, pw, ph, p_fill, p_stroke, p_sw
                            ));
                        }
                        "circle" => {
                            let cx = prim.attributes.get("cx").map(|s| s.as_str()).unwrap_or("0");
                            let cy = prim.attributes.get("cy").map(|s| s.as_str()).unwrap_or("0");
                            let r = prim.attributes.get("r").or_else(|| prim.attributes.get("radius")).map(|s| s.as_str()).unwrap_or("5");
                            out.push_str(&format!(
                                r##"        <circle cx="{}" cy="{}" r="{}" fill="{}" stroke="{}" stroke-width="{}" />
"##,
                                cx, cy, r, p_fill, p_stroke, p_sw
                            ));
                        }
                        "ellipse" => {
                            let cx = prim.attributes.get("cx").map(|s| s.as_str()).unwrap_or("0");
                            let cy = prim.attributes.get("cy").map(|s| s.as_str()).unwrap_or("0");
                            let rx = prim.attributes.get("rx").map(|s| s.as_str()).unwrap_or("6");
                            let ry = prim.attributes.get("ry").map(|s| s.as_str()).unwrap_or("4");
                            out.push_str(&format!(
                                r##"        <ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{}" stroke="{}" stroke-width="{}" />
"##,
                                cx, cy, rx, ry, p_fill, p_stroke, p_sw
                            ));
                        }
                        "polygon" => {
                            let pts = prim.attributes.get("points").map(|s| s.as_str()).unwrap_or("");
                            out.push_str(&format!(
                                r##"        <polygon points="{}" fill="{}" stroke="{}" stroke-width="{}" />
"##,
                                pts, p_fill, p_stroke, p_sw
                            ));
                        }
                        "path" => {
                            let d = prim.attributes.get("d").map(|s| s.as_str()).unwrap_or("");
                            out.push_str(&format!(
                                r##"        <path d="{}" fill="{}" stroke="{}" stroke-width="{}" />
"##,
                                d, p_fill, p_stroke, p_sw
                            ));
                        }
                        _ => {}
                    }
                }
                out.push_str("      </g>\n");
            }
        }

        if !rot_close.is_empty() {
            out.push_str(rot_close);
        }

        out.push_str("    </marker>\n");
    } else {
        // Built-in shape or primitive
        let shape = arrowhead.shape.as_str();
        let ref_x = arrowhead.ref_x.unwrap_or(match shape {
            "diamond" | "condition" => w / 2.0,
            "circle" | "doublecircle" => w / 2.0,
            "box" | "rect" | "square" => w * 0.9,
            _ => w * 0.9,
        });
        let ref_y = arrowhead.ref_y.unwrap_or(h / 2.0);

        out.push_str(&format!(
            r##"    <marker id="{}" viewBox="0 0 {:.1} {:.1}" refX="{:.1}" refY="{:.1}" markerWidth="{:.1}" markerHeight="{:.1}" orient="auto-start-reverse">
"##,
            marker_id, w, h, ref_x, ref_y, w, h
        ));

        let rot_open = if rotation != 0.0 {
            format!(r#"      <g transform="rotate({:.1} {:.1} {:.1})">"#, rotation, ref_x, ref_y)
        } else {
            String::new()
        };
        let rot_close = if rotation != 0.0 { "      </g>\n" } else { "" };

        if !rot_open.is_empty() {
            out.push_str(&rot_open);
            out.push('\n');
        }

        match shape {
            "diamond" | "condition" => {
                out.push_str(&format!(
                    r##"      <polygon points="{:.1},1 {:.1},{:.1} {:.1},{:.1} 1,{:.1}" fill="{}" stroke="{}" stroke-width="1.2" />
"##,
                    w / 2.0, w - 1.0, h / 2.0, w / 2.0, h - 1.0, h / 2.0, default_stroke, default_stroke
                ));
            }
            "circle" => {
                let r = (w.min(h) / 2.0 - 1.0).max(1.0);
                out.push_str(&format!(
                    r##"      <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}" stroke="{}" stroke-width="1.2" />
"##,
                    w / 2.0, h / 2.0, r, default_stroke, default_stroke
                ));
            }
            "doublecircle" => {
                let r = (w.min(h) / 2.0 - 1.0).max(1.0);
                let ir = (r - 2.0).max(0.5);
                out.push_str(&format!(
                    r##"      <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}" stroke="{}" stroke-width="1.2" />
      <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="none" stroke="#ffffff" stroke-width="0.8" />
"##,
                    w / 2.0, h / 2.0, r, default_stroke, default_stroke,
                    w / 2.0, h / 2.0, ir
                ));
            }
            "box" | "rect" | "square" => {
                out.push_str(&format!(
                    r##"      <rect x="1" y="1" width="{:.1}" height="{:.1}" rx="1" fill="{}" stroke="{}" stroke-width="1.2" />
"##,
                    w - 2.0, h - 2.0, default_stroke, default_stroke
                ));
            }
            _ => {
                // Default triangular arrowhead
                out.push_str(&format!(
                    r##"      <path d="M 0 1.5 L {:.1} {:.1} L 0 {:.1} z" fill="{}" />
"##,
                    w, h / 2.0, h - 1.5, default_stroke
                ));
            }
        }

        if !rot_close.is_empty() {
            out.push_str(rot_close);
        }

        out.push_str("    </marker>\n");
    }
}

