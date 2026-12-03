use crate::ast::*;
use crate::{DiagrammerParser, Rule};
use pest::iterators::{Pair, Pairs};
use pest::Parser;

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Debug, Default, Clone)]
struct ParsedVertex {
    name: String,
    style: Option<String>,
    shape: Option<String>,
    color: Option<String>,
    image: Option<String>,
    label: Option<String>,
    edge_label: Option<String>,
    textcolor: Option<String>,
    url: Option<String>,
    compass: Option<String>,
    weight: Option<(f64, bool)>,
}

#[derive(Debug, Clone, Default)]
struct DestructuredLabel {
    label: Option<String>,
    textcolor: Option<String>,
    url: Option<String>,
}

pub struct AstBuilder {
    pub canvas: GraphCanvas,
    group_stack: Vec<GraphGroup>,
    context: ParsingContext,
    noedges: HashSet<String>,
    included_files: HashSet<String>,
    base_dir: Option<std::path::PathBuf>,
    logical_files: std::collections::HashMap<String, String>,
    explicit_vertex_colors: HashSet<String>,
    explicit_vertex_textcolors: HashSet<String>,
    last_inner_weights: std::collections::HashMap<String, (f64, bool)>,
    last_inner_edge_labels: std::collections::HashMap<String, String>,
    last_seen_vertex: Option<String>,
    pending_endif_group: Option<String>,
    has_inline_theme: bool,
    auto_shape: Option<String>,
    auto_edge: Option<bool>,
    last_auto_edge_vertex: Option<String>,
}

impl Default for AstBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Extracts inner display text from a `NODE_BRACKET_LABEL` token (`[...]`),
/// supporting escaped `\]` and single-line or multi-line formatting.
pub(crate) fn extract_bracket_label_text(raw: &str) -> String {
    let inner = raw
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(raw);
    let normalized = inner.replace("\\]", "]").replace("\r\n", "\n");
    if normalized.contains('\n') {
        normalized
            .lines()
            .map(|l| l.trim_end())
            .collect::<Vec<_>>()
            .join("\n")
            .trim_matches('\n')
            .to_string()
    } else {
        normalized.trim().to_string()
    }
}

/// Computes a deterministic, generator-safe internal identifier for freeform
/// bracketed nodes like `[Hahah this is awesome]` so repeated references
/// resolve to the exact same vertex across DOT, Mermaid, PlantUML, and native SVG.
pub(crate) fn freeform_bracket_node_id(label: &str) -> String {
    let mut slug = String::new();
    let mut prev_us = false;
    for ch in label.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_us = false;
        } else if !slug.is_empty() && !prev_us {
            slug.push('_');
            prev_us = true;
        }
        if slug.len() >= 24 {
            break;
        }
    }
    let slug = slug.trim_matches('_');
    let mut h: u32 = 0x811c9dc5;
    for b in label.as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(0x01000193);
    }
    if slug.is_empty() {
        format!("n_{:08x}", h)
    } else {
        format!("n_{}_{:08x}", slug, h)
    }
}

fn parse_shape_rect_args(args: &str) -> Option<ShapeRect> {
    let mut x = None;
    let mut y = None;
    let mut w = None;
    let mut h = None;
    let mut positional: Vec<f64> = Vec::new();

    for token in args.split(|c: char| c == ',' || c == ';') {
        let t = token.trim();
        if t.is_empty() {
            continue;
        }
        if let Some((k, v)) = t.split_once('=').or_else(|| t.split_once(':')) {
            if let Ok(num) = v.trim().parse::<f64>() {
                match k.trim().to_ascii_lowercase().as_str() {
                    "x" => x = Some(num),
                    "y" => y = Some(num),
                    "w" | "width" => w = Some(num),
                    "h" | "height" => h = Some(num),
                    _ => {}
                }
            }
        } else if let Ok(num) = t.parse::<f64>() {
            positional.push(num);
        }
    }

    if positional.len() == 4 {
        Some(ShapeRect {
            x: x.unwrap_or(positional[0]),
            y: y.unwrap_or(positional[1]),
            width: w.unwrap_or(positional[2]),
            height: h.unwrap_or(positional[3]),
        })
    } else if positional.len() == 2 && x.is_none() && y.is_none() && w.is_none() && h.is_none() {
        Some(ShapeRect {
            x: 0.0,
            y: 0.0,
            width: positional[0],
            height: positional[1],
        })
    } else if w.is_some() && h.is_some() {
        Some(ShapeRect {
            x: x.unwrap_or(0.0),
            y: y.unwrap_or(0.0),
            width: w.unwrap(),
            height: h.unwrap(),
        })
    } else {
        None
    }
}

fn parse_shape_point_args(args: &str) -> Option<ShapePoint> {
    let mut x = None;
    let mut y = None;
    let mut positional: Vec<f64> = Vec::new();

    for token in args.split(|c: char| c == ',' || c == ';') {
        let t = token.trim();
        if t.is_empty() {
            continue;
        }
        if let Some((k, v)) = t.split_once('=').or_else(|| t.split_once(':')) {
            if let Ok(num) = v.trim().parse::<f64>() {
                match k.trim().to_ascii_lowercase().as_str() {
                    "x" => x = Some(num),
                    "y" => y = Some(num),
                    _ => {}
                }
            }
        } else if let Ok(num) = t.parse::<f64>() {
            positional.push(num);
        }
    }

    if let (Some(xv), Some(yv)) = (x, y) {
        Some(ShapePoint { x: xv, y: yv })
    } else if positional.len() >= 2 {
        Some(ShapePoint {
            x: x.unwrap_or(positional[0]),
            y: y.unwrap_or(positional[1]),
        })
    } else {
        None
    }
}

fn parse_rotate_arg(args: &str) -> Option<f64> {
    for token in args.split(|c: char| c == ',' || c == ';') {
        let t = token.trim();
        if t.is_empty() {
            continue;
        }
        if let Some((k, v)) = t.split_once('=').or_else(|| t.split_once(':')) {
            let kl = k.trim().to_ascii_lowercase();
            if matches!(kl.as_str(), "angle" | "deg" | "degrees" | "rotate" | "r") {
                if let Ok(num) = v.trim().parse::<f64>() {
                    return Some(num);
                }
            }
        } else if let Ok(num) = t.parse::<f64>() {
            return Some(num);
        }
    }
    None
}

fn parse_import_transform_args(args: &str) -> (f64, f64, f64) {
    let mut dx = 0.0;
    let mut dy = 0.0;
    let mut rot = 0.0;
    let mut positional: Vec<f64> = Vec::new();

    for token in args.split(|c: char| c == ',' || c == ';') {
        let t = token.trim();
        if t.is_empty() {
            continue;
        }
        if let Some((k, v)) = t.split_once('=').or_else(|| t.split_once(':')) {
            if let Ok(num) = v.trim().parse::<f64>() {
                match k.trim().to_ascii_lowercase().as_str() {
                    "x" | "dx" => dx = num,
                    "y" | "dy" => dy = num,
                    "rotate" | "angle" | "deg" | "r" => rot = num,
                    _ => {}
                }
            }
        } else if let Ok(num) = t.parse::<f64>() {
            positional.push(num);
        }
    }

    if positional.len() >= 2 {
        dx = positional[0];
        dy = positional[1];
    }
    if positional.len() >= 3 {
        rot = positional[2];
    }
    (dx, dy, rot)
}

fn extract_svg_viewbox_and_inner(raw_svg: &str) -> (Option<String>, String) {
    let trimmed = raw_svg.trim();
    let lower = trimmed.to_ascii_lowercase();
    if let Some(start_idx) = lower.find("<svg") {
        if let Some(rel_end) = trimmed[start_idx..].find('>') {
            let open_tag = &trimmed[start_idx..start_idx + rel_end];
            let after_open = &trimmed[start_idx + rel_end + 1..];
            let inner = if let Some(close_idx) = after_open.to_ascii_lowercase().rfind("</svg>") {
                after_open[..close_idx].trim().to_string()
            } else {
                after_open.trim().to_string()
            };
            let vb = open_tag.to_ascii_lowercase().find("viewbox").and_then(|vb_idx| {
                let rest = open_tag[vb_idx + 7..].trim_start();
                let eq_idx = rest.find('=')?;
                let after_eq = rest[eq_idx + 1..].trim();
                let q = after_eq.chars().next()?;
                if q == '"' || q == '\'' {
                    let val = &after_eq[1..];
                    val.find(q).map(|end| val[..end].to_string())
                } else {
                    None
                }
            });
            return (vb, inner);
        }
    }
    (None, trimmed.to_string())
}

fn compose_svg_layers(layers: &[String]) -> String {
    let mut viewbox: Option<String> = None;
    let mut parts: Vec<String> = Vec::with_capacity(layers.len());
    for layer in layers {
        let (vb, inner) = extract_svg_viewbox_and_inner(layer);
        if viewbox.is_none() {
            viewbox = vb;
        }
        if !inner.is_empty() {
            parts.push(inner);
        }
    }
    if let Some(vb) = viewbox {
        format!("<svg viewBox=\"{}\">\n{}\n</svg>", vb, parts.join("\n"))
    } else {
        format!("<svg>\n{}\n</svg>", parts.join("\n"))
    }
}

pub(crate) fn builtin_include_content(target: &str) -> Option<&'static str> {
    match target {
        "theme/dark" | "dark" => Some("theme {\n  background: #0d1117\n  color: #c9d1d9\n  vertex-color: #161b22\n  edge-color: #58a6ff\n}\n"),
        "theme/light" | "light" => Some("theme {\n  background: #ffffff\n  color: #24292f\n  vertex-color: #f6f8fa\n  edge-color: #0969da\n}\n"),
        "theme/nord" | "nord" => Some("theme {\n  background: #2e3440\n  color: #eceff4\n  vertex-color: #3b4252\n  edge-color: #88c0d0\n}\n"),
        "layout/compact" | "compact" => Some("layout {\n  node-sep: 10\n  rank-sep: 15\n  node-padding: 5\n}\n"),
        "shapes/flowchart" | "shapes/default" | "flowchart" => Some(include_str!("presets/shapes_flowchart.diag")),
        _ => None,
    }
}

/// Preloaded default standard shape library (parsed once per process via `OnceLock`).
/// Available automatically in all diagrams without requiring an explicit `include`;
/// user `define <name> { ... }` blocks override any shape in this library.
pub(crate) fn default_shape_library() -> &'static HashMap<String, NodeShapeTemplate> {
    static LIB: OnceLock<HashMap<String, NodeShapeTemplate>> = OnceLock::new();
    LIB.get_or_init(|| {
        let mut builder = AstBuilder::new();
        let src = include_str!("presets/shapes_flowchart.diag");
        if let Ok(pairs) = DiagrammerParser::parse(Rule::diagram, src) {
            for pair in pairs {
                if pair.as_rule() == Rule::diagram {
                    for inner in pair.into_inner() {
                        if inner.as_rule() == Rule::statement {
                            if let Some(stmt_child) = inner.into_inner().next() {
                                if stmt_child.as_rule() == Rule::define_block {
                                    let _ = builder.process_define_block_inner(stmt_child, false);
                                }
                            }
                        }
                    }
                }
            }
        }
        builder.canvas.type_registry.shapes
    })
}

fn collect_define_shape_names(source: &str, out: &mut HashSet<String>) {
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("define ") {
            let rest = trimmed["define ".len()..].trim_start();
            if !rest.starts_with("operator ")
                && !rest.starts_with("operator{")
                && !rest.starts_with("operator(")
            {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if !name.is_empty() {
                    out.insert(name);
                }
            }
        } else if trimmed.starts_with("include ") {
            let rest = trimmed["include ".len()..].trim();
            let target = rest.trim_matches('"').trim_matches('\'');
            if let Some(preset) = builtin_include_content(target) {
                collect_define_shape_names(preset, out);
            }
        }
    }
}

pub(crate) fn preprocess_custom_shapes(input: &str) -> String {
    let empty = HashSet::new();
    preprocess_custom_shapes_with_extra(input, &empty)
}

pub(crate) fn preprocess_custom_shapes_with_extra(
    input: &str,
    extra_shapes: &HashSet<String>,
) -> String {
    let mut explicit_shapes = extra_shapes.clone();
    collect_define_shape_names(input, &mut explicit_shapes);
    let preloaded_shapes = default_shape_library();

    if explicit_shapes.is_empty() && preloaded_shapes.is_empty() {
        return input.to_string();
    }

    let mut output = String::with_capacity(input.len());
    let mut define_brace_depth: i32 = 0;
    let mut in_define_block = false;
    let mut in_bracket = false;
    for line_with_nl in input.split_inclusive('\n') {
        let (line, nl) = if let Some(s) = line_with_nl.strip_suffix("\r\n") {
            (s, "\r\n")
        } else if let Some(s) = line_with_nl.strip_suffix('\n') {
            (s, "\n")
        } else {
            (line_with_nl, "")
        };
        let trimmed = line.trim();
        if !in_bracket && !in_define_block && trimmed.starts_with("define ") {
            in_define_block = true;
            define_brace_depth = 0;
        }
        if in_define_block {
            output.push_str(line);
            output.push_str(nl);
            for ch in line.chars() {
                if ch == '{' {
                    define_brace_depth += 1;
                } else if ch == '}' {
                    define_brace_depth -= 1;
                }
            }
            if define_brace_depth <= 0 && trimmed.contains('}') {
                in_define_block = false;
                define_brace_depth = 0;
            }
            continue;
        }

        let modified_line =
            rewrite_custom_shapes_in_line(line, &explicit_shapes, preloaded_shapes, &mut in_bracket);
        output.push_str(&modified_line);
        output.push_str(nl);
    }

    output
}

fn is_control_or_directive_line(trimmed: &str) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    for kw in [
        "if ", "elseif ", "elif ", "while ", "until ", "for ",
        "visualizer ", "include ", "title ", "direction ",
        "auto ", "shape ", "data ", "data{", "theme ", "theme{",
        "layout ", "layout{", "group ",
    ] {
        if lower.starts_with(kw) {
            return true;
        }
    }
    false
}

/// Checks if a preloaded standard shape token at `end_idx` is actually used as a shape prefix
/// (i.e. followed by horizontal whitespace and then a node identifier or `[label]`,
/// NOT followed by an edge operator, `{`, `)`, `,`, `#`, or end-of-line).
fn is_shape_prefix_context(line: &str, end_idx: usize) -> bool {
    let bytes = line.as_bytes();
    let len = bytes.len();
    if end_idx >= len || (bytes[end_idx] != b' ' && bytes[end_idx] != b'\t') {
        return false;
    }
    let mut j = end_idx;
    while j < len && (bytes[j] == b' ' || bytes[j] == b'\t') {
        j += 1;
    }
    if j >= len {
        return false;
    }
    let next = bytes[j];
    // Next token must start a vertex name (letter/underscore) or `[label]` or `(` group
    // and NOT be an edge operator (`>`, `<`, `-`, `=`, `.`, `~`, `*`, `/`, `|`), `{`, `}`, `,`, `#`, `;`
    if next == b'[' {
        return true;
    }
    if next.is_ascii_alphabetic() || next == b'_' {
        // Also guard against trailing keywords like `then` / `do` / `else`
        let word_end = line[j..]
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .map(|o| j + o)
            .unwrap_or(len);
        let next_word = &line[j..word_end];
        let nw_lower = next_word.to_ascii_lowercase();
        if matches!(nw_lower.as_str(), "then" | "do" | "else" | "end" | "and" | "or") {
            return false;
        }
        return true;
    }
    false
}

fn rewrite_custom_shapes_in_line(
    line: &str,
    explicit_shapes: &HashSet<String>,
    preloaded_shapes: &HashMap<String, NodeShapeTemplate>,
    in_bracket: &mut bool,
) -> String {
    let skip_preloaded = is_control_or_directive_line(line.trim());
    let mut result = String::with_capacity(line.len() + 16);
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut in_quote: Option<u8> = None;

    while i < len {
        let b = bytes[i];

        // Inside `[...]` node bracket label: keep verbatim (supports multi-line brackets)
        if *in_bracket {
            if b == b'\\' && i + 1 < len {
                result.push(b as char);
                result.push(bytes[i + 1] as char);
                i += 2;
                continue;
            }
            if b == b']' {
                *in_bracket = false;
            }
            result.push(b as char);
            i += 1;
            continue;
        }

        // Handle escape characters inside quotes
        if in_quote.is_some() && b == b'\\' && i + 1 < len {
            result.push(b as char);
            result.push(bytes[i + 1] as char);
            i += 2;
            continue;
        }

        // Handle quote transitions
        if in_quote.is_none() && (b == b'"' || b == b'\'') {
            in_quote = Some(b);
            result.push(b as char);
            i += 1;
            continue;
        } else if in_quote == Some(b) {
            in_quote = None;
            result.push(b as char);
            i += 1;
            continue;
        }

        // If inside quote, keep character verbatim without shape replacement
        if in_quote.is_some() {
            result.push(b as char);
            i += 1;
            continue;
        }

        // Entering `[...]` node bracket label
        if b == b'[' {
            *in_bracket = true;
            result.push(b as char);
            i += 1;
            continue;
        }

        // Comment check: if "//" outside quotes, the rest of line is comment
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            result.push_str(&line[i..]);
            break;
        }

        // Unquoted ';' label check: rest of line is display label text, never shape keywords
        if b == b';' {
            result.push_str(&line[i..]);
            break;
        }

        // Word start boundary check
        let is_word_start = i == 0 || (!bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'_');
        if is_word_start {
            let mut matched_shape: Option<&str> = None;
            for shape in explicit_shapes {
                let slen = shape.len();
                if i + slen <= len && &line[i..i + slen] == shape.as_str() {
                    // Check word end boundary: followed by whitespace, '{', or '('
                    let after = if i + slen < len { bytes[i + slen] } else { b' ' };
                    if after.is_ascii_whitespace() || after == b'{' || after == b'(' {
                        matched_shape = Some(shape.as_str());
                        break;
                    }
                }
            }

            // If not an explicit `define` shape, check the preloaded standard shape library
            // using strict shape-prefix lookahead so ordinary node names (e.g. `process > merge`)
            // and `data { ... }` blocks never collide.
            if matched_shape.is_none() && !skip_preloaded {
                let word_end = line[i..]
                    .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .map(|o| i + o)
                    .unwrap_or(len);
                let word = &line[i..word_end];
                if !word.is_empty()
                    && preloaded_shapes.contains_key(word)
                    && is_shape_prefix_context(line, word_end)
                {
                    matched_shape = Some(word);
                }
            }

            if let Some(shape) = matched_shape {
                result.push_str("__custom_shape__");
                result.push_str(shape);
                i += shape.len();
                continue;
            }
        }

        result.push(b as char);
        i += 1;
    }

    result
}

impl AstBuilder {
    pub fn new() -> Self {
        let mut context = ParsingContext::default();
        context.current_container = Some("...GraphCanvas".to_string());
        context.container_exit = Some(1);
        context.graphinner_index = Some(1);
        context.group_ids = Some(1);

        Self {
            canvas: GraphCanvas::new(),
            group_stack: Vec::new(),
            context,
            noedges: HashSet::new(),
            included_files: HashSet::new(),
            base_dir: None,
            logical_files: std::collections::HashMap::new(),
            explicit_vertex_colors: HashSet::new(),
            explicit_vertex_textcolors: HashSet::new(),
            last_inner_weights: std::collections::HashMap::new(),
            last_inner_edge_labels: std::collections::HashMap::new(),
            last_seen_vertex: None,
            pending_endif_group: None,
            has_inline_theme: false,
            auto_shape: None,
            auto_edge: None,
            last_auto_edge_vertex: None,
        }
    }

    pub fn with_base_dir(mut self, path: impl Into<std::path::PathBuf>) -> Self {
        self.base_dir = Some(path.into());
        self
    }

    pub fn with_logical_files(mut self, files: std::collections::HashMap<String, String>) -> Self {
        self.logical_files = files;
        self
    }

    pub fn parse_and_process(&mut self, input: &str) -> Result<(), String> {
        let existing_shapes: HashSet<String> = self
            .canvas
            .type_registry
            .shapes
            .keys()
            .cloned()
            .collect();
        let preprocessed = preprocess_custom_shapes_with_extra(input, &existing_shapes);
        let pairs = DiagrammerParser::parse(Rule::diagram, &preprocessed).map_err(|e| {
            let (mut line, col) = match e.line_col {
                pest::error::LineColLocation::Pos((l, c)) => (l, c),
                pest::error::LineColLocation::Span((l, c), _) => (l, c),
            };
            if line > 1 && col == 1 {
                line -= 1;
            }
            format!("Parse error on line {}: {}", line, e)
        })?;

        // Pass 1: Scan for define blocks to register all custom types
        for pair in pairs.clone() {
            if pair.as_rule() == Rule::diagram {
                for inner in pair.into_inner() {
                    if inner.as_rule() == Rule::statement {
                        for stmt_child in inner.into_inner() {
                            if stmt_child.as_rule() == Rule::define_block {
                                self.process_define_block(stmt_child)?;
                            } else if stmt_child.as_rule() == Rule::define_operator_block {
                                self.process_define_operator_block(stmt_child)?;
                            }
                        }
                    }
                }
            }
        }

        // Pass 2: Process all statements (including vertices with custom types)
        for pair in pairs {
            if pair.as_rule() == Rule::diagram {
                for inner in pair.into_inner() {
                    if inner.as_rule() == Rule::statement {
                        self.process_statement(inner.into_inner())?;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn build(mut self, input: &str) -> Result<GraphCanvas, String> {
        self.parse_and_process(input)?;

        // Flush any unclosed groups back to canvas
        while let Some(group) = self.group_stack.pop() {
            if let Some(parent) = self.group_stack.last_mut() {
                parent.objects.push(GraphObject::Group(Box::new(group)));
            } else {
                self.canvas.objects.push(GraphObject::Group(Box::new(group)));
            }
        }

        self.apply_theme_defaults_to_canvas();

        self.canvas.parsing_context = Some(self.context);
        Ok(self.canvas)
    }

    fn apply_theme_defaults_to_canvas(&mut self) {
        if !self.has_inline_theme {
            return;
        }
        let default_vc = self.canvas.defaults.vertexcolor.clone();
        let default_vtc = self.canvas.defaults.vertextextcolor.clone();
        let default_ec = self.canvas.defaults.edgecolor.clone();
        let default_etc = self.canvas.defaults.edgetextcolor.clone();

        fn update_objects(
            objs: &mut [GraphObject],
            inherited_vc: Option<&str>,
            inherited_vtc: Option<&str>,
            inherited_ec: Option<&str>,
            inherited_etc: Option<&str>,
            explicit_v_colors: &HashSet<String>,
            explicit_v_textcolors: &HashSet<String>,
        ) {
            for obj in objs.iter_mut() {
                match obj {
                    GraphObject::VertexRef { vertex } => {
                        if !explicit_v_colors.contains(&vertex.name) {
                            if let Some(vc) = inherited_vc {
                                vertex.color = Some(vc.to_string());
                            }
                        }
                        if !explicit_v_textcolors.contains(&vertex.name) {
                            if let Some(vtc) = inherited_vtc {
                                vertex.textcolor = Some(vtc.to_string());
                            }
                        }
                    }
                    GraphObject::Vertex(vertex) => {
                        if !explicit_v_colors.contains(&vertex.name) {
                            if let Some(vc) = inherited_vc {
                                vertex.color = Some(vc.to_string());
                            }
                        }
                        if !explicit_v_textcolors.contains(&vertex.name) {
                            if let Some(vtc) = inherited_vtc {
                                vertex.textcolor = Some(vtc.to_string());
                            }
                        }
                    }
                    GraphObject::Edge { edge } => {
                        if edge.parent.is_none() && !edge.has_explicit_color {
                            if let Some(ec) = inherited_ec {
                                edge.color = Some(ec.to_string());
                            }
                        }
                        if edge.parent.is_none() && !edge.has_explicit_textcolor {
                            if let Some(etc) = inherited_etc {
                                edge.textcolor = Some(etc.to_string());
                            }
                        }
                    }
                    GraphObject::Group(group) => {
                        let grp_vc = group.defaults.vertexcolor.as_deref().or(inherited_vc);
                        let grp_vtc = group.defaults.vertextextcolor.as_deref().or(inherited_vtc);
                        let grp_ec = group.defaults.edgecolor.as_deref().or(inherited_ec);
                        let grp_etc = group.defaults.edgetextcolor.as_deref().or(inherited_etc);
                        update_objects(
                            &mut group.objects,
                            grp_vc,
                            grp_vtc,
                            grp_ec,
                            grp_etc,
                            explicit_v_colors,
                            explicit_v_textcolors,
                        );
                    }
                    _ => {}
                }
            }
        }

        update_objects(
            &mut self.canvas.objects,
            default_vc.as_deref(),
            default_vtc.as_deref(),
            default_ec.as_deref(),
            default_etc.as_deref(),
            &self.explicit_vertex_colors,
            &self.explicit_vertex_textcolors,
        );
        update_objects(
            &mut self.canvas.root_vertices,
            default_vc.as_deref(),
            default_vtc.as_deref(),
            default_ec.as_deref(),
            default_etc.as_deref(),
            &self.explicit_vertex_colors,
            &self.explicit_vertex_textcolors,
        );
    }

    fn active_defaults_mut(&mut self) -> &mut AllowedDefaults {
        if let Some(grp) = self.group_stack.last_mut() {
            &mut grp.defaults
        } else {
            &mut self.canvas.defaults
        }
    }

    fn find_default_vertexcolor(&self) -> Option<String> {
        for grp in self.group_stack.iter().rev() {
            if let Some(ref c) = grp.defaults.vertexcolor {
                return Some(c.clone());
            }
        }
        self.canvas.defaults.vertexcolor.clone()
    }

    fn find_default_vertextextcolor(&self) -> Option<String> {
        for grp in self.group_stack.iter().rev() {
            if let Some(ref c) = grp.defaults.vertextextcolor {
                return Some(c.clone());
            }
        }
        self.canvas.defaults.vertextextcolor.clone()
    }

    fn find_default_edgecolor(&self) -> Option<String> {
        for grp in self.group_stack.iter().rev() {
            if let Some(ref c) = grp.defaults.edgecolor {
                return Some(c.clone());
            }
        }
        self.canvas.defaults.edgecolor.clone()
    }

    fn find_default_edgetextcolor(&self) -> Option<String> {
        for grp in self.group_stack.iter().rev() {
            if let Some(ref c) = grp.defaults.edgetextcolor {
                return Some(c.clone());
            }
        }
        self.canvas.defaults.edgetextcolor.clone()
    }

    fn find_default_groupcolor(&self) -> Option<String> {
        for grp in self.group_stack.iter().rev() {
            if let Some(ref c) = grp.defaults.groupcolor {
                return Some(c.clone());
            }
        }
        self.canvas.defaults.groupcolor.clone()
    }

    fn destructure_label(&self, raw: &str) -> DestructuredLabel {
        let trimmed = raw.trim().trim_start_matches(';').trim();
        let mut text = trimmed.to_string();

        // 1. Destructure all variables in the label
        for (k, v) in &self.context.variables {
            let pat = format!("$({})", k);
            text = text.replace(&pat, v);
        }

        // 2. Strip quotes: label = label.trim().replace(/"/gi, '')
        text = text.replace('"', "").trim().to_string();

        let mut textcolor = None;
        let mut url = None;

        // 3. Take out COLOR if present: ^(#[A-Fa-f0-9]{6})(.*)$
        if text.starts_with('#') && text.len() >= 7 {
            let hex = &text[1..7];
            if hex.chars().all(|c| c.is_ascii_hexdigit()) {
                textcolor = Some(text[..7].to_string());
                text = text[7..].trim().to_string();
            }
        }

        // 4. Extract URL if present: ^(.*)\[([^\]]+)\](.*)$
        if let Some(start) = text.rfind('[') {
            if let Some(end) = text[start..].find(']') {
                let full_end = start + end;
                let u = text[start + 1..full_end].trim();
                if !u.is_empty() && (u.contains("://") || u.starts_with('/') || u.contains('.')) {
                    url = Some(u.to_string());
                    let before = &text[..start];
                    let after = &text[full_end + 1..];
                    text = format!("{}{}", before, after).trim().to_string();
                }
            }
        }

        let final_label = if text.is_empty() {
            None
        } else {
            Some(text)
        };

        DestructuredLabel {
            label: final_label,
            textcolor,
            url,
        }
    }

    fn push_object(&mut self, obj: GraphObject) {
        if let Some(grp) = self.group_stack.last_mut() {
            grp.objects.push(obj);
        } else {
            self.canvas.objects.push(obj);
        }
    }

    fn push_root_vertex(&mut self, obj: GraphObject) {
        if let Some(grp) = self.group_stack.last_mut() {
            grp.root_vertices.push(obj);
        } else {
            self.canvas.root_vertices.push(obj);
        }
    }

    fn maybe_remove_from_root_vertices(&mut self, name: &str) {
        if self.noedges.contains(name) {
            if let Some(grp) = self.group_stack.last_mut() {
                grp.root_vertices.retain(|obj| match obj {
                    GraphObject::VertexRef { vertex } => vertex.name != name,
                    GraphObject::Vertex(v) => v.name != name,
                    GraphObject::Reference(r) => r.name != name,
                    _ => true,
                });
            } else {
                self.canvas.root_vertices.retain(|obj| match obj {
                    GraphObject::VertexRef { vertex } => vertex.name != name,
                    GraphObject::Vertex(v) => v.name != name,
                    GraphObject::Reference(r) => r.name != name,
                    _ => true,
                });
            }
        }
    }

    fn object_exists_recursive(list: &[GraphObject], name: &str) -> bool {
        for obj in list {
            match obj {
                GraphObject::VertexRef { vertex } if vertex.name == name => return true,
                GraphObject::Vertex(v) if v.name == name => return true,
                GraphObject::Reference(r) if r.name == name => return true,
                GraphObject::Group(g) => {
                    if g.name == name || Self::object_exists_recursive(&g.objects, name) {
                        return true;
                    }
                }
                _ => {}
            }
        }
        false
    }

    fn object_exists(&self, name: &str) -> bool {
        for grp in self.group_stack.iter().rev() {
            if grp.name == name || Self::object_exists_recursive(&grp.objects, name) {
                return true;
            }
        }
        Self::object_exists_recursive(&self.canvas.objects, name)
    }

    fn is_group(&self, name: &str) -> bool {
        fn check(list: &[GraphObject], name: &str) -> bool {
            for obj in list {
                if let GraphObject::Group(g) = obj {
                    if g.name == name || check(&g.objects, name) {
                        return true;
                    }
                }
            }
            false
        }
        for grp in self.group_stack.iter().rev() {
            if grp.name == name || check(&grp.objects, name) {
                return true;
            }
        }
        check(&self.canvas.objects, name)
    }

    fn set_vertex_label(&mut self, name: &str, label: &str) {
        let dest = self.destructure_label(label);
        if dest.textcolor.is_some() {
            self.explicit_vertex_textcolors.insert(name.to_string());
        }
        fn set_in_list(list: &mut [GraphObject], name: &str, dest: &DestructuredLabel) -> bool {
            for obj in list {
                match obj {
                    GraphObject::VertexRef { vertex } if vertex.name == name => {
                        vertex.label = dest.label.clone();
                        if dest.textcolor.is_some() {
                            vertex.textcolor = dest.textcolor.clone();
                        }
                        if dest.url.is_some() {
                            vertex.url = dest.url.clone();
                        }
                        return true;
                    }
                    GraphObject::Vertex(v) if v.name == name => {
                        v.label = dest.label.clone();
                        if dest.textcolor.is_some() {
                            v.textcolor = dest.textcolor.clone();
                        }
                        if dest.url.is_some() {
                            v.url = dest.url.clone();
                        }
                        return true;
                    }
                    GraphObject::Group(g) => {
                        if set_in_list(&mut g.objects, name, dest) {
                            return true;
                        }
                    }
                    _ => {}
                }
            }
            false
        }

        for grp in self.group_stack.iter_mut().rev() {
            set_in_list(&mut grp.root_vertices, name, &dest);
            if set_in_list(&mut grp.objects, name, &dest) {
                return;
            }
        }
        set_in_list(&mut self.canvas.root_vertices, name, &dest);
        set_in_list(&mut self.canvas.objects, name, &dest);
    }

    pub fn get_active_scope_prefix(&self) -> String {
        let mut prefix = String::new();
        for grp in &self.group_stack {
            if grp.is_scoped {
                prefix.push_str(&grp.name);
                prefix.push('!');
            }
        }
        prefix
    }

    fn record_vertex_seen(&mut self, name: &str) {
        if let Some(endif_name) = self.pending_endif_group.take() {
            self.set_group_conditional_exit_edge(&endif_name, name);
        }
        self.last_seen_vertex = Some(name.to_string());
    }

    fn set_group_conditional_exit_edge(&mut self, group_name: &str, exit_node: &str) {
        fn set_in_objects(objects: &mut [GraphObject], group_name: &str, exit_node: &str) -> bool {
            for obj in objects {
                if let GraphObject::Group(grp) = obj {
                    if grp.name == group_name {
                        grp.conditional_exit_edge = Some(exit_node.to_string());
                        return true;
                    }
                    if set_in_objects(&mut grp.objects, group_name, exit_node) {
                        return true;
                    }
                }
            }
            false
        }

        for grp in self.group_stack.iter_mut().rev() {
            if grp.name == group_name {
                grp.conditional_exit_edge = Some(exit_node.to_string());
                return;
            }
            if set_in_objects(&mut grp.objects, group_name, exit_node) {
                return;
            }
        }
        set_in_objects(&mut self.canvas.objects, group_name, exit_node);
    }

    fn ensure_vertex_exists(&mut self, name: &str) {
        if !self.object_exists(name) {
            self.noedges.insert(name.to_string());
            let mut vr = VertexRef::new(name);
            vr.shape = self.auto_shape.clone();
            vr.color = self.find_default_vertexcolor();
            vr.textcolor = self.find_default_vertextextcolor();
            vr.autoedge = self.auto_edge;
            self.push_object(GraphObject::VertexRef {
                vertex: vr.clone(),
            });
            self.push_root_vertex(GraphObject::VertexRef {
                vertex: vr,
            });
        } else {
            let def_color = self.find_default_vertexcolor();
            let def_textcolor = self.find_default_vertextextcolor();
            if let Some(grp) = self.group_stack.last_mut() {
                let already = grp.objects.iter().any(|obj| match obj {
                    GraphObject::VertexRef { vertex } => vertex.name == name,
                    GraphObject::Vertex(v) => v.name == name,
                    GraphObject::Reference(r) => r.name == name,
                    _ => false,
                });
                if !already {
                    if grp.is_inner_graph {
                        let mut vr = VertexRef::new(name);
                        vr.shape = self.auto_shape.clone();
                        vr.color = def_color;
                        vr.textcolor = def_textcolor;
                        vr.autoedge = self.auto_edge;
                        grp.objects.push(GraphObject::VertexRef {
                            vertex: vr.clone(),
                        });
                        grp.root_vertices.push(GraphObject::VertexRef {
                            vertex: vr,
                        });
                    } else {
                        let r = GraphReference::new(name);
                        grp.objects.push(GraphObject::Reference(r.clone()));
                        grp.root_vertices.push(GraphObject::Reference(r));
                    }
                }
            }
        }
    }

    fn process_statement(&mut self, mut pairs: Pairs<Rule>) -> Result<(), String> {
        let Some(pair) = pairs.next() else { return Ok(()) };

        match pair.as_rule() {
            Rule::landscape => {
                self.canvas.direction = Some("landscape".to_string());
            }
            Rule::portrait => {
                self.canvas.direction = Some("portrait".to_string());
            }
            Rule::visualizer => {
                if let Some(p) = pair.into_inner().find(|p| p.as_rule() == Rule::NAME) {
                    let viz = p.as_str().trim().to_lowercase();
                    if let Some(grp) = self.group_stack.last_mut() {
                        grp.visualizer = Some(viz);
                    } else {
                        self.canvas.visualizer = Some(viz);
                    }
                }
            }
            Rule::debug_stmt => {
                let raw = pair.as_str();
                let val = raw.strip_prefix("debug").or_else(|| raw.strip_prefix("DEBUG"))
                    .unwrap_or(raw)
                    .trim_matches(|c: char| c.is_whitespace() || c == ':' || c == '=' || c == ';')
                    .trim();
                let dbg_val = if val.is_empty() { "true".to_string() } else { val.to_string() };
                if let Some(grp) = self.group_stack.last_mut() {
                    grp.debug = Some(dbg_val.clone());
                }
                self.canvas.debug = Some(dbg_val);
            }
            Rule::start => {
                if let Some(p) = pair.into_inner().find(|p| p.as_rule() == Rule::NAME) {
                    self.canvas.start = Some(p.as_str().trim().to_string());
                }
            }
            Rule::shape_decl => {
                if let Some(p) = pair.into_inner().find(|p| p.as_rule() == Rule::shape_or_variable) {
                    let s = p.as_str().trim();
                    let shape = if s.starts_with("$(") {
                        self.handle_variable(s).to_lowercase()
                    } else {
                        s.to_lowercase()
                    };
                    self.canvas.shape = Some(shape);
                }
            }
            Rule::vertex_color => {
                let color = self.extract_color_or_var(pair)?;
                self.active_defaults_mut().vertexcolor = Some(color);
            }
            Rule::vertex_text_color => {
                let color = self.extract_color_or_var(pair)?;
                self.active_defaults_mut().vertextextcolor = Some(color);
            }
            Rule::edge_color => {
                let color = self.extract_color_or_var(pair)?;
                self.active_defaults_mut().edgecolor = Some(color);
            }
            Rule::edge_text_color => {
                let color = self.extract_color_or_var(pair)?;
                self.active_defaults_mut().edgetextcolor = Some(color);
            }
            Rule::group_color => {
                let color = self.extract_color_or_var(pair)?;
                self.active_defaults_mut().groupcolor = Some(color);
            }
            Rule::equal => {
                let mut new_equal = Vec::new();
                for item in pair.into_inner() {
                    let names = self.collect_vertex_names(item);
                    for name in names {
                        new_equal.push(GraphObject::VertexRef {
                            vertex: VertexRef::new(name),
                        });
                    }
                }
                if let Some(grp) = self.group_stack.last_mut() {
                    grp.equal = new_equal;
                } else {
                    self.canvas.equal = new_equal;
                }
            }
            Rule::theme_block => {
                self.has_inline_theme = true;
                let mut theme = self.canvas.theme.take().unwrap_or_default();
                for entry in pair.into_inner() {
                    if entry.as_rule() == Rule::theme_entry {
                        let mut key = String::new();
                        let mut val = String::new();
                        for p in entry.into_inner() {
                            match p.as_rule() {
                                Rule::theme_key => key = p.as_str().trim().to_string(),
                                Rule::theme_value => {
                                    let raw = p.as_str().trim();
                                    let unquoted = if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
                                        &raw[1..raw.len() - 1]
                                    } else {
                                        raw
                                    };
                                    let mut resolved = unquoted.to_string();
                                    for (k, v) in &self.context.variables {
                                        let pat = format!("$({})", k);
                                        resolved = resolved.replace(&pat, v);
                                    }
                                    val = resolved.trim().to_string();
                                }
                                _ => {}
                            }
                        }
                        if !key.is_empty() {
                            theme.set(&key, val);
                        }
                    }
                }
                if let Some(vc) = theme.get("vertexcolor") {
                    self.canvas.defaults.vertexcolor = Some(vc.to_string());
                }
                if let Some(vtc) = theme.get("vertextextcolor") {
                    self.canvas.defaults.vertextextcolor = Some(vtc.to_string());
                }
                if let Some(ec) = theme.get("edgecolor") {
                    self.canvas.defaults.edgecolor = Some(ec.to_string());
                }
                if let Some(etc) = theme.get("edgetextcolor") {
                    self.canvas.defaults.edgetextcolor = Some(etc.to_string());
                }
                if let Some(gc) = theme.get("groupcolor") {
                    self.canvas.defaults.groupcolor = Some(gc.to_string());
                }
                self.canvas.theme = Some(theme);
            }
            Rule::auto_block | Rule::auto_stmt => {
                fn apply_auto_entry(
                    builder: &mut AstBuilder,
                    section: Option<&str>,
                    entry: pest::iterators::Pair<Rule>,
                ) {
                    let mut keys: Vec<String> = Vec::new();
                    let mut val = String::new();
                    for p in entry.into_inner() {
                        match p.as_rule() {
                            Rule::auto_key => keys.push(p.as_str().trim().to_string()),
                            Rule::auto_value => {
                                let raw = p.as_str().trim();
                                let unquoted = if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
                                    &raw[1..raw.len() - 1]
                                } else {
                                    raw
                                };
                                let mut resolved = unquoted.to_string();
                                for (k, v) in &builder.context.variables {
                                    let pat = format!("$({})", k);
                                    resolved = resolved.replace(&pat, v);
                                }
                                val = resolved.trim().to_string();
                            }
                            _ => {}
                        }
                    }
                    if keys.is_empty() {
                        return;
                    }
                    let (eff_sec, eff_key) = if keys.len() >= 2 {
                        (keys[0].as_str(), keys[1].as_str())
                    } else {
                        (section.unwrap_or(""), keys[0].as_str())
                    };
                    let norm_sec = eff_sec.to_ascii_lowercase();
                    let norm_key = eff_key.to_ascii_lowercase().replace(['-', '_'], "");
                    let is_reset = val.eq_ignore_ascii_case("none") || val.eq_ignore_ascii_case("default");
                    match (norm_sec.as_str(), norm_key.as_str()) {
                        ("node" | "", "shape") => {
                            if is_reset {
                                builder.auto_shape = None;
                            } else {
                                let raw_shape = val.strip_prefix("__custom_shape__").unwrap_or(&val).trim();
                                let sh = if builder.canvas.type_registry.has_shape(raw_shape) {
                                    raw_shape.to_string()
                                } else {
                                    raw_shape.to_ascii_lowercase()
                                };
                                builder.auto_shape = Some(sh.clone());
                                if builder.canvas.shape.is_none() {
                                    builder.canvas.shape = Some(sh);
                                }
                            }
                        }
                        ("edge", "connect" | "auto") | ("", "edge" | "connect") => {
                            match val.to_ascii_lowercase().as_str() {
                                "on" | "true" | "yes" | "1" => {
                                    builder.auto_edge = Some(true);
                                }
                                "off" | "false" | "no" | "0" => {
                                    builder.auto_edge = Some(false);
                                    builder.last_auto_edge_vertex = None;
                                }
                                _ => {}
                            }
                        }
                        _ => {
                            // Forward-compatible: ignore unknown sections/keys cleanly
                        }
                    }
                }

                fn walk_auto_items(
                    builder: &mut AstBuilder,
                    section: Option<&str>,
                    items: pest::iterators::Pairs<Rule>,
                ) {
                    for item in items {
                        match item.as_rule() {
                            Rule::auto_item => walk_auto_items(builder, section, item.into_inner()),
                            Rule::auto_subblock => {
                                let mut inner = item.into_inner();
                                if let Some(sec_pair) = inner.next() {
                                    let sec_name = sec_pair.as_str().trim().to_string();
                                    walk_auto_items(builder, Some(&sec_name), inner);
                                }
                            }
                            Rule::auto_entry => apply_auto_entry(builder, section, item),
                            _ => {}
                        }
                    }
                }

                if pair.as_rule() == Rule::auto_stmt {
                    apply_auto_entry(self, None, pair);
                } else {
                    walk_auto_items(self, None, pair.into_inner());
                }
            }
            Rule::layout_block => {
                let in_group = !self.group_stack.is_empty();
                let mut layout = if let Some(grp) = self.group_stack.last_mut() {
                    grp.layout.take().unwrap_or_default()
                } else {
                    self.canvas.layout.take().unwrap_or_default()
                };

                let parse_targets = |list_pair: Pair<Rule>| -> Vec<String> {
                    list_pair
                        .into_inner()
                        .filter(|p| p.as_rule() == Rule::layout_target)
                        .map(|p| p.as_str().trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                };

                for entry in pair.into_inner() {
                    match entry.as_rule() {
                        Rule::layout_order_constraint => {
                            let mut lists: Vec<Vec<String>> = Vec::new();
                            let mut ops: Vec<OrderRelation> = Vec::new();
                            for p in entry.into_inner() {
                                match p.as_rule() {
                                    Rule::layout_target_list => lists.push(parse_targets(p)),
                                    Rule::layout_order_op => {
                                        let rel = match p.as_str().trim().to_lowercase().as_str() {
                                            "after" => OrderRelation::After,
                                            _ => OrderRelation::Before,
                                        };
                                        ops.push(rel);
                                    }
                                    _ => {}
                                }
                            }
                            // Normalize chains like `a before b before c` into pairwise order constraints
                            for (i, rel) in ops.into_iter().enumerate() {
                                if let (Some(lhs), Some(rhs)) = (lists.get(i), lists.get(i + 1)) {
                                    if !lhs.is_empty() && !rhs.is_empty() {
                                        layout.constraints.push(LayoutConstraint::Order {
                                            lhs: lhs.clone(),
                                            relation: rel,
                                            rhs: rhs.clone(),
                                        });
                                    }
                                }
                            }
                        }
                        Rule::layout_prefix_constraint => {
                            let mut kw = String::new();
                            let mut targets: Vec<String> = Vec::new();
                            for p in entry.into_inner() {
                                match p.as_rule() {
                                    Rule::layout_prefix_kw => {
                                        kw = p.as_str().trim().to_lowercase();
                                    }
                                    Rule::layout_target_list => {
                                        targets = parse_targets(p);
                                    }
                                    _ => {}
                                }
                            }
                            if !targets.is_empty() {
                                let constraint = match kw.as_str() {
                                    "first" => Some(LayoutConstraint::First { targets }),
                                    "last" => Some(LayoutConstraint::Last { targets }),
                                    "align" => Some(LayoutConstraint::Align { targets }),
                                    "adjacent" => Some(LayoutConstraint::Adjacent { targets }),
                                    "together" => Some(LayoutConstraint::Together { targets }),
                                    "north" | "top" => Some(LayoutConstraint::Wall {
                                        wall: CompassWall::North,
                                        targets,
                                    }),
                                    "south" | "bottom" => Some(LayoutConstraint::Wall {
                                        wall: CompassWall::South,
                                        targets,
                                    }),
                                    "east" | "right" => Some(LayoutConstraint::Wall {
                                        wall: CompassWall::East,
                                        targets,
                                    }),
                                    "west" | "left" => Some(LayoutConstraint::Wall {
                                        wall: CompassWall::West,
                                        targets,
                                    }),
                                    _ => None,
                                };
                                if let Some(c) = constraint {
                                    layout.constraints.push(c);
                                }
                            }
                        }
                        Rule::layout_entry => {
                            let mut key = String::new();
                            let mut val = String::new();
                            for p in entry.into_inner() {
                                match p.as_rule() {
                                    Rule::layout_key => key = p.as_str().trim().to_string(),
                                    Rule::layout_value => {
                                        let raw = p.as_str().trim();
                                        let unquoted = if raw.starts_with('"')
                                            && raw.ends_with('"')
                                            && raw.len() >= 2
                                        {
                                            &raw[1..raw.len() - 1]
                                        } else {
                                            raw
                                        };
                                        let mut resolved = unquoted.to_string();
                                        for (k, v) in &self.context.variables {
                                            let pat = format!("$({})", k);
                                            resolved = resolved.replace(&pat, v);
                                        }
                                        val = resolved.trim().to_string();
                                    }
                                    _ => {}
                                }
                            }
                            if !key.is_empty() {
                                layout.set(&key, val);
                            }
                        }
                        _ => {}
                    }
                }

                if in_group {
                    if let Some(grp) = self.group_stack.last_mut() {
                        if let Some(eng) = layout.get("engine") {
                            grp.visualizer = Some(eng.to_string());
                        }
                        if let Some(dbg) = layout.get("debug") {
                            grp.debug = Some(dbg.to_string());
                        }
                        grp.layout = Some(layout);
                    }
                } else {
                    if let Some(dir) = layout.get("direction") {
                        self.canvas.direction = Some(dir.to_string());
                    }
                    if let Some(eng) = layout.get("engine") {
                        self.canvas.visualizer = Some(eng.to_string());
                    }
                    if let Some(dbg) = layout.get("debug") {
                        self.canvas.debug = Some(dbg.to_string());
                    }
                    self.canvas.layout = Some(layout);
                }
            }
            Rule::include_stmt => {
                for p in pair.into_inner() {
                    if p.as_rule() == Rule::include_target {
                        self.handle_include(p.as_str())?;
                    }
                }
            }
            Rule::include_block => {
                for p in pair.into_inner() {
                    if p.as_rule() == Rule::include_target {
                        self.handle_include(p.as_str())?;
                    }
                }
            }
            Rule::data_block => {
                self.process_data_block(pair)?;
            }
            Rule::define_operator_block => {
                // Pre-scanned in Pass 1
            }
            Rule::define_block => {
                self.process_define_block(pair)?;
            }
            Rule::VARIABLE => {
                self.handle_variable(pair.as_str());
            }
            Rule::event_chain => {
                self.last_auto_edge_vertex = None;
                self.handle_event_chain(pair)?;
            }
            Rule::vertex_target | Rule::list_item => {
                let mut is_inner = false;
                for p in pair.clone().into_inner() {
                    if p.as_rule() == Rule::inner_graph {
                        self.process_inner_graph(p)?;
                        is_inner = true;
                        break;
                    }
                }
                if !is_inner {
                    let targets = self.collect_vertex_targets(pair);
                    for pv in targets {
                        self.ensure_vertex_exists(&pv.name);
                        self.update_vertex_attrs(&pv);
                        self.record_vertex_seen(&pv.name);
                        if self.auto_edge == Some(true) {
                            if let Some(prev) = self.last_auto_edge_vertex.clone() {
                                if prev != pv.name {
                                    let mut edge = EdgeRef::new(">", &prev, &pv.name);
                                    edge.color = self.find_default_edgecolor();
                                    edge.textcolor = self.find_default_edgetextcolor();
                                    self.noedges.remove(&prev);
                                    self.noedges.remove(&pv.name);
                                    self.push_object(GraphObject::Edge { edge });
                                }
                            }
                            self.last_auto_edge_vertex = Some(pv.name.clone());
                        }
                    }
                }
            }
            Rule::while_stmt | Rule::do_stmt => {
                let id = self.context.group_ids.unwrap_or(1);
                self.context.group_ids = Some(id + 1);
                let label = pair.as_str().trim();
                let mut group = GraphGroup::new(&id.to_string());
                group.pseudo_type = "GraphLoop".to_string();
                if !label.is_empty() {
                    group.label = Some(label.to_string());
                }
                self.group_stack.push(group);
            }
            Rule::endwhile_stmt | Rule::until_stmt => {
                if let Some(mut group) = self.group_stack.pop() {
                    if pair.as_rule() == Rule::until_stmt {
                        let label = pair.as_str().trim();
                        if !label.is_empty() {
                            group.label = Some(label.to_string());
                        }
                    }
                    if let Some(parent) = self.group_stack.last_mut() {
                        parent.objects.push(GraphObject::Group(Box::new(group)));
                    } else {
                        self.canvas.objects.push(GraphObject::Group(Box::new(group)));
                    }
                }
            }
            Rule::if_stmt => {
                let id = self.context.group_ids.unwrap_or(1);
                self.context.group_ids = Some(id + 1);
                let label = pair.as_str().trim().trim_start_matches("if").trim_end_matches("then").trim();
                let mut group = GraphGroup::new(&id.to_string());
                group.pseudo_type = "GraphConditional".to_string();
                group.conditional = Some("if".to_string());
                group.conditional_entry_edge = self.last_seen_vertex.clone();
                group.label = Some(label.to_string());
                let exit_id = self.context.container_exit.unwrap_or(1);
                group.exitvertex = Some(exit_id);
                self.context.container_exit = Some(exit_id + 1);
                self.group_stack.push(group);
            }
            Rule::elseif_stmt | Rule::else_stmt => {
                // Exit previous conditional branch, enter new one
                if let Some(prev) = self.group_stack.pop() {
                    if let Some(parent) = self.group_stack.last_mut() {
                        parent.objects.push(GraphObject::Group(Box::new(prev)));
                    } else {
                        self.canvas.objects.push(GraphObject::Group(Box::new(prev)));
                    }
                }
                let id = self.context.group_ids.unwrap_or(1);
                self.context.group_ids = Some(id + 1);
                let is_elseif = pair.as_rule() == Rule::elseif_stmt;
                let c_type = if is_elseif { "elseif" } else { "else" };
                let mut group = GraphGroup::new(&id.to_string());
                group.pseudo_type = "GraphConditional".to_string();
                group.conditional = Some(c_type.to_string());
                if is_elseif {
                    let label = pair.as_str().trim().trim_start_matches("else").trim().trim_start_matches("if").trim().trim_end_matches("then").trim();
                    group.label = Some(label.to_string());
                } else {
                    group.label = Some("else".to_string());
                }
                let exit_id = self.context.container_exit.unwrap_or(1);
                group.exitvertex = Some(exit_id);
                self.context.container_exit = Some(exit_id + 1);
                self.group_stack.push(group);
            }
            Rule::endif_stmt => {
                if let Some(group) = self.group_stack.pop() {
                    if let Some(parent) = self.group_stack.last_mut() {
                        parent.objects.push(GraphObject::Group(Box::new(group)));
                    } else {
                        self.canvas.objects.push(GraphObject::Group(Box::new(group)));
                    }
                }
                let id = self.context.group_ids.unwrap_or(1);
                self.context.group_ids = Some(id + 1);
                let mut endif_group = GraphGroup::new(&id.to_string());
                endif_group.pseudo_type = "GraphConditional".to_string();
                endif_group.conditional = Some("endif".to_string());
                endif_group.label = Some("endif".to_string());
                let exit_id = self.context.container_exit.unwrap_or(1);
                endif_group.exitvertex = Some(exit_id);
                self.context.container_exit = Some(exit_id + 1);
                let endif_name = endif_group.name.clone();
                self.pending_endif_group = Some(endif_name);
                if let Some(parent) = self.group_stack.last_mut() {
                    parent.objects.push(GraphObject::Group(Box::new(endif_group)));
                } else {
                    self.canvas.objects.push(GraphObject::Group(Box::new(endif_group)));
                }
            }
            Rule::group_start => {
                self.last_auto_edge_vertex = None;
                let mut name = None;
                let mut raw_label = None;
                let mut color = None;
                let mut is_scoped = pair.as_str().contains('!');

                for p in pair.into_inner() {
                    match p.as_rule() {
                        Rule::NAME => {
                            let raw = p.as_str().trim();
                            if raw.starts_with('!') {
                                is_scoped = true;
                                name = Some(raw.trim_start_matches('!').to_string());
                            } else {
                                name = Some(raw.to_string());
                            }
                        }
                        Rule::NODE_BRACKET_LABEL => {
                            raw_label = Some(extract_bracket_label_text(p.as_str()));
                        }
                        Rule::LABEL => {
                            raw_label = Some(p.as_str().to_string());
                        }
                        Rule::color_or_variable => {
                            color = Some(self.extract_color_or_var(p)?);
                        }
                        _ => {}
                    }
                }

                let group_name = name.clone().unwrap_or_else(|| {
                    let id = self.context.group_ids.unwrap_or(1);
                    self.context.group_ids = Some(id + 1);
                    id.to_string()
                });

                let mut group = GraphGroup::new(&group_name);
                group.is_scoped = is_scoped;
                if let Some(lbl) = raw_label {
                    let dest = self.destructure_label(&lbl);
                    group.label = dest.label;
                    if dest.textcolor.is_some() {
                        group.textcolor = dest.textcolor;
                    }
                } else if is_scoped {
                    group.label = Some(group_name.clone());
                }
                group.color = color.or_else(|| self.find_default_groupcolor());
                let exit_id = self.context.container_exit.unwrap_or(1);
                group.exitvertex = Some(exit_id);
                self.context.container_exit = Some(exit_id + 1);

                self.group_stack.push(group);
            }
            Rule::group_end => {
                self.last_auto_edge_vertex = None;
                if let Some(group) = self.group_stack.pop() {
                    let target_list = if let Some(parent) = self.group_stack.last_mut() {
                        &mut parent.objects
                    } else {
                        &mut self.canvas.objects
                    };

                    // If a forward-declared vertex placeholder exists with the same name, remove it now that the group is defined
                    target_list.retain(|obj| match obj {
                        GraphObject::Vertex(v) => v.name != group.name,
                        _ => true,
                    });

                    let existing_pos = target_list.iter().position(|obj| match obj {
                        GraphObject::Group(g) => !g.is_inner_graph && g.name == group.name,
                        _ => false,
                    });

                    if let Some(pos) = existing_pos {
                        if let GraphObject::Group(ref mut existing) = target_list[pos] {
                            if group.visualizer.is_some() {
                                existing.visualizer = group.visualizer;
                            }
                            if group.label.is_some() {
                                existing.label = group.label;
                            }
                            existing.objects.extend(group.objects);
                            existing.root_vertices.extend(group.root_vertices);
                            existing.chain_terminals.extend(group.chain_terminals);
                        }
                    } else {
                        target_list.push(GraphObject::Group(Box::new(group)));
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn process_define_block(&mut self, pair: Pair<Rule>) -> Result<(), String> {
        self.process_define_block_inner(pair, true)
    }

    fn process_define_block_inner(
        &mut self,
        pair: Pair<Rule>,
        allow_default_lib: bool,
    ) -> Result<(), String> {
        let mut name = String::new();
        let mut width = None;
        let mut height = None;
        let mut svg_layers: Vec<String> = Vec::new();
        let mut primitives = Vec::new();
        let mut substitute: Option<ShapeSubstitute> = None;
        let mut bounds: Option<ShapeRect> = None;
        let mut textbox: Option<ShapeRect> = None;
        let mut ports: HashMap<String, ShapePoint> = HashMap::new();
        let mut rotate: Option<f64> = None;
        let mut imported_specs: Vec<(String, f64, f64, f64)> = Vec::new();

        for p in pair.into_inner() {
            match p.as_rule() {
                Rule::define_name => {
                    name = p.as_str().trim().to_string();
                }
                Rule::define_params => {
                    for param in p.into_inner() {
                        if param.as_rule() == Rule::define_param {
                            let mut key = String::new();
                            let mut val = String::new();
                            for kv in param.into_inner() {
                                match kv.as_rule() {
                                    Rule::define_param_key => key = kv.as_str().trim().to_lowercase(),
                                    Rule::define_param_val => val = kv.as_str().trim().to_string(),
                                    _ => {}
                                }
                            }
                            if let Ok(num) = val.parse::<f64>() {
                                match key.as_str() {
                                    "w" | "width" => width = Some(num),
                                    "h" | "height" => height = Some(num),
                                    _ => {}
                                }
                            }
                        }
                    }
                }
                Rule::define_statement => {
                    for inner in p.into_inner() {
                        match inner.as_rule() {
                            Rule::define_import_stmt => {
                                let mut imp_name = String::new();
                                let mut dx = 0.0;
                                let mut dy = 0.0;
                                let mut rot = 0.0;
                                for part in inner.into_inner() {
                                    match part.as_rule() {
                                        Rule::SHAPES | Rule::substitute_ident => {
                                            imp_name = part.as_str().trim().to_string();
                                        }
                                        Rule::geom_args => {
                                            let (tx, ty, tr) = parse_import_transform_args(part.as_str());
                                            dx = tx;
                                            dy = ty;
                                            rot = tr;
                                        }
                                        _ => {}
                                    }
                                }
                                if !imp_name.is_empty() {
                                    imported_specs.push((imp_name, dx, dy, rot));
                                }
                            }
                            Rule::define_bounds_stmt => {
                                if let Some(a) = inner.into_inner().find(|x| x.as_rule() == Rule::geom_args) {
                                    if let Some(rect) = parse_shape_rect_args(a.as_str()) {
                                        bounds = Some(rect);
                                    }
                                }
                            }
                            Rule::define_textbox_stmt => {
                                if let Some(a) = inner.into_inner().find(|x| x.as_rule() == Rule::geom_args) {
                                    if let Some(rect) = parse_shape_rect_args(a.as_str()) {
                                        textbox = Some(rect);
                                    }
                                }
                            }
                            Rule::define_rotate_stmt => {
                                if let Some(a) = inner.into_inner().find(|x| x.as_rule() == Rule::geom_args) {
                                    if let Some(deg) = parse_rotate_arg(a.as_str()) {
                                        rotate = Some(deg);
                                    }
                                }
                            }
                            Rule::define_port_stmt => {
                                for pe in inner.into_inner() {
                                    if pe.as_rule() == Rule::port_entry {
                                        let mut dir = String::new();
                                        let mut pt = None;
                                        for part in pe.into_inner() {
                                            match part.as_rule() {
                                                Rule::COMPASS_DIR | Rule::substitute_ident => {
                                                    dir = part.as_str().trim().to_ascii_lowercase();
                                                }
                                                Rule::geom_args => {
                                                    pt = parse_shape_point_args(part.as_str());
                                                }
                                                _ => {}
                                            }
                                        }
                                        if !dir.is_empty() {
                                            if let Some(p_val) = pt {
                                                ports.insert(dir, p_val);
                                            }
                                        }
                                    }
                                }
                            }
                            Rule::define_ports_block => {
                                for pe in inner.into_inner() {
                                    if pe.as_rule() == Rule::port_entry {
                                        let mut dir = String::new();
                                        let mut pt = None;
                                        for part in pe.into_inner() {
                                            match part.as_rule() {
                                                Rule::COMPASS_DIR | Rule::substitute_ident => {
                                                    dir = part.as_str().trim().to_ascii_lowercase();
                                                }
                                                Rule::geom_args => {
                                                    pt = parse_shape_point_args(part.as_str());
                                                }
                                                _ => {}
                                            }
                                        }
                                        if !dir.is_empty() {
                                            if let Some(p_val) = pt {
                                                ports.insert(dir, p_val);
                                            }
                                        }
                                    }
                                }
                            }
                            Rule::raw_svg => {
                                svg_layers.push(inner.as_str().trim().to_string());
                            }
                            Rule::geom_primitive => {
                                let mut kw = "";
                                let mut args = "";
                                for g in inner.into_inner() {
                                    match g.as_rule() {
                                        Rule::geom_kw => kw = g.as_str().trim(),
                                        Rule::geom_args => args = g.as_str().trim(),
                                        _ => {}
                                    }
                                }
                                primitives.push(parse_geom_primitive(kw, args));
                            }
                            Rule::substitute_block => {
                                let sub = substitute.get_or_insert_with(ShapeSubstitute::default);
                                for entry in inner.into_inner() {
                                    if entry.as_rule() == Rule::substitute_entry {
                                        for item in entry.into_inner() {
                                            match item.as_rule() {
                                                Rule::substitute_shape_entry => {
                                                    if let Some(sh) = item.into_inner().find(|x| {
                                                        matches!(x.as_rule(), Rule::SHAPES | Rule::substitute_ident)
                                                    }) {
                                                        sub.shape = Some(sh.as_str().trim().to_lowercase());
                                                    }
                                                }
                                                Rule::substitute_text_entry => {
                                                    if let Some(tv) = item.into_inner().find(|x| {
                                                        x.as_rule() == Rule::substitute_text_val
                                                    }) {
                                                        let raw = tv.as_str().trim();
                                                        let unquoted = if (raw.starts_with('"') && raw.ends_with('"'))
                                                            || (raw.starts_with('\'') && raw.ends_with('\''))
                                                        {
                                                            raw[1..raw.len().saturating_sub(1)]
                                                                .replace("\\\"", "\"")
                                                                .replace("\\'", "'")
                                                        } else {
                                                            raw.to_string()
                                                        };
                                                        sub.text = Some(unquoted);
                                                    }
                                                }
                                                Rule::substitute_theme_block => {
                                                    for te in item.into_inner() {
                                                        if te.as_rule() == Rule::substitute_theme_entry {
                                                            let mut k = String::new();
                                                            let mut v = String::new();
                                                            for part in te.into_inner() {
                                                                match part.as_rule() {
                                                                    Rule::substitute_theme_key => {
                                                                        k = part.as_str().trim().to_lowercase();
                                                                    }
                                                                    Rule::substitute_theme_val => {
                                                                        let raw = part.as_str().trim();
                                                                        v = self.handle_variable(raw);
                                                                    }
                                                                    _ => {}
                                                                }
                                                            }
                                                            if !v.is_empty() {
                                                                match k.as_str() {
                                                                    "color" | "fillcolor" | "vertex-color" | "vertexcolor" => {
                                                                        sub.color = Some(v);
                                                                    }
                                                                    "textcolor" | "text-color" | "fontcolor" => {
                                                                        sub.textcolor = Some(v);
                                                                    }
                                                                    "style" => {
                                                                        sub.style = Some(v.to_lowercase());
                                                                    }
                                                                    _ => {}
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                                _ => {}
                                            }
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }

        if !name.is_empty() {
            // Resolve any `import <shape>(x=..., y=..., rotate=...)` statements in order
            // (base layers first, local layers on top; last definition wins for bounds/textbox/rotate/ports)
            let mut imported_svg_layers: Vec<String> = Vec::new();
            let mut imported_primitives: Vec<GeometryPrimitive> = Vec::new();
            let mut merged_bounds: Option<ShapeRect> = None;
            let mut merged_textbox: Option<ShapeRect> = None;
            let mut merged_ports: HashMap<String, ShapePoint> = HashMap::new();
            let mut merged_rotate: Option<f64> = None;

            for (imp_name, dx, dy, imp_rot) in &imported_specs {
                if imp_name == &name {
                    continue; // ignore self-import
                }
                let imp_tpl = self
                    .canvas
                    .type_registry
                    .shapes
                    .get(imp_name)
                    .or_else(|| {
                        if allow_default_lib {
                            default_shape_library().get(imp_name)
                        } else {
                            None
                        }
                    })
                    .cloned();
                if let Some(tpl) = imp_tpl {
                    if width.is_none() {
                        width = tpl.width;
                    }
                    if height.is_none() {
                        height = tpl.height;
                    }
                    let imp_vb = tpl.viewbox_rect();
                    let imp_cx = imp_vb.x + imp_vb.width / 2.0;
                    let imp_cy = imp_vb.y + imp_vb.height / 2.0;
                    let total_rot = tpl.rotate.unwrap_or(0.0) + *imp_rot;

                    match tpl.body {
                        NodeShapeBody::Svg(s) => {
                            if dx.abs() > 1e-9 || dy.abs() > 1e-9 || total_rot.abs() > 1e-9 {
                                let (vb, inner) = extract_svg_viewbox_and_inner(&s);
                                let mut tf_parts = Vec::new();
                                if dx.abs() > 1e-9 || dy.abs() > 1e-9 {
                                    tf_parts.push(format!("translate({:.2}, {:.2})", dx, dy));
                                }
                                if total_rot.abs() > 1e-9 {
                                    tf_parts.push(format!(
                                        "rotate({:.2}, {:.2}, {:.2})",
                                        total_rot, imp_cx, imp_cy
                                    ));
                                }
                                let wrapped = if let Some(vb_str) = vb {
                                    format!(
                                        "<svg viewBox=\"{}\"><g transform=\"{}\">{}</g></svg>",
                                        vb_str,
                                        tf_parts.join(" "),
                                        inner
                                    )
                                } else {
                                    format!(
                                        "<svg><g transform=\"{}\">{}</g></svg>",
                                        tf_parts.join(" "),
                                        inner
                                    )
                                };
                                imported_svg_layers.push(wrapped);
                            } else {
                                imported_svg_layers.push(s);
                            }
                        }
                        NodeShapeBody::Primitives(ps) => imported_primitives.extend(ps),
                    }
                    if let Some(b) = tpl.bounds {
                        merged_bounds = Some(b);
                    }
                    if let Some(tb) = tpl.textbox {
                        merged_textbox = Some(tb);
                    }
                    if let Some(r) = tpl.rotate {
                        if dx.abs() < 1e-9 && dy.abs() < 1e-9 && imp_rot.abs() < 1e-9 {
                            merged_rotate = Some(r);
                        }
                    }
                    for (k, pt) in tpl.ports {
                        let (rx, ry) = NodeShapeTemplate::rotate_point_cw(
                            pt.x, pt.y, imp_cx, imp_cy, *imp_rot,
                        );
                        merged_ports.insert(
                            k,
                            ShapePoint {
                                x: rx + dx,
                                y: ry + dy,
                            },
                        );
                    }
                    if let Some(imp_sub) = tpl.substitute {
                        let sub = substitute.get_or_insert_with(ShapeSubstitute::default);
                        if sub.shape.is_none() {
                            sub.shape = imp_sub.shape;
                        }
                        if sub.text.is_none() {
                            sub.text = imp_sub.text;
                        }
                        if sub.color.is_none() {
                            sub.color = imp_sub.color;
                        }
                        if sub.textcolor.is_none() {
                            sub.textcolor = imp_sub.textcolor;
                        }
                        if sub.style.is_none() {
                            sub.style = imp_sub.style;
                        }
                    }
                }
            }

            // Local definitions override imported ones (last definition wins)
            if bounds.is_some() {
                merged_bounds = bounds;
            }
            if textbox.is_some() {
                merged_textbox = textbox;
            }
            if rotate.is_some() {
                merged_rotate = rotate;
            }
            for (k, pt) in ports {
                merged_ports.insert(k, pt);
            }

            // If `bounds` was specified without explicit header width/height, also reflect width/height
            if let Some(b) = merged_bounds {
                if width.is_none() {
                    width = Some(b.width);
                }
                if height.is_none() {
                    height = Some(b.height);
                }
            }

            imported_svg_layers.extend(svg_layers);
            imported_primitives.extend(primitives);

            let body = if !imported_svg_layers.is_empty() {
                if imported_svg_layers.len() == 1 {
                    NodeShapeBody::Svg(imported_svg_layers.into_iter().next().unwrap())
                } else {
                    NodeShapeBody::Svg(compose_svg_layers(&imported_svg_layers))
                }
            } else {
                NodeShapeBody::Primitives(imported_primitives)
            };

            let template = NodeShapeTemplate {
                name,
                width,
                height,
                body,
                substitute,
                bounds: merged_bounds,
                textbox: merged_textbox,
                ports: merged_ports,
                rotate: merged_rotate,
            };
            self.canvas.type_registry.insert_shape(template);
        }

        Ok(())
    }

    fn process_define_operator_block(&mut self, pair: Pair<Rule>) -> Result<(), String> {
        let mut symbol = String::new();
        let mut edge_type = None;
        let mut style = None;
        let mut color = None;
        let mut arrowhead = None;
        let mut action = None;

        for p in pair.into_inner() {
            match p.as_rule() {
                Rule::EVENT => {
                    symbol = p.as_str().trim().to_string();
                }
                Rule::operator_entry => {
                    for entry in p.into_inner() {
                        match entry.as_rule() {
                            Rule::op_type_entry => {
                                for inner in entry.into_inner() {
                                    if inner.as_rule() == Rule::op_type_kw {
                                        edge_type = Some(inner.as_str().trim().to_lowercase());
                                    }
                                }
                            }
                            Rule::op_style_entry => {
                                for inner in entry.into_inner() {
                                    if inner.as_rule() == Rule::op_style_kw {
                                        style = Some(inner.as_str().trim().to_lowercase());
                                    }
                                }
                            }
                            Rule::op_color_entry => {
                                for inner in entry.into_inner() {
                                    if inner.as_rule() == Rule::color_or_variable {
                                        if let Ok(c) = self.extract_color_or_var(inner) {
                                            color = Some(c);
                                        }
                                    }
                                }
                            }
                            Rule::arrowhead_entry => {
                                let mut ah_shape = String::new();
                                let mut ah_w = None;
                                let mut ah_h = None;
                                let mut ah_rot = None;
                                let mut ah_refx = None;
                                let mut ah_refy = None;
                                let mut ah_args = None;

                                for ah_part in entry.into_inner() {
                                    match ah_part.as_rule() {
                                        Rule::define_params => {
                                            for param in ah_part.into_inner() {
                                                if param.as_rule() == Rule::define_param {
                                                    let mut key = String::new();
                                                    let mut val = String::new();
                                                    for kv in param.into_inner() {
                                                        match kv.as_rule() {
                                                            Rule::define_param_key => key = kv.as_str().trim().to_lowercase(),
                                                            Rule::define_param_val => val = kv.as_str().trim().to_string(),
                                                            _ => {}
                                                        }
                                                    }
                                                    if let Ok(num) = val.parse::<f64>() {
                                                        match key.as_str() {
                                                            "w" | "width" => ah_w = Some(num),
                                                            "h" | "height" => ah_h = Some(num),
                                                            "rot" | "rotation" => ah_rot = Some(num),
                                                            "refx" | "ref_x" => ah_refx = Some(num),
                                                            "refy" | "ref_y" => ah_refy = Some(num),
                                                            _ => {}
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        Rule::SHAPES | Rule::custom_type | Rule::custom_shape => {
                                            let raw = ah_part.as_str().trim();
                                            ah_shape = raw.strip_prefix("__custom_shape__").unwrap_or(raw).to_string();
                                        }
                                        Rule::geom_args => {
                                            let s = ah_part.as_str().trim();
                                            if !s.is_empty() {
                                                ah_args = Some(s.to_string());
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                if !ah_shape.is_empty() {
                                    arrowhead = Some(crate::ast::ArrowheadSpec {
                                        shape: ah_shape,
                                        width: ah_w,
                                        height: ah_h,
                                        rotation: ah_rot,
                                        ref_x: ah_refx,
                                        ref_y: ah_refy,
                                        args: ah_args,
                                    });
                                }
                            }
                            Rule::op_action_entry => {
                                for inner in entry.into_inner() {
                                    if inner.as_rule() == Rule::op_action_val {
                                        action = Some(inner.as_str().trim().to_string());
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }

        if !symbol.is_empty() {
            let op_def = crate::ast::OperatorDefinition {
                symbol,
                edge_type,
                style,
                color,
                arrowhead,
                action,
            };
            self.canvas.type_registry.insert_operator(op_def);
        }

        Ok(())
    }

    fn extract_color_or_var(&mut self, pair: Pair<Rule>) -> Result<String, String> {
        let s = pair.as_str().trim();
        if s.starts_with("$(") {
            return Ok(self.handle_variable(s));
        }
        if s.starts_with('#') || s.eq_ignore_ascii_case("transparent") {
            return Ok(s.to_string());
        }
        for inner in pair.into_inner() {
            let is = inner.as_str().trim();
            if is.starts_with("$(") {
                return Ok(self.handle_variable(is));
            }
            if inner.as_rule() == Rule::COLOR || is.starts_with('#') {
                return Ok(is.to_string());
            }
            if inner.as_rule() == Rule::color_or_variable {
                return self.extract_color_or_var(inner);
            }
        }
        Ok(s.to_string())
    }

    fn handle_variable(&mut self, text: &str) -> String {
        let trimmed = text.trim();
        let inner = trimmed.trim_start_matches("$(").trim_end_matches(')');
        if let Some((k, v)) = inner.split_once(':') {
            self.context
                .variables
                .insert(k.trim().to_string(), v.trim().to_string());
            v.trim().to_string()
        } else if let Some(v) = self.context.variables.get(inner.trim()) {
            v.clone()
        } else {
            inner.trim().to_string()
        }
    }

    fn handle_include(&mut self, raw: &str) -> Result<(), String> {
        let trimmed = raw.trim();
        let target = if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
            trimmed[1..trimmed.len() - 1].to_string()
        } else {
            trimmed.to_string()
        };

        self.canvas.includes.push(target.clone());

        if self.included_files.contains(&target) {
            return Ok(());
        }
        self.included_files.insert(target.clone());

        // 1. Check logical files (from Web editor / user storage)
        if let Some(content) = self.logical_files.get(&target).cloned() {
            self.parse_and_process(&content)?;
            return Ok(());
        }
        let target_no_ext = target.trim_end_matches(".diag").trim_end_matches(".txt");
        if let Some(content) = self.logical_files.get(target_no_ext).cloned() {
            self.parse_and_process(&content)?;
            return Ok(());
        }

        // 2. Check virtual built-in themes, layouts & shape libraries
        if let Some(content) = builtin_include_content(target.as_str()) {
            self.parse_and_process(content)?;
            return Ok(());
        }

        // Try filesystem resolution if path exists
        let path_to_try = if let Some(ref base) = self.base_dir {
            base.join(&target)
        } else {
            std::path::PathBuf::from(&target)
        };

        if path_to_try.is_file() {
            let content = std::fs::read_to_string(&path_to_try)
                .map_err(|e| format!("Failed to read included file '{}': {}", target, e))?;
            self.parse_and_process(&content)?;
        }

        Ok(())
    }

    fn load_external_data_source(&self, target: &str) -> Option<String> {
        if let Some(content) = self.logical_files.get(target) {
            return Some(content.clone());
        }
        let path_to_try = if let Some(ref base) = self.base_dir {
            base.join(target)
        } else {
            std::path::PathBuf::from(target)
        };
        if path_to_try.is_file() {
            if let Ok(content) = std::fs::read_to_string(&path_to_try) {
                return Some(content);
            }
        }
        None
    }

    fn process_data_block(&mut self, pair: Pair<Rule>) -> Result<(), String> {
        let mut body_str = "";
        for p in pair.into_inner() {
            if p.as_rule() == Rule::data_body {
                body_str = p.as_str();
            }
        }
        let (directives, inline_payload) = crate::data::parse_data_block_body(body_str);
        let load_target = directives.iter().find_map(|d| match d {
            crate::data::DataDirective::Load(t) => Some(t.as_str()),
            _ => None,
        });
        let loaded_string = if inline_payload.is_none() {
            load_target.and_then(|t| self.load_external_data_source(t))
        } else {
            None
        };
        let loaded_pair = if let Some((fmt, ref payload)) = inline_payload {
            let ext = match fmt {
                crate::data::InlineFormat::Json => "inline.json",
                crate::data::InlineFormat::Csv => "inline.csv",
                crate::data::InlineFormat::Xml => "inline.xml",
            };
            Some((ext, payload.as_str()))
        } else {
            match (load_target, loaded_string.as_deref()) {
                (Some(t), Some(c)) => Some((t, c)),
                _ => None,
            }
        };
        let mutations = crate::data::evaluate_data_directives(&directives, loaded_pair);
        for m in mutations {
            match m {
                crate::data::DataMutation::SetNode {
                    name,
                    label,
                    weight,
                    color,
                } => {
                    self.ensure_vertex_exists(&name);
                    let pv = ParsedVertex {
                        name: name.clone(),
                        label,
                        weight,
                        color,
                        ..Default::default()
                    };
                    self.update_vertex_attrs(&pv);
                    self.record_vertex_seen(&name);
                }
                crate::data::DataMutation::SetEdge {
                    left,
                    right,
                    edge_type,
                    label,
                    weight,
                    color,
                } => {
                    self.ensure_vertex_exists(&left);
                    self.ensure_vertex_exists(&right);
                    self.record_vertex_seen(&left);
                    self.record_vertex_seen(&right);

                    // Update existing matching edge in-place if already declared in topology
                    let mut updated_existing = false;
                    for obj in &mut self.canvas.objects {
                        if let GraphObject::Edge { edge } = obj {
                            let same_dir = edge.left == left && edge.right == right;
                            let rev_match = edge_type.starts_with('<')
                                && !edge_type.ends_with('>')
                                && edge.left == right
                                && edge.right == left;
                            if same_dir || rev_match {
                                if let Some((w, is_pct)) = weight {
                                    edge.weight = Some(w);
                                    edge.weight_is_percent = if is_pct { Some(true) } else { None };
                                }
                                if let Some(ref lbl) = label {
                                    edge.label = Some(lbl.clone());
                                }
                                if let Some(ref clr) = color {
                                    edge.color = Some(clr.clone());
                                    edge.has_explicit_color = true;
                                }
                                updated_existing = true;
                                break;
                            }
                        }
                    }

                    if !updated_existing {
                        let mut edge = EdgeRef::new(edge_type, left.clone(), right.clone());
                        if let Some((w, is_pct)) = weight {
                            edge.weight = Some(w);
                            edge.weight_is_percent = if is_pct { Some(true) } else { None };
                        }
                        if let Some(lbl) = label {
                            edge.label = Some(lbl);
                        }
                        if let Some(clr) = color {
                            edge.color = Some(clr);
                            edge.has_explicit_color = true;
                        } else {
                            edge.color = self.find_default_edgecolor();
                        }
                        edge.textcolor = self.find_default_edgetextcolor();
                        edge.parent = self.group_stack.last().map(|g| g.name.clone());
                        self.canvas.objects.push(GraphObject::Edge { edge });
                        self.maybe_remove_from_root_vertices(&right);
                        self.noedges.remove(&left);
                        self.noedges.remove(&right);
                    }
                }
            }
        }
        Ok(())
    }

    fn collect_vertex_names(&self, pair: Pair<Rule>) -> Vec<String> {
        let mut names = Vec::new();
        match pair.as_rule() {
            Rule::inner_graph => {}
            Rule::NAME => names.push(pair.as_str().trim().to_string()),
            Rule::vertex_attrs => {
                for p in pair.into_inner() {
                    names.extend(self.collect_vertex_names(p));
                }
            }
            Rule::vertex_name_spec => {
                let mut found_name = None;
                let mut found_custom_type = None;
                let mut found_shape = None;
                for p in pair.into_inner() {
                    match p.as_rule() {
                        Rule::NAME => found_name = Some(p.as_str().trim().to_string()),
                        Rule::NODE_BRACKET_LABEL => {
                            if found_name.is_none() {
                                let txt = extract_bracket_label_text(p.as_str());
                                found_name = Some(freeform_bracket_node_id(&txt));
                            }
                        }
                        Rule::vertex_ident => {
                            let mut ident_name = None;
                            let mut ident_bracket = None;
                            for vp in p.into_inner() {
                                match vp.as_rule() {
                                    Rule::NAME => ident_name = Some(vp.as_str().trim().to_string()),
                                    Rule::NODE_BRACKET_LABEL => {
                                        ident_bracket = Some(extract_bracket_label_text(vp.as_str()));
                                    }
                                    _ => {}
                                }
                            }
                            if let Some(n) = ident_name {
                                found_name = Some(n);
                            } else if let Some(b) = ident_bracket {
                                found_name = Some(freeform_bracket_node_id(&b));
                            }
                        }
                        Rule::custom_type | Rule::custom_shape => {
                            let raw = p.as_str().trim();
                            found_custom_type = Some(raw.strip_prefix("__custom_shape__").unwrap_or(raw).to_string());
                        }
                        Rule::SHAPES => found_shape = Some(p.as_str().trim().to_string()),
                        _ => {}
                    }
                }
                if let Some(ct) = found_custom_type {
                    if self.canvas.type_registry.has_shape(&ct) {
                        if let Some(n) = found_name {
                            names.push(n);
                        }
                    } else {
                        // Not a registered custom shape! Both are vertex names
                        names.push(ct);
                        if let Some(n) = found_name {
                            names.push(n);
                        }
                    }
                } else if let Some(n) = found_name {
                    names.push(n);
                } else if let Some(s) = found_shape {
                    names.push(s);
                }
            }
            _ => {
                for p in pair.into_inner() {
                    names.extend(self.collect_vertex_names(p));
                }
            }
        }
        names
    }

    fn collect_vertex_targets(&mut self, pair: Pair<Rule>) -> Vec<ParsedVertex> {
        let mut targets = Vec::new();
        match pair.as_rule() {
            Rule::inner_graph => {}
            Rule::NAME => {
                let mut name = pair.as_str().trim().to_string();
                let mut label = None;
                let active_scope = self.get_active_scope_prefix();
                if !active_scope.is_empty() && !name.contains('!') {
                    label = Some(name.clone());
                    name = format!("{}{}", active_scope, name);
                }
                targets.push(ParsedVertex {
                    name,
                    label,
                    ..Default::default()
                });
            }
            Rule::list_item => {
                let mut edge_label = None;
                for p in pair.into_inner() {
                    match p.as_rule() {
                        Rule::INLINE_STRING => {
                            let s = p.as_str().trim();
                            let unquoted = s
                                .strip_prefix('"')
                                .and_then(|x| x.strip_suffix('"'))
                                .unwrap_or(s);
                            edge_label = Some(unquoted.to_string());
                        }
                        Rule::vertex_attrs => {
                            let verts = self.parse_vertex_attrs(p);
                            for mut v in verts {
                                v.edge_label = edge_label.clone();
                                targets.push(v);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Rule::vertex_attrs => {
                targets.extend(self.parse_vertex_attrs(pair));
            }
            _ => {
                for p in pair.into_inner() {
                    targets.extend(self.collect_vertex_targets(p));
                }
            }
        }
        targets
    }

    fn parse_vertex_attrs(&mut self, pair: Pair<Rule>) -> Vec<ParsedVertex> {
        let mut pv = ParsedVertex::default();
        let mut custom_type_name = None;
        let mut parsed_name = None;

        self.extract_vertex_attrs_inner(pair, &mut pv, &mut custom_type_name, &mut parsed_name);

        if let Some(ct) = custom_type_name {
            if self.canvas.type_registry.has_shape(&ct) {
                pv.shape = Some(ct);
                vec![pv]
            } else {
                let first_v = ParsedVertex {
                    name: ct,
                    style: pv.style.clone(),
                    ..Default::default()
                };
                pv.shape = None;
                vec![first_v, pv]
            }
        } else {
            vec![pv]
        }
    }

    fn extract_vertex_attrs_inner(
        &mut self,
        pair: Pair<Rule>,
        pv: &mut ParsedVertex,
        custom_type_name: &mut Option<String>,
        parsed_name: &mut Option<String>,
    ) {
        for p in pair.into_inner() {
            match p.as_rule() {
                Rule::STYLES => pv.style = Some(p.as_str().trim().to_string()),
                Rule::SHAPES => {
                    let s = p.as_str().trim();
                    if pv.name.is_empty() {
                        pv.name = s.to_string();
                    }
                    pv.shape = Some(s.to_string());
                }
                Rule::custom_type | Rule::custom_shape => {
                    let raw = p.as_str().trim();
                    let ct = raw.strip_prefix("__custom_shape__").unwrap_or(raw).to_string();
                    *custom_type_name = Some(ct);
                }
                Rule::NAME => {
                    let mut n = p.as_str().trim().to_string();
                    let active_scope = self.get_active_scope_prefix();
                    if !active_scope.is_empty() && !n.contains('!') {
                        if pv.label.is_none() {
                            pv.label = Some(n.clone());
                        }
                        n = format!("{}{}", active_scope, n);
                    }
                    pv.name = n.clone();
                    *parsed_name = Some(n);
                }
                Rule::NODE_BRACKET_LABEL => {
                    let raw_text = extract_bracket_label_text(p.as_str());
                    let dest = self.destructure_label(&raw_text);
                    let display = dest.label.unwrap_or_else(|| raw_text.clone());
                    if pv.name.is_empty() {
                        let base_id = freeform_bracket_node_id(&display);
                        let active_scope = self.get_active_scope_prefix();
                        let full_id = if !active_scope.is_empty() {
                            format!("{}{}", active_scope, base_id)
                        } else {
                            base_id
                        };
                        pv.name = full_id.clone();
                        *parsed_name = Some(full_id);
                    }
                    pv.label = Some(display);
                    if dest.textcolor.is_some() {
                        pv.textcolor = dest.textcolor;
                    }
                    if dest.url.is_some() {
                        pv.url = dest.url;
                    }
                }
                Rule::vertex_ident => {
                    let mut ident_name: Option<String> = None;
                    let mut ident_bracket: Option<String> = None;
                    for vp in p.into_inner() {
                        match vp.as_rule() {
                            Rule::NAME => ident_name = Some(vp.as_str().trim().to_string()),
                            Rule::NODE_BRACKET_LABEL => {
                                ident_bracket = Some(extract_bracket_label_text(vp.as_str()));
                            }
                            _ => {}
                        }
                    }
                    let active_scope = self.get_active_scope_prefix();
                    if let Some(raw_b) = ident_bracket {
                        let dest = self.destructure_label(&raw_b);
                        let display = dest.label.unwrap_or_else(|| raw_b.clone());
                        let base_id = ident_name
                            .clone()
                            .unwrap_or_else(|| freeform_bracket_node_id(&display));
                        let full_id = if !active_scope.is_empty() && !base_id.contains('!') {
                            format!("{}{}", active_scope, base_id)
                        } else {
                            base_id
                        };
                        pv.name = full_id.clone();
                        *parsed_name = Some(full_id);
                        pv.label = Some(display);
                        if dest.textcolor.is_some() {
                            pv.textcolor = dest.textcolor;
                        }
                        if dest.url.is_some() {
                            pv.url = dest.url;
                        }
                    } else if let Some(mut n) = ident_name {
                        if !active_scope.is_empty() && !n.contains('!') {
                            if pv.label.is_none() {
                                pv.label = Some(n.clone());
                            }
                            n = format!("{}{}", active_scope, n);
                        }
                        pv.name = n.clone();
                        *parsed_name = Some(n);
                    }
                }
                Rule::color_or_variable => {
                    if let Ok(c) = self.extract_color_or_var(p) {
                        pv.color = Some(c);
                    }
                }
                Rule::IMAGE => {
                    let s = p.as_str().trim();
                    let unquoted = s
                        .strip_prefix('"')
                        .and_then(|x| x.strip_suffix('"'))
                        .unwrap_or(s);
                    pv.image = Some(unquoted.to_string());
                }
                Rule::COMPASS => {
                    pv.compass = Some(p.as_str().trim().to_string());
                }
                Rule::WEIGHT => {
                    if let Some(w) = crate::data::parse_weight_token(p.as_str()) {
                        pv.weight = Some(w);
                    }
                }
                Rule::vertex_name_spec => {
                    self.extract_vertex_attrs_inner(p, pv, custom_type_name, parsed_name);
                }
                _ => {}
            }
        }
    }

    fn update_vertex_attrs(&mut self, pv: &ParsedVertex) {
        if pv.color.is_some() {
            self.explicit_vertex_colors.insert(pv.name.clone());
        }
        if pv.textcolor.is_some() {
            self.explicit_vertex_textcolors.insert(pv.name.clone());
        }
        if let Some(w) = pv.weight {
            self.last_inner_weights.insert(pv.name.clone(), w);
        }
        if let Some(ref el) = pv.edge_label {
            self.last_inner_edge_labels.insert(pv.name.clone(), el.clone());
        }
        fn update_in_list(list: &mut [GraphObject], pv: &ParsedVertex) -> bool {
            for obj in list {
                match obj {
                    GraphObject::VertexRef { vertex } if vertex.name == pv.name => {
                        if let Some(ref s) = pv.style {
                            vertex.style = Some(s.clone());
                        }
                        if let Some(ref sh) = pv.shape {
                            vertex.shape = Some(sh.clone());
                        }
                        if let Some(ref c) = pv.color {
                            vertex.color = Some(c.clone());
                        }
                        if let Some(ref img) = pv.image {
                            vertex.image = Some(img.clone());
                        }
                        if let Some(ref lbl) = pv.label {
                            vertex.label = Some(lbl.clone());
                        }
                        if let Some(ref tc) = pv.textcolor {
                            vertex.textcolor = Some(tc.clone());
                        }
                        if let Some(ref u) = pv.url {
                            vertex.url = Some(u.clone());
                        }
                        if let Some((w, is_pct)) = pv.weight {
                            vertex.weight = Some(w);
                            vertex.weight_is_percent = if is_pct { Some(true) } else { None };
                        }
                        return true;
                    }
                    GraphObject::Vertex(v) if v.name == pv.name => {
                        if let Some(ref s) = pv.style {
                            v.style = Some(s.clone());
                        }
                        if let Some(ref sh) = pv.shape {
                            v.shape = Some(sh.clone());
                        }
                        if let Some(ref c) = pv.color {
                            v.color = Some(c.clone());
                        }
                        if let Some(ref img) = pv.image {
                            v.image = Some(img.clone());
                        }
                        if let Some(ref lbl) = pv.label {
                            v.label = Some(lbl.clone());
                        }
                        if let Some(ref tc) = pv.textcolor {
                            v.textcolor = Some(tc.clone());
                        }
                        if let Some(ref u) = pv.url {
                            v.url = Some(u.clone());
                        }
                        if let Some((w, is_pct)) = pv.weight {
                            v.weight = Some(w);
                            v.weight_is_percent = if is_pct { Some(true) } else { None };
                        }
                        return true;
                    }
                    GraphObject::Group(g) => {
                        if update_in_list(&mut g.objects, pv) {
                            return true;
                        }
                    }
                    _ => {}
                }
            }
            false
        }

        for grp in self.group_stack.iter_mut().rev() {
            update_in_list(&mut grp.root_vertices, pv);
            if update_in_list(&mut grp.objects, pv) {
                return;
            }
        }
        update_in_list(&mut self.canvas.root_vertices, pv);
        update_in_list(&mut self.canvas.objects, pv);
    }

    fn process_inner_graph(&mut self, pair: Pair<Rule>) -> Result<(Vec<String>, Vec<String>, String, Vec<GraphObject>), String> {
        let inner_id = self.context.graphinner_index.unwrap_or(1);
        self.context.graphinner_index = Some(inner_id + 1);
        let exit_id = self.context.container_exit.unwrap_or(1);
        self.context.container_exit = Some(exit_id + 1);
        let mut inner_grp = GraphGroup::new(&inner_id.to_string());
        inner_grp.pseudo_type = "GraphInner".to_string();
        inner_grp.is_inner_graph = true;
        inner_grp.exitvertex = Some(exit_id);

        self.group_stack.push(inner_grp);
        self.last_inner_weights.clear();
        self.last_inner_edge_labels.clear();

        let start_obj_len = self.canvas.objects.len();

        for stmt in pair.into_inner() {
            if stmt.as_rule() == Rule::statement {
                self.process_statement(stmt.into_inner())?;
            }
        }

        let finished_inner = self.group_stack.pop().unwrap();

        let inner_edges: Vec<GraphObject> = if self.canvas.objects.len() > start_obj_len {
            self.canvas.objects.drain(start_obj_len..).collect()
        } else {
            Vec::new()
        };

        // Determine all vertices inside finished_inner
        let mut all_inner_vertices = Vec::new();
        for obj in &finished_inner.objects {
            match obj {
                GraphObject::VertexRef { vertex } => {
                    if !all_inner_vertices.contains(&vertex.name) {
                        all_inner_vertices.push(vertex.name.clone());
                    }
                }
                GraphObject::Vertex(v) => {
                    if !all_inner_vertices.contains(&v.name) {
                        all_inner_vertices.push(v.name.clone());
                    }
                }
                _ => {}
            }
        }
        for obj in &finished_inner.root_vertices {
            match obj {
                GraphObject::VertexRef { vertex } => {
                    if !all_inner_vertices.contains(&vertex.name) {
                        all_inner_vertices.push(vertex.name.clone());
                    }
                }
                GraphObject::Vertex(v) => {
                    if !all_inner_vertices.contains(&v.name) {
                        all_inner_vertices.push(v.name.clone());
                    }
                }
                _ => {}
            }
        }

        // Collect all incoming and outgoing connections among inner edges
        let mut has_incoming = HashSet::new();
        let mut has_outgoing = HashSet::new();
        for edge_obj in &inner_edges {
            if let GraphObject::Edge { edge } = edge_obj {
                has_outgoing.insert(edge.left.clone());
                has_incoming.insert(edge.right.clone());
            }
        }

        let root_names: Vec<String> = finished_inner
            .root_vertices
            .iter()
            .filter_map(|obj| match obj {
                GraphObject::VertexRef { vertex } => Some(vertex.name.clone()),
                GraphObject::Vertex(v) => Some(v.name.clone()),
                _ => None,
            })
            .collect();

        let entrances = {
            let list: Vec<String> = all_inner_vertices
                .iter()
                .filter(|n| !has_incoming.contains(*n))
                .cloned()
                .collect();
            if !list.is_empty() {
                list
            } else if !root_names.is_empty() {
                root_names.clone()
            } else {
                all_inner_vertices.clone()
            }
        };

        let exits = {
            let list: Vec<String> = all_inner_vertices
                .iter()
                .filter(|n| !has_outgoing.contains(*n))
                .cloned()
                .collect();
            if !list.is_empty() {
                list
            } else if !finished_inner.chain_terminals.is_empty() {
                finished_inner.chain_terminals.clone()
            } else {
                root_names
            }
        };

        self.push_object(GraphObject::Group(Box::new(finished_inner)));

        Ok((entrances, exits, inner_id.to_string(), inner_edges))
    }

    fn handle_event_chain(&mut self, pair: Pair<Rule>) -> Result<(), String> {
        #[derive(Default, Clone)]
        struct ConnectorData {
            event_type: String,
            color: Option<String>,
            tail_label: Option<String>,
            label: Option<String>,
            weight: Option<(f64, bool)>,
            lcompass: Option<String>,
            rcompass: Option<String>,
        }

        #[derive(Default, Clone)]
        struct ChainNode {
            incoming: Vec<ParsedVertex>,
            outgoing: Vec<ParsedVertex>,
            connector: Option<ConnectorData>,
            inner_id: Option<String>,
            inner_edges: Vec<GraphObject>,
        }

        let mut elements: Vec<ChainNode> = Vec::new();
        let mut current_incoming: Vec<ParsedVertex> = Vec::new();
        let mut current_outgoing: Vec<ParsedVertex> = Vec::new();
        let mut current_inner_id = None;
        let mut current_inner_edges = Vec::new();
        let mut common_chain_label: Option<String> = None;

        for item in pair.into_inner() {
            match item.as_rule() {
                Rule::inner_graph => {
                    let (entrances, exits, id, inner_edges) = self.process_inner_graph(item)?;
                    current_incoming = entrances
                        .iter()
                        .map(|n| ParsedVertex {
                            name: n.clone(),
                            ..Default::default()
                        })
                        .collect();
                    current_outgoing = exits
                        .iter()
                        .map(|n| ParsedVertex {
                            name: n.clone(),
                            ..Default::default()
                        })
                        .collect();
                    current_inner_id = Some(id);
                    current_inner_edges = inner_edges;
                }
                Rule::vertex_target
                | Rule::vertex_attrs
                | Rule::list_item
                | Rule::vertex_list => {
                    let mut found_inner = None;
                    for p in item.clone().into_inner() {
                        if p.as_rule() == Rule::inner_graph {
                            found_inner = Some(p);
                            break;
                        }
                    }
                    if let Some(inner_pair) = found_inner {
                        let (entrances, exits, id, inner_edges) = self.process_inner_graph(inner_pair)?;
                        current_incoming = entrances
                            .iter()
                            .map(|n| ParsedVertex {
                                name: n.clone(),
                                weight: self.last_inner_weights.get(n).copied(),
                                edge_label: self.last_inner_edge_labels.get(n).cloned(),
                                ..Default::default()
                            })
                            .collect();
                        current_outgoing = exits
                            .iter()
                            .map(|n| ParsedVertex {
                                name: n.clone(),
                                ..Default::default()
                            })
                            .collect();
                        current_inner_id = Some(id);
                        current_inner_edges = inner_edges;
                    } else {
                        let targets = self.collect_vertex_targets(item);
                        for pv in &targets {
                            self.ensure_vertex_exists(&pv.name);
                            self.update_vertex_attrs(pv);
                            self.record_vertex_seen(&pv.name);
                        }
                        current_outgoing = targets.clone();
                        current_incoming = targets;
                    }
                }
                Rule::edge_connector => {
                    let mut conn = ConnectorData {
                        event_type: ">".to_string(),
                        ..Default::default()
                    };
                    let mut seen_event = false;
                    for ec in item.into_inner() {
                        match ec.as_rule() {
                            Rule::EVENT => {
                                conn.event_type = ec.as_str().trim().to_string();
                                seen_event = true;
                            }
                            Rule::COMPASS => {
                                let c = ec.as_str().trim().to_string();
                                if !seen_event {
                                    conn.lcompass = Some(c);
                                } else {
                                    conn.rcompass = Some(c);
                                }
                            }
                            Rule::color_or_variable | Rule::edge_color_or_variable => {
                                conn.color = Some(self.extract_color_or_var(ec)?);
                            }
                            Rule::WEIGHT => {
                                if let Some(w) = crate::data::parse_weight_token(ec.as_str()) {
                                    conn.weight = Some(w);
                                }
                            }
                            Rule::INLINE_STRING => {
                                let s = ec.as_str().trim();
                                let unquoted = s
                                    .strip_prefix('"')
                                    .and_then(|x| x.strip_suffix('"'))
                                    .unwrap_or(s);
                                if !seen_event {
                                    conn.tail_label = Some(unquoted.to_string());
                                } else {
                                    conn.label = Some(unquoted.to_string());
                                }
                            }
                            _ => {}
                        }
                    }
                    elements.push(ChainNode {
                        incoming: std::mem::take(&mut current_incoming),
                        outgoing: std::mem::take(&mut current_outgoing),
                        connector: Some(conn),
                        inner_id: current_inner_id.take(),
                        inner_edges: std::mem::take(&mut current_inner_edges),
                    });
                }
                Rule::LABEL => {
                    let s = item.as_str().trim_start_matches(';').trim();
                    common_chain_label = Some(s.to_string());
                }
                _ => {}
            }
        }

        if !current_incoming.is_empty() || !current_outgoing.is_empty() {
            elements.push(ChainNode {
                incoming: current_incoming,
                outgoing: current_outgoing,
                connector: None,
                inner_id: current_inner_id,
                inner_edges: current_inner_edges,
            });
        }

        if elements.is_empty() {
            return Ok(());
        }

        if elements.len() == 1 {
            if let Some(ref lbl) = common_chain_label {
                for pv in &elements[0].incoming {
                    self.set_vertex_label(&pv.name, lbl);
                }
            }
            return Ok(());
        }

        if let Some(first) = elements.first() {
            if !first.inner_edges.is_empty() {
                self.canvas.objects.extend(first.inner_edges.clone());
            }
        }

        let mut current_lhs = elements[0].outgoing.clone();

        for i in 0..elements.len().saturating_sub(1) {
            let default_conn = ConnectorData {
                event_type: ">".to_string(),
                ..Default::default()
            };
            let conn = elements[i].connector.as_ref().unwrap_or(&default_conn);
            let ref rhs_targets = elements[i + 1].incoming;

            let parent = if let Some(ref inner_id) = elements[i + 1].inner_id {
                Some(inner_id.clone())
            } else {
                self.group_stack.last().map(|g| g.name.clone())
            };

            for lhs in &current_lhs {
                for rhs in rhs_targets {
                    let mut edge = EdgeRef::new(
                        conn.event_type.clone(),
                        lhs.name.clone(),
                        rhs.name.clone(),
                    );
                    if let Some(ref c) = conn.color {
                        edge.color = Some(c.clone());
                        edge.has_explicit_color = true;
                    } else {
                        edge.color = self.find_default_edgecolor();
                    }
                    edge.lcompass = conn.lcompass.clone().or_else(|| lhs.compass.clone());
                    edge.rcompass = conn.rcompass.clone().or_else(|| rhs.compass.clone());
                    if let Some((w, is_pct)) = conn.weight.or(rhs.weight) {
                        edge.weight = Some(w);
                        edge.weight_is_percent = if is_pct { Some(true) } else { None };
                    }
                    let edge_label = if self.is_group(&rhs.name) {
                        None
                    } else {
                        rhs.edge_label.clone()
                    };
                    // When an explicit tail string precedes the operator (e.g.
                    // `Order "1" *> "0..*" LineItem; contains` or `a "" > "end" b; center`),
                    // the leading string is `tail_label`, the trailing string after the
                    // operator is `head_label`, and `; ...` is the center `label`.
                    // When no leading tail string is present (`a > "edge" b`), the trailing
                    // string remains the center `label` for full backward compatibility.
                    let raw_edge_lbl = if conn.tail_label.is_some() {
                        if let Some(ref tl) = conn.tail_label {
                            let dest = self.destructure_label(tl);
                            if let Some(t) = dest.label.filter(|s| !s.is_empty()) {
                                edge.tail_label = Some(t);
                            }
                        }
                        if let Some(ref hl) = conn.label {
                            let dest = self.destructure_label(hl);
                            if let Some(h) = dest.label.filter(|s| !s.is_empty()) {
                                edge.head_label = Some(h);
                            }
                        }
                        edge_label.or_else(|| common_chain_label.clone())
                    } else {
                        edge_label
                            .or_else(|| conn.label.clone())
                            .or_else(|| common_chain_label.clone())
                    };
                    if let Some(raw) = raw_edge_lbl {
                        let dest = self.destructure_label(&raw);
                        edge.label = dest.label;
                        if let Some(tc) = dest.textcolor {
                            edge.textcolor = Some(tc);
                            edge.has_explicit_textcolor = true;
                        } else {
                            edge.textcolor = self.find_default_edgetextcolor();
                        }
                        edge.url = dest.url;
                    } else {
                        edge.textcolor = self.find_default_edgetextcolor();
                    }
                    edge.parent = parent.clone();

                    let op_def = self.canvas.type_registry.get_operator(&conn.event_type).cloned();
                    if let Some(ref op) = op_def {
                        if !edge.has_explicit_color {
                            if let Some(ref c) = op.color {
                                edge.color = Some(c.clone());
                            }
                        }
                        if edge.style.is_none() {
                            edge.style = op.style.clone();
                        }
                        if edge.arrowhead.is_none() {
                            edge.arrowhead = op.arrowhead.as_ref().map(|a| a.shape.clone());
                        }
                    }

                    self.canvas.objects.push(GraphObject::Edge { edge });
                    self.maybe_remove_from_root_vertices(&rhs.name);
                    self.noedges.remove(&lhs.name);
                    self.noedges.remove(&rhs.name);
                }
            }

            if !elements[i + 1].inner_edges.is_empty() {
                self.canvas.objects.extend(elements[i + 1].inner_edges.clone());
            }

            current_lhs = elements[i + 1].outgoing.clone();
        }

        if let Some(grp) = self.group_stack.last_mut() {
            if let Some(last_elem) = elements.last() {
                for node in &last_elem.outgoing {
                    if !grp.chain_terminals.contains(&node.name) {
                        grp.chain_terminals.push(node.name.clone());
                    }
                }
            }
        }

        Ok(())
    }
}

fn parse_geom_primitive(kind_str: &str, raw_args: &str) -> GeometryPrimitive {
    let kind = kind_str.to_lowercase();
    let mut attributes = std::collections::HashMap::new();
    let args_str = raw_args.trim();

    if (kind == "polygon" || kind == "polyline") && !args_str.contains('=') {
        attributes.insert("points".to_string(), args_str.to_string());
        return GeometryPrimitive { kind, attributes };
    } else if kind == "path" && !args_str.contains('=') {
        let clean_d = args_str.trim().trim_matches('"').trim_matches('\'').to_string();
        attributes.insert("d".to_string(), clean_d);
        return GeometryPrimitive { kind, attributes };
    }

    let mut current_key = String::new();
    let mut current_val = String::new();
    let mut in_quotes = false;
    let mut reading_val = false;
    let mut positional_points = Vec::new();

    let chars: Vec<char> = args_str.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' || c == '\'' {
            in_quotes = !in_quotes;
            i += 1;
            continue;
        }

        if !in_quotes {
            if c == '=' && !reading_val {
                reading_val = true;
                i += 1;
                continue;
            } else if c == ',' {
                if reading_val {
                    let k = current_key.trim().to_lowercase();
                    let v = current_val.trim().to_string();
                    if !k.is_empty() {
                        attributes.insert(k, v);
                    }
                    current_key.clear();
                    current_val.clear();
                    reading_val = false;
                } else if !current_key.trim().is_empty() {
                    positional_points.push(current_key.trim().to_string());
                    current_key.clear();
                }
                i += 1;
                continue;
            } else if c.is_whitespace() && !reading_val {
                if !current_key.trim().is_empty() {
                    let mut lookahead = i + 1;
                    let mut has_eq = false;
                    while lookahead < chars.len() {
                        if chars[lookahead] == '=' {
                            has_eq = true;
                            break;
                        } else if !chars[lookahead].is_whitespace() {
                            break;
                        }
                        lookahead += 1;
                    }
                    if !has_eq {
                        positional_points.push(current_key.trim().to_string());
                        current_key.clear();
                    }
                }
                i += 1;
                continue;
            }
        }

        if reading_val {
            current_val.push(c);
        } else {
            current_key.push(c);
        }
        i += 1;
    }

    if reading_val {
        let k = current_key.trim().to_lowercase();
        let v = current_val.trim().to_string();
        if !k.is_empty() {
            attributes.insert(k, v);
        }
    } else if !current_key.trim().is_empty() {
        positional_points.push(current_key.trim().to_string());
    }

    if !positional_points.is_empty() {
        let joined = positional_points.join(" ");
        if (kind == "polygon" || kind == "polyline") && !attributes.contains_key("points") {
            attributes.insert("points".to_string(), joined);
        } else if kind == "path" && !attributes.contains_key("d") {
            attributes.insert("d".to_string(), joined);
        }
    }

    GeometryPrimitive { kind, attributes }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::Generator;

    #[test]
    fn test_parse_theme_block() {
        let input = r#"
$(accent:#3b82f6)
theme {
    font: "Inter, sans-serif"
    fontsize: 14
    color: #ffffff
    background: #1e1e2e
    vertex-color: $(accent)
    edge-color: #6c7086
    dark-mode: auto
}
a > b
"#;
        let canvas = AstBuilder::new().build(input).expect("Failed to build AST");
        let theme = canvas.theme.expect("Expected theme block in canvas");
        assert_eq!(theme.font.as_deref(), Some("Inter, sans-serif"));
        assert_eq!(theme.fontsize.as_deref(), Some("14"));
        assert_eq!(theme.color.as_deref(), Some("#ffffff"));
        assert_eq!(theme.background.as_deref(), Some("#1e1e2e"));
        assert_eq!(theme.vertexcolor.as_deref(), Some("#3b82f6"));
        assert_eq!(theme.edgecolor.as_deref(), Some("#6c7086"));
        assert_eq!(theme.get("dark-mode"), Some("auto"));

        // Defaults should be populated
        assert_eq!(canvas.defaults.vertexcolor.as_deref(), Some("#3b82f6"));
        assert_eq!(canvas.defaults.edgecolor.as_deref(), Some("#6c7086"));
    }

    #[test]
    fn test_parse_layout_block() {
        let input = r#"
layout {
    engine: dot
    direction: lr
    node-sep: 25
    rank-sep: 50
    node-padding: 12
    edge-size: 2
    margin: 20
}
x > y
"#;
        let canvas = AstBuilder::new().build(input).expect("Failed to build AST");
        let layout = canvas.layout.expect("Expected layout block in canvas");
        assert_eq!(layout.engine.as_deref(), Some("dot"));
        assert_eq!(layout.direction.as_deref(), Some("lr"));
        assert_eq!(layout.nodesep.as_deref(), Some("25"));
        assert_eq!(layout.ranksep.as_deref(), Some("50"));
        assert_eq!(layout.padding.as_deref(), Some("12"));
        assert_eq!(layout.edgesize.as_deref(), Some("2"));
        assert_eq!(layout.margin.as_deref(), Some("20"));

        // Canvas direction & visualizer should inherit
        assert_eq!(canvas.direction.as_deref(), Some("lr"));
        assert_eq!(canvas.visualizer.as_deref(), Some("dot"));
    }

    #[test]
    fn test_parse_declarative_layout_hints() {
        let input = r#"
layout {
    direction: lr
    rank-sep: 40

    first ingress
    last archive, cold_store
    auth before billing, analytics
    db, cache after api
    s1 before s2 before s3
    align billing, analytics
    adjacent api, cache, queue
    together w1, w2, w3
    west monitor
    east logger
    top header
    bottom footer
    left sidebar
    right inspector
}
ingress > auth > api > billing
"#;
        let canvas = AstBuilder::new().build(input).expect("Failed to parse layout hints");
        let layout = canvas.layout.expect("Expected root layout");
        assert_eq!(layout.direction.as_deref(), Some("lr"));
        assert_eq!(layout.ranksep.as_deref(), Some("40"));

        assert_eq!(
            layout.constraints,
            vec![
                LayoutConstraint::First { targets: vec!["ingress".into()] },
                LayoutConstraint::Last { targets: vec!["archive".into(), "cold_store".into()] },
                LayoutConstraint::Order {
                    lhs: vec!["auth".into()],
                    relation: OrderRelation::Before,
                    rhs: vec!["billing".into(), "analytics".into()],
                },
                LayoutConstraint::Order {
                    lhs: vec!["db".into(), "cache".into()],
                    relation: OrderRelation::After,
                    rhs: vec!["api".into()],
                },
                LayoutConstraint::Order {
                    lhs: vec!["s1".into()],
                    relation: OrderRelation::Before,
                    rhs: vec!["s2".into()],
                },
                LayoutConstraint::Order {
                    lhs: vec!["s2".into()],
                    relation: OrderRelation::Before,
                    rhs: vec!["s3".into()],
                },
                LayoutConstraint::Align {
                    targets: vec!["billing".into(), "analytics".into()],
                },
                LayoutConstraint::Adjacent {
                    targets: vec!["api".into(), "cache".into(), "queue".into()],
                },
                LayoutConstraint::Together {
                    targets: vec!["w1".into(), "w2".into(), "w3".into()],
                },
                LayoutConstraint::Wall {
                    wall: CompassWall::West,
                    targets: vec!["monitor".into()],
                },
                LayoutConstraint::Wall {
                    wall: CompassWall::East,
                    targets: vec!["logger".into()],
                },
                LayoutConstraint::Wall {
                    wall: CompassWall::North,
                    targets: vec!["header".into()],
                },
                LayoutConstraint::Wall {
                    wall: CompassWall::South,
                    targets: vec!["footer".into()],
                },
                LayoutConstraint::Wall {
                    wall: CompassWall::West,
                    targets: vec!["sidebar".into()],
                },
                LayoutConstraint::Wall {
                    wall: CompassWall::East,
                    targets: vec!["inspector".into()],
                },
            ]
        );
    }

    #[test]
    fn test_parse_group_scoped_layout_hints_non_recursive() {
        let input = r#"
a
{Outer
    a > b, c
    {Inner
        x > y
        layout {
            north x
            x before y
        }
    }
    layout {
        direction: lr
        adjacent a, b, c
        west b
    }
}
layout {
    first a
    a before Outer
}
"#;
        let canvas = AstBuilder::new().build(input).expect("Failed parsing scoped layouts");

        // Root layout contains only root constraints
        let root_layout = canvas.layout.expect("Expected root layout");
        assert_eq!(root_layout.direction, None);
        assert_eq!(
            root_layout.constraints,
            vec![
                LayoutConstraint::First { targets: vec!["a".into()] },
                LayoutConstraint::Order {
                    lhs: vec!["a".into()],
                    relation: OrderRelation::Before,
                    rhs: vec!["Outer".into()],
                },
            ]
        );

        // Outer group layout is independent of root and Inner
        let outer = canvas
            .objects
            .iter()
            .find_map(|o| match o {
                GraphObject::Group(g) if g.name == "Outer" => Some(g),
                _ => None,
            })
            .expect("Expected Outer group");
        let outer_layout = outer.layout.as_ref().expect("Expected Outer layout");
        assert_eq!(outer_layout.direction.as_deref(), Some("lr"));
        assert_eq!(
            outer_layout.constraints,
            vec![
                LayoutConstraint::Adjacent {
                    targets: vec!["a".into(), "b".into(), "c".into()],
                },
                LayoutConstraint::Wall {
                    wall: CompassWall::West,
                    targets: vec!["b".into()],
                },
            ]
        );

        // Inner group layout is independent of Outer
        let inner = outer
            .objects
            .iter()
            .find_map(|o| match o {
                GraphObject::Group(g) if g.name == "Inner" => Some(g),
                _ => None,
            })
            .expect("Expected Inner group");
        let inner_layout = inner.layout.as_ref().expect("Expected Inner layout");
        assert_eq!(
            inner_layout.constraints,
            vec![
                LayoutConstraint::Wall {
                    wall: CompassWall::North,
                    targets: vec!["x".into()],
                },
                LayoutConstraint::Order {
                    lhs: vec!["x".into()],
                    relation: OrderRelation::Before,
                    rhs: vec!["y".into()],
                },
            ]
        );
    }

    #[test]
    fn test_include_virtual_theme() {
        let input = r#"
include "theme/dark"
start_node > end_node
"#;
        let canvas = AstBuilder::new().build(input).expect("Failed to build AST");
        assert_eq!(canvas.includes, vec!["theme/dark"]);
        let theme = canvas.theme.expect("Expected theme from virtual include");
        assert_eq!(theme.background.as_deref(), Some("#0d1117"));
        assert_eq!(canvas.defaults.vertexcolor.as_deref(), Some("#161b22"));
        assert_eq!(canvas.defaults.edgecolor.as_deref(), Some("#58a6ff"));
    }

    #[test]
    fn test_include_block_and_cycle_prevention() {
        let input = r#"
include {
    "theme/nord"
    "layout/compact"
    "theme/nord"
}
node1 > node2
"#;
        let canvas = AstBuilder::new().build(input).expect("Failed to build AST");
        let theme = canvas.theme.expect("Expected nord theme");
        assert_eq!(theme.background.as_deref(), Some("#2e3440"));
        let layout = canvas.layout.expect("Expected compact layout");
        assert_eq!(layout.nodesep.as_deref(), Some("10"));
        assert_eq!(layout.padding.as_deref(), Some("5"));
    }

    #[test]
    fn test_include_filesystem_file() {
        use std::io::Write;
        let dir = std::env::temp_dir().join("diagrammer_test_includes");
        let _ = std::fs::create_dir_all(&dir);
        let helper_path = dir.join("custom_theme.txt");
        let mut file = std::fs::File::create(&helper_path).expect("Failed to create temp file");
        writeln!(file, "theme {{\n  background: #222222\n  vertex-color: #444444\n}}\nincl_a > incl_b").unwrap();

        let input = r#"
include "custom_theme.txt"
c > d
"#;
        let canvas = AstBuilder::new()
            .with_base_dir(&dir)
            .build(input)
            .expect("Failed to build AST with include");

        assert!(canvas.theme.is_some());
        assert_eq!(canvas.theme.as_ref().unwrap().background.as_deref(), Some("#222222"));
        assert_eq!(canvas.defaults.vertexcolor.as_deref(), Some("#444444"));

        // Both included edge and main edge should exist
        let edges = canvas.get_edges();
        assert!(edges.iter().any(|e| e.left == "incl_a" && e.right == "incl_b"));
        assert!(edges.iter().any(|e| e.left == "c" && e.right == "d"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_include_logical_files() {
        use std::collections::HashMap;
        let mut files = HashMap::new();
        files.insert(
            "custom.diag".to_string(),
            "theme {\n  background: #333333\n  edge-color: #ffaa00\n}\n".to_string(),
        );

        let input = r#"
include "custom.diag"
p > q
"#;
        let canvas = AstBuilder::new()
            .with_logical_files(files)
            .build(input)
            .expect("Failed to build AST with logical file include");

        assert!(canvas.theme.is_some());
        assert_eq!(canvas.theme.as_ref().unwrap().background.as_deref(), Some("#333333"));
        assert_eq!(canvas.defaults.edgecolor.as_deref(), Some("#ffaa00"));
    }

    #[test]
    fn test_multi_entrance_multi_exit_subgraph_linking() {
        let input = r#"
b > (
  c > d > e
  f > g > h
) > "eandh" z
"#;
        let canvas = AstBuilder::new().build(input).expect("Failed to build AST");
        let edges = canvas.get_edges();

        // Entrances: b should link to both c and f
        assert!(edges.iter().any(|e| e.left == "b" && e.right == "c"), "Expected edge b -> c");
        assert!(edges.iter().any(|e| e.left == "b" && e.right == "f"), "Expected edge b -> f");

        // Internal edges
        assert!(edges.iter().any(|e| e.left == "c" && e.right == "d"), "Expected edge c -> d");
        assert!(edges.iter().any(|e| e.left == "d" && e.right == "e"), "Expected edge d -> e");
        assert!(edges.iter().any(|e| e.left == "f" && e.right == "g"), "Expected edge f -> g");
        assert!(edges.iter().any(|e| e.left == "g" && e.right == "h"), "Expected edge g -> h");

        // Exits: both e and h should link to z with label 'eandh'
        let e_to_z = edges.iter().find(|e| e.left == "e" && e.right == "z");
        assert!(e_to_z.is_some(), "Expected edge e -> z");
        assert_eq!(e_to_z.unwrap().label.as_deref(), Some("eandh"));

        let h_to_z = edges.iter().find(|e| e.left == "h" && e.right == "z");
        assert!(h_to_z.is_some(), "Expected edge h -> z");
        assert_eq!(h_to_z.unwrap().label.as_deref(), Some("eandh"));
    }

    #[test]
    fn test_rich_arrow_heads_and_lines() {
        let input = r#"
a --> b
c ..> d
e ==> f
g <--> h
i |--| j
k |--> l
"#;
        let canvas = AstBuilder::new().build(input).expect("Failed to build AST");
        let edges = canvas.get_edges();

        let edge_ab = edges.iter().find(|e| e.left == "a" && e.right == "b").unwrap();
        assert_eq!(edge_ab.line_type(), "dashed");

        let edge_cd = edges.iter().find(|e| e.left == "c" && e.right == "d").unwrap();
        assert_eq!(edge_cd.line_type(), "dotted");

        let edge_ef = edges.iter().find(|e| e.left == "e" && e.right == "f").unwrap();
        assert_eq!(edge_ef.line_type(), "double");

        let edge_gh = edges.iter().find(|e| e.left == "g" && e.right == "h").unwrap();
        assert_eq!(edge_gh.left_arrow_type(), ArrowType::Normal);
        assert_eq!(edge_gh.right_arrow_type(), ArrowType::Normal);
        assert_eq!(edge_gh.line_type(), "dashed");

        let edge_ij = edges.iter().find(|e| e.left == "i" && e.right == "j").unwrap();
        assert_eq!(edge_ij.left_arrow_type(), ArrowType::Flat);
        assert_eq!(edge_ij.right_arrow_type(), ArrowType::Flat);

        let edge_kl = edges.iter().find(|e| e.left == "k" && e.right == "l").unwrap();
        assert_eq!(edge_kl.left_arrow_type(), ArrowType::Flat);
        assert_eq!(edge_kl.right_arrow_type(), ArrowType::Normal);
        assert_eq!(edge_kl.line_type(), "dashed");
    }

    #[test]
    fn test_theme_cascading_and_last_replaces_with_preceding_nodes() {
        let input = r#"
include "theme/dark"
a > b#00ff00 > c
layout {
    direction: td
}
layout {
    direction: lr
}
theme {
    vertex-color: #0000ff
}
"#;
        let canvas = AstBuilder::new().build(input).expect("Failed to build AST");
        assert_eq!(canvas.direction.as_deref(), Some("lr"));

        let vertices = canvas.get_flattened_vertices();
        let va = vertices.iter().find(|v| v.get_name() == "a").expect("a exists");
        let vb = vertices.iter().find(|v| v.get_name() == "b").expect("b exists");
        let vc = vertices.iter().find(|v| v.get_name() == "c").expect("c exists");

        // a and c should receive the redesigned theme vertex-color #0000ff
        assert_eq!(va.get_color(), Some("#0000ff"));
        assert_eq!(vc.get_color(), Some("#0000ff"));

        // b has explicit override #00ff00 which must be preserved
        assert_eq!(vb.get_color(), Some("#00ff00"));

        // edges should inherit edge-color from theme/dark (#58a6ff)
        let edges = canvas.get_edges();
        assert_eq!(edges.len(), 2);
        assert_eq!(edges[0].color.as_deref(), Some("#58a6ff"));
        assert_eq!(edges[1].color.as_deref(), Some("#58a6ff"));

        // Verify Mermaid flowchart output matches
        let mermaid = crate::generators::mermaid_flowchart::MermaidFlowchart.generate(&canvas);
        assert!(mermaid.contains("flowchart LR"));
        assert!(mermaid.contains("style a fill:#0000ff"));
        assert!(mermaid.contains("style b fill:#00ff00"));
        assert!(mermaid.contains("style c fill:#0000ff"));
        assert!(mermaid.contains("linkStyle 0 stroke:#58a6ff"));
        assert!(mermaid.contains("linkStyle 1 stroke:#58a6ff"));
    }

    #[test]
    fn test_group_scoped_visualizer_declaration() {
        let input = r#"
visualizer layered

Start > Flow > End

{Flow; Protocol Subsystem
    visualizer native_sequence
    Client > Server: SYN
    Server > Client: SYN-ACK
}
"#;
        let canvas = AstBuilder::new().build(input).expect("Failed to build AST");
        assert_eq!(canvas.visualizer.as_deref(), Some("layered"));

        // Find group Flow
        let group = canvas
            .objects
            .iter()
            .find_map(|o| match o {
                GraphObject::Group(g) if g.name == "Flow" => Some(g),
                _ => None,
            })
            .expect("Group Flow must exist in canvas objects");

        assert_eq!(group.visualizer.as_deref(), Some("native_sequence"));
        assert_eq!(group.label.as_deref(), Some("Protocol Subsystem"));
    }

    #[test]
    fn test_scoped_group_hierarchical_member_names() {
        let input = r#"
{!Person;Person
  name;+String
  birth;#Date
}

{!Course;Course
  name;+String
  credits;int
}

{!Org;Organization
  {!Meta;Metadata
    name;+String
  }
}

User > Person!name
Admin > Org!Meta!name
"#;
        let canvas = AstBuilder::new().build(input).expect("Failed to build AST with scoped groups");

        // Verify Person!name and Course!name both exist independently without collision
        let flattened = canvas.get_flattened_vertices();
        assert!(flattened.iter().any(|v| v.get_name() == "Person!name"), "Person!name must exist in canvas");
        assert!(flattened.iter().any(|v| v.get_name() == "Course!name"), "Course!name must exist in canvas");
        assert!(flattened.iter().any(|v| v.get_name() == "Org!Meta!name"), "Nested Org!Meta!name must exist in canvas");

        // Verify Person group has Person!name in its members
        let person_grp = canvas.objects.iter().find_map(|o| match o {
            GraphObject::Group(g) if g.name == "Person" => Some(g),
            _ => None,
        }).expect("Person group must exist");
        assert_eq!(person_grp.label.as_deref(), Some("Person"));
        let person_has_member = person_grp.objects.iter().any(|o| o.get_name() == "Person!name");
        assert!(person_has_member, "Person group must contain Person!name member");

        // Verify Course group has Course!name
        let course_grp = canvas.objects.iter().find_map(|o| match o {
            GraphObject::Group(g) if g.name == "Course" => Some(g),
            _ => None,
        }).expect("Course group must exist");
        assert_eq!(course_grp.label.as_deref(), Some("Course"));
        let course_has_member = course_grp.objects.iter().any(|o| o.get_name() == "Course!name");
        assert!(course_has_member, "Course group must contain Course!name member");

        // Verify edges to scoped names exist
        let edges = canvas.get_edges();
        assert!(edges.iter().any(|e| e.left == "User" && e.right == "Person!name"), "Edge User > Person!name must exist");
        assert!(edges.iter().any(|e| e.left == "Admin" && e.right == "Org!Meta!name"), "Edge Admin > Org!Meta!name must exist");
    }

    #[test]
    fn test_bare_debug_and_debug_values() {
        // 1. Bare debug statement
        let canvas1 = AstBuilder::new().build("debug\na>b").expect("Bare debug should parse");
        assert_eq!(canvas1.debug.as_deref(), Some("true"));

        // 2. Bare debug with semicolon
        let canvas2 = AstBuilder::new().build("debug;\na>b").expect("Debug with semicolon should parse");
        assert_eq!(canvas2.debug.as_deref(), Some("true"));

        // 3. Debug with bounding_boxes
        let canvas3 = AstBuilder::new().build("debug bounding_boxes\na>b").expect("Debug bounding_boxes should parse");
        assert_eq!(canvas3.debug.as_deref(), Some("bounding_boxes"));

        // 4. Debug with hex color
        let canvas4 = AstBuilder::new().build("debug: #ec4899\na>b").expect("Debug hex color should parse");
        assert_eq!(canvas4.debug.as_deref(), Some("#ec4899"));
    }

    #[test]
    fn test_custom_shape_preserves_quoted_labels() {
        let input = r#"
define auto {
  rectangle(x=0, y=8, w=60, h=18, rx=4)
}

node1; "Calls auto again"
node2; "auto mode enabled"
// auto in comments should not be touched
auto real_auto_node
"#;
        let canvas = AstBuilder::new().build(input).expect("Custom shape with quoted text should parse");
        let node1 = canvas.objects.iter().find(|o| o.get_name() == "node1").expect("node1 must exist");
        assert_eq!(node1.get_label().as_deref(), Some("Calls auto again"));

        let node2 = canvas.objects.iter().find(|o| o.get_name() == "node2").expect("node2 must exist");
        assert_eq!(node2.get_label().as_deref(), Some("auto mode enabled"));

        let real_node = canvas.objects.iter().find(|o| o.get_name() == "real_auto_node").expect("real_auto_node must exist");
        assert_eq!(real_node.get_shape().as_deref(), Some("auto"));
    }

    #[test]
    fn test_idiomatic_layout_properties_and_directions() {
        let input_lr = r#"
layout {
    direction left-right
    rank-separation 65
    node-separation 40
    first a
}
a > b
"#;
        let canvas_lr = AstBuilder::new().build(input_lr).expect("Idiomatic left-right layout should parse");
        let layout_lr = canvas_lr.layout.as_ref().expect("Root layout should exist");
        assert_eq!(layout_lr.direction.as_deref(), Some("left-right"));
        assert_eq!(layout_lr.ranksep.as_deref(), Some("65"));
        assert_eq!(layout_lr.nodesep.as_deref(), Some("40"));
        assert!(crate::ast::is_landscape_direction(canvas_lr.direction.as_deref()));

        let input_td = r#"
layout {
    direction top-down
    rank-separation 55
    node-separation 30
}
a > b
"#;
        let canvas_td = AstBuilder::new().build(input_td).expect("Idiomatic top-down layout should parse");
        let layout_td = canvas_td.layout.as_ref().expect("Root layout should exist");
        assert_eq!(layout_td.direction.as_deref(), Some("top-down"));
        assert_eq!(layout_td.ranksep.as_deref(), Some("55"));
        assert_eq!(layout_td.nodesep.as_deref(), Some("30"));
        assert!(!crate::ast::is_landscape_direction(canvas_td.direction.as_deref()));

        // Short forms lr and td continue to work identically
        let canvas_short = AstBuilder::new()
            .build("layout {\n    direction lr\n}\na > b\n")
            .expect("Short lr direction should parse");
        assert!(crate::ast::is_landscape_direction(canvas_short.direction.as_deref()));
    }

    #[test]
    fn test_custom_shape_not_rewritten_inside_bracket_labels() {
        let input = r#"
define auto {
    rectangle(x=0, y=8, w=60, h=18, rx=4)
}
n1[Drive auto to work] > [Multi
line auto
label]
auto real_auto_node
"#;
        let canvas = AstBuilder::new().build(input).expect("Custom shape with bracket labels should parse");
        let verts = canvas.get_flattened_vertices();
        let n1 = verts.iter().find(|v| v.get_name() == "n1").expect("n1 must exist");
        assert_eq!(n1.get_label(), Some("Drive auto to work"));

        let multi = verts
            .iter()
            .find(|v| v.get_label() == Some("Multi\nline auto\nlabel"))
            .expect("multiline freeform bracket node must preserve `auto` text verbatim");
        assert!(multi.get_name().starts_with("n_multi_line_auto_label_"));

        let real_auto = verts
            .iter()
            .find(|v| v.get_name() == "real_auto_node")
            .expect("real_auto_node must exist");
        assert_eq!(real_auto.get_shape(), Some("auto"));
    }
}
