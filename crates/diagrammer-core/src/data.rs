//! Declarative `data { ... }` block parser and CSV / JSONPath projection engine.
//!
//! Supports:
//! - Inline node weights: `machinist 14.9%`, `a 10`, `[Sales] 62%`
//! - Inline edge weights: `enter > ad 700`, `ad > mobile 57%`, `mobile < ad 57%`
//! - External data loading: `load "local.json"`, `load "operators.csv"`, `load https://...`
//! - Row selection: `rows $.flows[*]` or `rows /flows`
//! - Zero-declaration CSV/JSON projection:
//!   `map name col 1`, `map value "Count"`, `map from $.source`, `map to $.target`,
//!   `map parent $.parent`, `map label $.label`, `map color $.color`
//! - Targeted mapping onto existing nodes:
//!   `map value $.nodes[*].score to a, b, c` (also supports single-letter ranges like `a-f, h`)

use serde_json::Value;

/// Parses a Diagrammer numeric weight token such as `10`, `50%`, `14.9%`, `@75%`, `@700`.
pub fn parse_weight_token(raw: &str) -> Option<(f64, bool)> {
    let s = raw.trim().strip_prefix('@').unwrap_or(raw.trim()).trim();
    if s.is_empty() {
        return None;
    }
    let (num_str, is_pct) = match s.strip_suffix('%') {
        Some(rest) => (rest.trim(), true),
        None => (s, false),
    };
    if num_str.is_empty() {
        return None;
    }
    let val = num_str.parse::<f64>().ok()?;
    if !val.is_finite() {
        return None;
    }
    Some((val, is_pct))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataRole {
    Name,
    Label,
    Value,
    Color,
    From,
    To,
    Parent,
    Group,
}

impl DataRole {
    fn from_str(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "name" | "id" | "node" => Some(Self::Name),
            "label" | "title" | "text" => Some(Self::Label),
            "value" | "weight" | "amount" | "size" | "count" => Some(Self::Value),
            "color" | "colour" | "fill" => Some(Self::Color),
            "from" | "source" | "src" => Some(Self::From),
            "to" | "target" | "dst" => Some(Self::To),
            "parent" => Some(Self::Parent),
            "group" | "category" => Some(Self::Group),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataSelector {
    /// 1-based CSV column index (`col 2` or `column 2`)
    CsvCol(usize),
    /// Named CSV column header or direct JSON object key (`"Function"`)
    FieldName(String),
    /// JSONPath (`$.a.b[*].c`) or XPath-style slash path (`/a/b[0]/c`)
    Path(String),
}

#[derive(Debug, Clone)]
pub enum DataDirective {
    Load(String),
    Rows(String),
    Map {
        role: DataRole,
        selector: DataSelector,
        targets: Vec<String>,
    },
    InlineNode {
        name: String,
        label: Option<String>,
        weight: f64,
        is_percent: bool,
    },
    InlineEdge {
        left: String,
        right: String,
        edge_type: String,
        weight: f64,
        is_percent: bool,
    },
}

/// Concrete graph mutation produced by evaluating a `data { ... }` block.
#[derive(Debug, Clone)]
pub enum DataMutation {
    SetNode {
        name: String,
        label: Option<String>,
        weight: Option<(f64, bool)>,
        color: Option<String>,
    },
    SetEdge {
        left: String,
        right: String,
        edge_type: String,
        label: Option<String>,
        weight: Option<(f64, bool)>,
        color: Option<String>,
    },
}

/// Minimal RFC-4180 CSV parser (zero external dependencies).
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' if field.is_empty() => in_quotes = true,
                ',' => {
                    current_row.push(field.trim().to_string());
                    field.clear();
                }
                '\r' => {}
                '\n' => {
                    current_row.push(field.trim().to_string());
                    field.clear();
                    if current_row.iter().any(|s| !s.is_empty()) {
                        rows.push(std::mem::take(&mut current_row));
                    } else {
                        current_row.clear();
                    }
                }
                _ => field.push(c),
            }
        }
    }
    if !field.is_empty() || !current_row.is_empty() {
        current_row.push(field.trim().to_string());
        if current_row.iter().any(|s| !s.is_empty()) {
            rows.push(current_row);
        }
    }
    rows
}

#[derive(Debug, Clone)]
enum PathSegment {
    Key(String),
    Index(usize),
    Wildcard,
}

fn parse_path_segments(path: &str) -> Vec<PathSegment> {
    let trimmed = path.trim();
    let stripped = trimmed
        .strip_prefix("$.")
        .or_else(|| trimmed.strip_prefix('$'))
        .or_else(|| trimmed.strip_prefix('/'))
        .unwrap_or(trimmed);

    let mut segs = Vec::new();
    let mut buf = String::new();
    let mut chars = stripped.chars().peekable();

    let flush_buf = |buf: &mut String, segs: &mut Vec<PathSegment>| {
        let s = buf.trim();
        if !s.is_empty() {
            if s == "*" {
                segs.push(PathSegment::Wildcard);
            } else if let Ok(idx) = s.parse::<usize>() {
                segs.push(PathSegment::Index(idx));
            } else {
                segs.push(PathSegment::Key(s.to_string()));
            }
        }
        buf.clear();
    };

    while let Some(c) = chars.next() {
        match c {
            '.' | '/' => flush_buf(&mut buf, &mut segs),
            '[' => {
                flush_buf(&mut buf, &mut segs);
                let mut inner = String::new();
                while let Some(ic) = chars.next() {
                    if ic == ']' {
                        break;
                    }
                    inner.push(ic);
                }
                let inner_t = inner.trim().trim_matches('"').trim_matches('\'');
                if inner_t == "*" || inner_t.is_empty() {
                    segs.push(PathSegment::Wildcard);
                } else if let Ok(idx) = inner_t.parse::<usize>() {
                    segs.push(PathSegment::Index(idx));
                } else {
                    segs.push(PathSegment::Key(inner_t.to_string()));
                }
            }
            _ => buf.push(c),
        }
    }
    flush_buf(&mut buf, &mut segs);
    segs
}

/// Evaluates a JSONPath (`$.a.b[*].c`) or XPath-style slash path (`/a/b[0]/c`)
/// against a `serde_json::Value`, returning all matched values in order.
pub fn eval_json_path<'a>(root: &'a Value, path: &str) -> Vec<&'a Value> {
    let segs = parse_path_segments(path);
    let mut current: Vec<&'a Value> = vec![root];
    for seg in segs {
        let mut next = Vec::new();
        for val in current {
            match (&seg, val) {
                (PathSegment::Key(k), Value::Object(map)) => {
                    if let Some(v) = map.get(k) {
                        next.push(v);
                    }
                }
                (PathSegment::Index(idx), Value::Array(arr)) => {
                    if let Some(v) = arr.get(*idx) {
                        next.push(v);
                    }
                }
                (PathSegment::Wildcard, Value::Array(arr)) => {
                    next.extend(arr.iter());
                }
                (PathSegment::Wildcard, Value::Object(map)) => {
                    next.extend(map.values());
                }
                _ => {}
            }
        }
        current = next;
    }
    current
}

fn value_to_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn value_to_weight(v: &Value) -> Option<(f64, bool)> {
    match v {
        Value::Number(n) => n.as_f64().map(|f| (f, false)),
        Value::String(s) => parse_weight_token(s),
        _ => None,
    }
}

fn expand_target_list(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in raw.split(|c: char| c == ',' || c.is_whitespace()) {
        let t = part.trim();
        if t.is_empty() {
            continue;
        }
        // Support single-char ASCII ranges like `a-f`
        if t.len() == 3 && t.as_bytes()[1] == b'-' {
            let start = t.as_bytes()[0];
            let end = t.as_bytes()[2];
            if start.is_ascii_alphabetic() && end.is_ascii_alphabetic() && start <= end {
                for b in start..=end {
                    out.push((b as char).to_string());
                }
                continue;
            }
        }
        out.push(t.to_string());
    }
    out
}

fn strip_quotes(s: &str) -> String {
    let t = s.trim();
    if (t.starts_with('"') && t.ends_with('"') && t.len() >= 2)
        || (t.starts_with('\'') && t.ends_with('\'') && t.len() >= 2)
    {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

fn parse_selector(raw: &str) -> Option<DataSelector> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("column ").or_else(|| lower.strip_prefix("col ")) {
        if let Ok(n) = rest.trim().parse::<usize>() {
            if n >= 1 {
                return Some(DataSelector::CsvCol(n));
            }
        }
    }
    if t.starts_with('$') || t.starts_with('/') {
        return Some(DataSelector::Path(t.to_string()));
    }
    Some(DataSelector::FieldName(strip_quotes(t)))
}

/// Parses the body lines of a `data { ... }` block into structured directives.
pub fn parse_data_lines(lines: &[&str]) -> Vec<DataDirective> {
    let mut directives = Vec::new();
    for raw_line in lines {
        // Strip inline `//` comment outside URLs (`http://`, `https://`)
        let line = strip_non_url_comment(raw_line).trim().trim_end_matches(';').trim();
        if line.is_empty() {
            continue;
        }

        let lower = line.to_ascii_lowercase();

        // 1. `load <path-or-url>`
        if lower.starts_with("load ") || lower.starts_with("load\t") {
            let rest = line[4..].trim();
            if !rest.is_empty() {
                directives.push(DataDirective::Load(strip_quotes(rest)));
            }
            continue;
        }

        // 2. `rows <path>`
        if lower.starts_with("rows ") || lower.starts_with("rows\t") {
            let rest = line[4..].trim();
            if !rest.is_empty() {
                directives.push(DataDirective::Rows(strip_quotes(rest)));
            }
            continue;
        }

        // 3. `map <role> <selector> [to <targets>]`
        if lower.starts_with("map ") || lower.starts_with("map\t") {
            let rest = line[3..].trim();
            let mut parts = rest.splitn(2, char::is_whitespace);
            if let (Some(role_tok), Some(after_role)) = (parts.next(), parts.next()) {
                if let Some(role) = DataRole::from_str(role_tok.trim()) {
                    let after_role = after_role.trim();
                    let (sel_part, targets) = if let Some(idx) = find_keyword_ci(after_role, " to ") {
                        (&after_role[..idx], expand_target_list(&after_role[idx + 4..]))
                    } else {
                        (after_role, Vec::new())
                    };
                    if let Some(selector) = parse_selector(sel_part) {
                        directives.push(DataDirective::Map {
                            role,
                            selector,
                            targets,
                        });
                    }
                }
            }
            continue;
        }

        // 4. Shorthand `csv column 2 map value` / `xpath /a/b map value a-f`
        if lower.starts_with("csv ") || lower.starts_with("xpath ") || lower.starts_with("jsonpath ") {
            if let Some(idx) = find_keyword_ci(line, " map ") {
                let left_sel = line[..idx]
                    .trim()
                    .trim_start_matches(|c: char| c.is_ascii_alphabetic())
                    .trim();
                let right_part = line[idx + 5..].trim();
                let mut rparts = right_part.splitn(2, char::is_whitespace);
                if let Some(role_tok) = rparts.next() {
                    if let Some(role) = DataRole::from_str(role_tok) {
                        let targets = rparts.next().map(expand_target_list).unwrap_or_default();
                        if let Some(selector) = parse_selector(left_sel) {
                            directives.push(DataDirective::Map {
                                role,
                                selector,
                                targets,
                            });
                            continue;
                        }
                    }
                }
            }
        }

        // 5. Inline edge weight: `enter > ad 700` or `mobile < ad 57%`
        if let Some(edge_dir) = parse_inline_edge_weight(line) {
            directives.push(edge_dir);
            continue;
        }

        // 6. Inline node weight: `machinist 14.9%` or `[Sales] 62%`
        if let Some(node_dir) = parse_inline_node_weight(line) {
            directives.push(node_dir);
        }
    }
    directives
}

fn strip_non_url_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'/' && bytes[i + 1] == b'/' {
            // Preserve `http://` or `https://`
            if i > 0 && bytes[i - 1] == b':' {
                i += 2;
                continue;
            }
            return &line[..i];
        }
        i += 1;
    }
    line
}

fn find_keyword_ci(haystack: &str, needle_lower: &str) -> Option<usize> {
    let lower = haystack.to_ascii_lowercase();
    lower.find(needle_lower)
}

fn parse_inline_edge_weight(line: &str) -> Option<DataDirective> {
    // Find operator token (`>`, `<`, `->`, `-->`, `=>`, etc.) outside `[...]`
    let mut in_bracket = false;
    let bytes = line.as_bytes();
    let mut op_start = None;
    let mut op_end = None;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'[' => in_bracket = true,
            b']' => in_bracket = false,
            b'>' | b'<' if !in_bracket => {
                // Expand left/right across edge chars
                let mut s = i;
                while s > 0 && matches!(bytes[s - 1], b'<' | b'-' | b'.' | b'=' | b'~' | b'*' | b'|') {
                    s -= 1;
                }
                let mut e = i + 1;
                while e < bytes.len() && matches!(bytes[e], b'>' | b'-' | b'.' | b'=' | b'~' | b'*' | b'|') {
                    e += 1;
                }
                op_start = Some(s);
                op_end = Some(e);
                break;
            }
            _ => {}
        }
        i += 1;
    }
    let (os, oe) = (op_start?, op_end?);
    let left_raw = line[..os].trim();
    let op = line[os..oe].trim().to_string();
    let rhs_raw = line[oe..].trim();
    if left_raw.is_empty() || rhs_raw.is_empty() {
        return None;
    }

    // Extract weight from the end of rhs_raw
    let last_ws = rhs_raw.rfind(char::is_whitespace)?;
    let right_raw = rhs_raw[..last_ws].trim();
    let weight_tok = rhs_raw[last_ws..].trim();
    let (weight, is_percent) = parse_weight_token(weight_tok)?;
    if right_raw.is_empty() {
        return None;
    }

    let (left, _) = resolve_inline_node_ident(left_raw);
    let (right, _) = resolve_inline_node_ident(right_raw);

    Some(DataDirective::InlineEdge {
        left,
        right,
        edge_type: op,
        weight,
        is_percent,
    })
}

fn parse_inline_node_weight(line: &str) -> Option<DataDirective> {
    let last_ws = line.rfind(char::is_whitespace)?;
    let node_raw = line[..last_ws].trim();
    let weight_tok = line[last_ws..].trim();
    let (weight, is_percent) = parse_weight_token(weight_tok)?;
    if node_raw.is_empty() {
        return None;
    }
    let (name, label) = resolve_inline_node_ident(node_raw);
    Some(DataDirective::InlineNode {
        name,
        label,
        weight,
        is_percent,
    })
}

fn resolve_inline_node_ident(raw: &str) -> (String, Option<String>) {
    let t = raw.trim();
    if t.starts_with('[') && t.ends_with(']') {
        let lbl = crate::builder::extract_bracket_label_text(t);
        let id = crate::builder::freeform_bracket_node_id(&lbl);
        (id, Some(lbl))
    } else if let Some(b_idx) = t.find('[') {
        if t.ends_with(']') {
            let id = t[..b_idx].trim().to_string();
            let lbl = crate::builder::extract_bracket_label_text(&t[b_idx..]);
            return (id, Some(lbl));
        }
        (t.to_string(), None)
    } else {
        (t.to_string(), None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineFormat {
    Json,
    Csv,
    Xml,
}

/// Extracts an optional inline `json { ... }`, `csv { ... }`, or `xml { ... }`
/// sub-block from a `data { ... }` body, and parses all remaining lines into directives.
pub fn parse_data_block_body(body: &str) -> (Vec<DataDirective>, Option<(InlineFormat, String)>) {
    let mut inline_payload: Option<(InlineFormat, String)> = None;
    let mut remaining = String::new();
    let bytes = body.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        // Skip leading whitespace on each segment to detect `json {`, `csv {`, `xml {`
        let line_start = i;
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        let kw_start = i;
        while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
            i += 1;
        }
        let kw = &body[kw_start..i];
        let fmt_opt = match kw.to_ascii_lowercase().as_str() {
            "json" => Some(InlineFormat::Json),
            "csv" => Some(InlineFormat::Csv),
            "xml" => Some(InlineFormat::Xml),
            _ => None,
        };

        if let Some(fmt) = fmt_opt {
            let mut j = i;
            while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t' || bytes[j] == b'\r' || bytes[j] == b'\n') {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'{' {
                // Find matching closing `}`
                let content_start = j + 1;
                let mut depth = 1usize;
                let mut k = content_start;
                let mut in_str = false;
                let mut escaped = false;
                while k < bytes.len() && depth > 0 {
                    let b = bytes[k];
                    if fmt == InlineFormat::Json {
                        if in_str {
                            if escaped {
                                escaped = false;
                            } else if b == b'\\' {
                                escaped = true;
                            } else if b == b'"' {
                                in_str = false;
                            }
                            k += 1;
                            continue;
                        } else if b == b'"' {
                            in_str = true;
                            k += 1;
                            continue;
                        }
                    }
                    if b == b'{' {
                        depth += 1;
                    } else if b == b'}' {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    k += 1;
                }
                if depth == 0 {
                    let inner = body[content_start..k].trim().to_string();
                    // For `json { "a": 1 }`, keep the outer `{ ... }` unless it already starts with `{` or `[`
                    let payload = if fmt == InlineFormat::Json
                        && !inner.starts_with('{')
                        && !inner.starts_with('[')
                    {
                        format!("{{{}}}", inner)
                    } else {
                        inner
                    };
                    inline_payload = Some((fmt, payload));
                    i = k + 1;
                    continue;
                }
            }
        }

        // Not an inline data sub-block: consume until end of line
        let mut line_end = i;
        while line_end < bytes.len() && bytes[line_end] != b'\n' {
            line_end += 1;
        }
        remaining.push_str(&body[line_start..line_end]);
        remaining.push('\n');
        i = if line_end < bytes.len() { line_end + 1 } else { line_end };
    }

    let lines: Vec<&str> = remaining.lines().collect();
    (parse_data_lines(&lines), inline_payload)
}

/// Minimal zero-dependency XML-to-JSON converter for declarative XPath projection.
/// Attributes become `"@attr": "val"`; repeated sibling tags become JSON arrays.
pub fn parse_xml_to_json(xml: &str) -> Option<Value> {
    let mut s = xml.trim();
    // Strip XML declaration `<?xml ...?>` and leading comments
    loop {
        s = s.trim_start();
        if let Some(rest) = s.strip_prefix("<?") {
            if let Some(end) = rest.find("?>") {
                s = &rest[end + 2..];
                continue;
            }
        }
        if let Some(rest) = s.strip_prefix("<!--") {
            if let Some(end) = rest.find("-->") {
                s = &rest[end + 3..];
                continue;
            }
        }
        break;
    }

    let mut pos = 0usize;
    let (tag, val) = parse_xml_element(s, &mut pos)?;
    let mut root = serde_json::Map::new();
    root.insert(tag, val);
    Some(Value::Object(root))
}

fn skip_xml_ws_and_comments(s: &str, pos: &mut usize) {
    let bytes = s.as_bytes();
    loop {
        while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
            *pos += 1;
        }
        if s[*pos..].starts_with("<!--") {
            if let Some(end) = s[*pos + 4..].find("-->") {
                *pos += 4 + end + 3;
                continue;
            }
        }
        break;
    }
}

fn parse_xml_element(s: &str, pos: &mut usize) -> Option<(String, Value)> {
    skip_xml_ws_and_comments(s, pos);
    if !s[*pos..].starts_with('<') || s[*pos..].starts_with("</") {
        return None;
    }
    *pos += 1; // skip `<`
    let name_start = *pos;
    let bytes = s.as_bytes();
    while *pos < bytes.len()
        && !bytes[*pos].is_ascii_whitespace()
        && bytes[*pos] != b'>'
        && bytes[*pos] != b'/'
    {
        *pos += 1;
    }
    let tag_name = s[name_start..*pos].to_string();
    if tag_name.is_empty() {
        return None;
    }

    let mut map = serde_json::Map::new();
    // Parse attributes
    loop {
        while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
            *pos += 1;
        }
        if *pos >= bytes.len() || bytes[*pos] == b'>' || bytes[*pos] == b'/' {
            break;
        }
        let attr_start = *pos;
        while *pos < bytes.len()
            && !bytes[*pos].is_ascii_whitespace()
            && bytes[*pos] != b'='
            && bytes[*pos] != b'>'
            && bytes[*pos] != b'/'
        {
            *pos += 1;
        }
        let attr_name = s[attr_start..*pos].to_string();
        while *pos < bytes.len() && (bytes[*pos].is_ascii_whitespace() || bytes[*pos] == b'=') {
            *pos += 1;
        }
        if *pos < bytes.len() && (bytes[*pos] == b'"' || bytes[*pos] == b'\'') {
            let quote = bytes[*pos];
            *pos += 1;
            let val_start = *pos;
            while *pos < bytes.len() && bytes[*pos] != quote {
                *pos += 1;
            }
            let attr_val = s[val_start..*pos].to_string();
            if *pos < bytes.len() {
                *pos += 1;
            }
            map.insert(format!("@{}", attr_name), Value::String(attr_val));
        }
    }

    // Self-closing `<tag ... />`
    if s[*pos..].starts_with("/>") {
        *pos += 2;
        return Some((tag_name, Value::Object(map)));
    }
    if *pos < bytes.len() && bytes[*pos] == b'>' {
        *pos += 1;
    }

    // Parse children or text until `</tag>`
    let mut text_buf = String::new();
    let mut has_children = false;
    loop {
        skip_xml_ws_and_comments(s, pos);
        if *pos >= bytes.len() {
            break;
        }
        if s[*pos..].starts_with("</") {
            if let Some(gt) = s[*pos..].find('>') {
                *pos += gt + 1;
            }
            break;
        }
        if s[*pos..].starts_with('<') {
            if let Some((child_tag, child_val)) = parse_xml_element(s, pos) {
                has_children = true;
                match map.get_mut(&child_tag) {
                    Some(Value::Array(arr)) => arr.push(child_val),
                    Some(existing) => {
                        let prev = existing.take();
                        *existing = Value::Array(vec![prev, child_val]);
                    }
                    None => {
                        map.insert(child_tag, child_val);
                    }
                }
            } else {
                break;
            }
        } else {
            let t_start = *pos;
            while *pos < bytes.len() && bytes[*pos] != b'<' {
                *pos += 1;
            }
            text_buf.push_str(&s[t_start..*pos]);
        }
    }

    let trimmed_text = text_buf.trim();
    if !has_children && map.is_empty() {
        return Some((tag_name, Value::String(trimmed_text.to_string())));
    }
    if !trimmed_text.is_empty() {
        map.insert("#text".to_string(), Value::String(trimmed_text.to_string()));
    }
    Some((tag_name, Value::Object(map)))
}

/// Executes parsed `DataDirective`s against loaded external or inline content (JSON, CSV, or XML)
/// and returns concrete `DataMutation`s to apply onto `GraphCanvas`.
pub fn evaluate_data_directives(
    directives: &[DataDirective],
    loaded_content: Option<(&str, &str)>, // (source_name, raw_text)
) -> Vec<DataMutation> {
    let mut mutations = Vec::new();
    let mut rows_path: Option<&str> = None;
    let mut maps: Vec<(&DataRole, &DataSelector, &[String])> = Vec::new();

    for d in directives {
        match d {
            DataDirective::Rows(p) => rows_path = Some(p.as_str()),
            DataDirective::Map {
                role,
                selector,
                targets,
            } => maps.push((role, selector, targets.as_slice())),
            DataDirective::InlineNode {
                name,
                label,
                weight,
                is_percent,
            } => {
                mutations.push(DataMutation::SetNode {
                    name: name.clone(),
                    label: label.clone(),
                    weight: Some((*weight, *is_percent)),
                    color: None,
                });
            }
            DataDirective::InlineEdge {
                left,
                right,
                edge_type,
                weight,
                is_percent,
            } => {
                mutations.push(DataMutation::SetEdge {
                    left: left.clone(),
                    right: right.clone(),
                    edge_type: edge_type.clone(),
                    label: None,
                    weight: Some((*weight, *is_percent)),
                    color: None,
                });
            }
            DataDirective::Load(_) => {}
        }
    }

    let Some((src_name, raw_text)) = loaded_content else {
        return mutations;
    };

    let trimmed = raw_text.trim_start();
    let lower_src = src_name.to_ascii_lowercase();
    let is_xml = lower_src.ends_with(".xml") || trimmed.starts_with('<');
    let is_json = !is_xml
        && (lower_src.ends_with(".json") || trimmed.starts_with('{') || trimmed.starts_with('['));

    if is_xml {
        if let Some(xml_val) = parse_xml_to_json(raw_text) {
            apply_json_data(&xml_val, rows_path, &maps, &mut mutations);
        }
    } else if is_json {
        if let Ok(json_val) = serde_json::from_str::<Value>(raw_text) {
            apply_json_data(&json_val, rows_path, &maps, &mut mutations);
        }
    } else {
        let csv_rows = parse_csv(raw_text);
        apply_csv_data(&csv_rows, &maps, &mut mutations);
    }

    mutations
}

fn apply_json_data(
    root: &Value,
    rows_path: Option<&str>,
    maps: &[(&DataRole, &DataSelector, &[String])],
    mutations: &mut Vec<DataMutation>,
) {
    // 1. Default convention when no `map` directives are provided:
    //    `{ "nodes": { "a": 10, "b": "50%" }, "edges": [{ "from": "a", "to": "b", "value": 700 }] }`
    if maps.is_empty() {
        if let Some(nodes_obj) = root.get("nodes").and_then(|v| v.as_object()) {
            for (k, v) in nodes_obj {
                if let Some(w) = value_to_weight(v) {
                    mutations.push(DataMutation::SetNode {
                        name: k.clone(),
                        label: None,
                        weight: Some(w),
                        color: None,
                    });
                } else if let Some(obj) = v.as_object() {
                    let w = obj.get("value").or_else(|| obj.get("weight")).and_then(value_to_weight);
                    let lbl = obj.get("label").and_then(value_to_string);
                    let clr = obj.get("color").and_then(value_to_string);
                    mutations.push(DataMutation::SetNode {
                        name: k.clone(),
                        label: lbl,
                        weight: w,
                        color: clr,
                    });
                }
            }
        }
        if let Some(edges_arr) = root.get("edges").and_then(|v| v.as_array()) {
            for item in edges_arr {
                let from = item.get("from").or_else(|| item.get("source")).and_then(value_to_string);
                let to = item.get("to").or_else(|| item.get("target")).and_then(value_to_string);
                let weight = item.get("value").or_else(|| item.get("weight")).and_then(value_to_weight);
                let label = item.get("label").and_then(value_to_string);
                let color = item.get("color").and_then(value_to_string);
                if let (Some(l), Some(r)) = (from, to) {
                    mutations.push(DataMutation::SetEdge {
                        left: l,
                        right: r,
                        edge_type: ">".to_string(),
                        label,
                        weight,
                        color,
                    });
                }
            }
        }
        // Flat `{ "machinist": 14.9, "welder": 15.0 }`
        if root.get("nodes").is_none() && root.get("edges").is_none() {
            if let Some(map) = root.as_object() {
                for (k, v) in map {
                    if let Some(w) = value_to_weight(v) {
                        mutations.push(DataMutation::SetNode {
                            name: k.clone(),
                            label: None,
                            weight: Some(w),
                            color: None,
                        });
                    }
                }
            }
        }
        return;
    }

    // 2. Targeted maps (`map value $.nodes[*].score to a, b, c`)
    let mut has_untargeted = false;
    for &(role, selector, targets) in maps {
        if targets.is_empty() {
            has_untargeted = true;
            continue;
        }
        let values: Vec<&Value> = match selector {
            DataSelector::Path(p) => eval_json_path(root, p),
            DataSelector::FieldName(k) => root.get(k).into_iter().collect(),
            DataSelector::CsvCol(_) => Vec::new(),
        };
        for (idx, target) in targets.iter().enumerate() {
            let Some(v) = values.get(idx) else { break };
            match role {
                DataRole::Value => {
                    if let Some(w) = value_to_weight(v) {
                        mutations.push(DataMutation::SetNode {
                            name: target.clone(),
                            label: None,
                            weight: Some(w),
                            color: None,
                        });
                    }
                }
                DataRole::Label | DataRole::Name => {
                    if let Some(lbl) = value_to_string(v) {
                        mutations.push(DataMutation::SetNode {
                            name: target.clone(),
                            label: Some(lbl),
                            weight: None,
                            color: None,
                        });
                    }
                }
                DataRole::Color => {
                    if let Some(clr) = value_to_string(v) {
                        mutations.push(DataMutation::SetNode {
                            name: target.clone(),
                            label: None,
                            weight: None,
                            color: Some(clr),
                        });
                    }
                }
                _ => {}
            }
        }
    }

    if !has_untargeted {
        return;
    }

    // 3. Row-based projection (`rows $.flows[*]` or root array `[...]`)
    let row_vals: Vec<&Value> = if let Some(rp) = rows_path {
        let found = eval_json_path(root, rp);
        // If `rows /flows` returned a single Array value, unpack its elements
        if found.len() == 1 {
            if let Some(arr) = found[0].as_array() {
                arr.iter().collect()
            } else {
                found
            }
        } else {
            found
        }
    } else if let Some(arr) = root.as_array() {
        arr.iter().collect()
    } else {
        vec![root]
    };

    for (row_idx, row) in row_vals.iter().enumerate() {
        let mut name: Option<String> = None;
        let mut label: Option<String> = None;
        let mut weight: Option<(f64, bool)> = None;
        let mut color: Option<String> = None;
        let mut from: Option<String> = None;
        let mut to: Option<String> = None;
        let mut parent: Option<String> = None;

        for &(role, selector, targets) in maps {
            if !targets.is_empty() {
                continue;
            }
            let val_opt: Option<&Value> = match selector {
                DataSelector::Path(p) => eval_json_path(row, p).into_iter().next(),
                DataSelector::FieldName(k) => row.get(k),
                DataSelector::CsvCol(c) => row.as_array().and_then(|a| a.get(c.saturating_sub(1))),
            };
            let Some(v) = val_opt else { continue };
            match role {
                DataRole::Name => name = value_to_string(v),
                DataRole::Label => label = value_to_string(v),
                DataRole::Value => weight = value_to_weight(v),
                DataRole::Color => color = value_to_string(v),
                DataRole::From => from = value_to_string(v),
                DataRole::To => to = value_to_string(v),
                DataRole::Parent => parent = value_to_string(v),
                DataRole::Group => {}
            }
        }

        emit_projected_row(row_idx, name, label, weight, color, from, to, parent, mutations);
    }
}

fn apply_csv_data(
    rows: &[Vec<String>],
    maps: &[(&DataRole, &DataSelector, &[String])],
    mutations: &mut Vec<DataMutation>,
) {
    if rows.is_empty() {
        return;
    }

    // Detect whether row 0 is a header row (either any FieldName selector matches it, or col 2 isn't numeric while row 1 is)
    let header_row = &rows[0];
    let uses_named_header = maps.iter().any(|(_, sel, _)| matches!(sel, DataSelector::FieldName(_)));
    let first_looks_like_header = uses_named_header
        || (rows.len() >= 2
            && header_row.iter().all(|cell| parse_weight_token(cell).is_none())
            && rows[1].iter().any(|cell| parse_weight_token(cell).is_some()));

    let data_start = if first_looks_like_header { 1 } else { 0 };
    let data_rows = &rows[data_start..];

    let resolve_col = |sel: &DataSelector| -> Option<usize> {
        match sel {
            DataSelector::CsvCol(c) => c.checked_sub(1),
            DataSelector::FieldName(name) => header_row
                .iter()
                .position(|h| h.eq_ignore_ascii_case(name)),
            DataSelector::Path(_) => None,
        }
    };

    // Default convention when no `map` directives are provided:
    // 2 columns -> (name, value); 3 columns -> (from, to, value)
    if maps.is_empty() {
        for (idx, row) in data_rows.iter().enumerate() {
            if row.len() >= 3 && parse_weight_token(&row[2]).is_some() {
                emit_projected_row(
                    idx,
                    None,
                    row.get(3).filter(|s| !s.is_empty()).cloned(),
                    parse_weight_token(&row[2]),
                    None,
                    Some(row[0].clone()),
                    Some(row[1].clone()),
                    None,
                    mutations,
                );
            } else if row.len() >= 2 {
                emit_projected_row(
                    idx,
                    Some(row[0].clone()),
                    None,
                    parse_weight_token(&row[1]),
                    row.get(2).filter(|s| s.starts_with('#')).cloned(),
                    None,
                    None,
                    None,
                    mutations,
                );
            }
        }
        return;
    }

    for (row_idx, row) in data_rows.iter().enumerate() {
        let mut name: Option<String> = None;
        let mut label: Option<String> = None;
        let mut weight: Option<(f64, bool)> = None;
        let mut color: Option<String> = None;
        let mut from: Option<String> = None;
        let mut to: Option<String> = None;
        let mut parent: Option<String> = None;

        for &(role, selector, targets) in maps {
            let Some(col_idx) = resolve_col(selector) else { continue };
            let Some(cell) = row.get(col_idx) else { continue };
            if !targets.is_empty() {
                if let Some(target) = targets.get(row_idx) {
                    if *role == DataRole::Value {
                        if let Some(w) = parse_weight_token(cell) {
                            mutations.push(DataMutation::SetNode {
                                name: target.clone(),
                                label: None,
                                weight: Some(w),
                                color: None,
                            });
                        }
                    } else if *role == DataRole::Label || *role == DataRole::Name {
                        mutations.push(DataMutation::SetNode {
                            name: target.clone(),
                            label: Some(cell.clone()),
                            weight: None,
                            color: None,
                        });
                    }
                }
                continue;
            }
            match role {
                DataRole::Name => name = Some(cell.clone()),
                DataRole::Label => label = Some(cell.clone()),
                DataRole::Value => weight = parse_weight_token(cell),
                DataRole::Color => color = Some(cell.clone()),
                DataRole::From => from = Some(cell.clone()),
                DataRole::To => to = Some(cell.clone()),
                DataRole::Parent => parent = Some(cell.clone()),
                DataRole::Group => {}
            }
        }

        emit_projected_row(row_idx, name, label, weight, color, from, to, parent, mutations);
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_projected_row(
    row_idx: usize,
    name: Option<String>,
    label: Option<String>,
    weight: Option<(f64, bool)>,
    color: Option<String>,
    from: Option<String>,
    to: Option<String>,
    parent: Option<String>,
    mutations: &mut Vec<DataMutation>,
) {
    if let (Some(l), Some(r)) = (from, to) {
        let (lid, llbl) = sanitize_projected_id(&l);
        let (rid, rlbl) = sanitize_projected_id(&r);
        if let Some(lbl) = llbl {
            mutations.push(DataMutation::SetNode { name: lid.clone(), label: Some(lbl), weight: None, color: None });
        }
        if let Some(lbl) = rlbl {
            mutations.push(DataMutation::SetNode { name: rid.clone(), label: Some(lbl), weight: None, color: None });
        }
        mutations.push(DataMutation::SetEdge {
            left: lid,
            right: rid,
            edge_type: ">".to_string(),
            label,
            weight,
            color,
        });
    } else if let (Some(p), Some(n)) = (parent, name.clone()) {
        let (pid, plbl) = sanitize_projected_id(&p);
        let (nid, nlbl) = sanitize_projected_id(&n);
        if let Some(lbl) = plbl {
            mutations.push(DataMutation::SetNode { name: pid.clone(), label: Some(lbl), weight: None, color: None });
        }
        mutations.push(DataMutation::SetNode {
            name: nid.clone(),
            label: label.or(nlbl),
            weight,
            color: color.clone(),
        });
        if !pid.is_empty() {
            mutations.push(DataMutation::SetEdge {
                left: pid,
                right: nid,
                edge_type: ">".to_string(),
                label: None,
                weight,
                color,
            });
        }
    } else if let Some(n) = name.or_else(|| label.clone()) {
        let (nid, auto_lbl) = sanitize_projected_id(&n);
        mutations.push(DataMutation::SetNode {
            name: nid,
            label: label.or(auto_lbl),
            weight,
            color,
        });
    } else if weight.is_some() {
        mutations.push(DataMutation::SetNode {
            name: format!("row_{}", row_idx + 1),
            label,
            weight,
            color,
        });
    }
}

/// Keeps clean identifier names verbatim (`machinist`) and turns freeform labels
/// with spaces/punctuation (`Forklift Operators`) into deterministic IDs + visual labels.
fn sanitize_projected_id(raw: &str) -> (String, Option<String>) {
    let t = raw.trim();
    if t.is_empty() {
        return (String::new(), None);
    }
    let is_simple_ident = t
        .chars()
        .next()
        .map(|c| c.is_ascii_alphabetic() || c == '!')
        .unwrap_or(false)
        && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '!');
    if is_simple_ident {
        (t.to_string(), None)
    } else {
        (crate::builder::freeform_bracket_node_id(t), Some(t.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use crate::builder::AstBuilder;
    use crate::cst::CstDocument;
    use std::collections::HashMap;

    #[test]
    fn test_inline_weights_and_sankey_generation() {
        let input = concat!(
            "visualizer sankey\n",
            "a 10 > (c 100, d 50%)\n",
            "enter > (ad 700, search 200, linkclick 100)\n",
            "mobile < (ad 57%, search 25%, linkclick 75%)\n",
            "desktop < (ad 43%, search 75%, linkclick 25%)\n",
        );

        let cst = CstDocument::parse(input).expect("CST parse failed");
        assert_eq!(cst.to_diagrammer(), input, "CST must roundtrip inline weights byte-for-byte");

        let canvas = cst.desugar_to_canvas().expect("desugar failed");
        let verts = canvas.get_flattened_vertices();
        let a = verts.iter().find(|v| v.get_name() == "a").unwrap();
        assert_eq!(a.get_weight(), Some(10.0));

        let edges = canvas.get_edges();
        let ac = edges.iter().find(|e| e.left == "a" && e.right == "c").unwrap();
        assert_eq!(ac.weight, Some(100.0));
        assert_eq!(ac.weight_is_percent, None);

        let ad_edge = edges.iter().find(|e| e.left == "a" && e.right == "d").unwrap();
        assert_eq!(ad_edge.weight, Some(50.0));
        assert_eq!(ad_edge.weight_is_percent, Some(true));

        // Sankey generator computes exact 399 (57% of 700) and 301 (43% of 700)
        let sankey_json = crate::generators::make_generator("sankey_json").unwrap().generate(&canvas);
        assert!(sankey_json.contains("\"value\": 399") || sankey_json.contains("\"value\":399"), "Sankey:\n{}", sankey_json);
        assert!(sankey_json.contains("\"value\": 301") || sankey_json.contains("\"value\":301"), "Sankey:\n{}", sankey_json);
    }

    #[test]
    fn test_data_block_inline_csv_and_jsonpath_projection() {
        // 1. Inline data block + CST verbatim roundtrip
        let inline_input = concat!(
            "a > b\n",
            "data {\n",
            "    a 10\n",
            "    b 20\n",
            "    a > b 700\n",
            "}\n",
        );
        let cst = CstDocument::parse(inline_input).expect("CST parse failed");
        assert_eq!(cst.to_diagrammer(), inline_input);
        let canvas = cst.desugar_to_canvas().expect("desugar failed");
        assert_eq!(canvas.get_flattened_vertices().iter().find(|v| v.get_name() == "a").unwrap().get_weight(), Some(10.0));
        assert_eq!(canvas.get_edges()[0].weight, Some(700.0));

        // 2. Zero-declaration CSV projection
        let mut files = HashMap::new();
        files.insert(
            "operators.csv".to_string(),
            "Function,Count,Color\nMachinist,14.9%,#4f81bd\nForklift Operators,26.4%,#ff8559\n".to_string(),
        );
        let csv_src = concat!(
            "data {\n",
            "    load \"operators.csv\"\n",
            "    map name col 1\n",
            "    map value col 2\n",
            "    map color col 3\n",
            "}\n",
        );
        let csv_canvas = AstBuilder::new()
            .with_logical_files(files.clone())
            .build(csv_src)
            .expect("CSV data block should parse");
        let csv_verts = csv_canvas.get_flattened_vertices();
        assert_eq!(csv_verts.len(), 2);
        let mach = csv_verts.iter().find(|v| v.get_name() == "Machinist").unwrap();
        assert_eq!(mach.get_weight(), Some(14.9));
        assert!(mach.get_weight_is_percent());
        assert_eq!(mach.get_color(), Some("#4f81bd"));
        let fork = csv_verts.iter().find(|v| v.get_label() == Some("Forklift Operators")).unwrap();
        assert_eq!(fork.get_weight(), Some(26.4));

        // 3. Zero-declaration JSONPath projection + targeted range mapping
        files.insert(
            "flows.json".to_string(),
            r#"{"flows":[{"source":"Alfa","target":"Bravo","users":42},{"source":"Bravo","target":"Charlie","users":28}],"scores":[11,22,33]}"#.to_string(),
        );
        let json_src = concat!(
            "a\nb\nc\n",
            "data {\n",
            "    load \"flows.json\"\n",
            "    rows $.flows[*]\n",
            "    map from $.source\n",
            "    map to $.target\n",
            "    map value $.users\n",
            "    map value $.scores[*] to a-c\n",
            "}\n",
        );
        let json_canvas = AstBuilder::new()
            .with_logical_files(files)
            .build(json_src)
            .expect("JSONPath data block should parse");
        let j_edges = json_canvas.get_edges();
        assert_eq!(j_edges.len(), 2);
        assert_eq!(j_edges[0].left, "Alfa");
        assert_eq!(j_edges[0].right, "Bravo");
        assert_eq!(j_edges[0].weight, Some(42.0));
        let j_verts = json_canvas.get_flattened_vertices();
        assert_eq!(j_verts.iter().find(|v| v.get_name() == "a").unwrap().get_weight(), Some(11.0));
        assert_eq!(j_verts.iter().find(|v| v.get_name() == "b").unwrap().get_weight(), Some(22.0));
        assert_eq!(j_verts.iter().find(|v| v.get_name() == "c").unwrap().get_weight(), Some(33.0));
    }

    #[test]
    fn test_sankey_inline_weights_csv_json_and_xml_examples() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/test_inputs");
        for fname in ["sankey_weights.txt", "sankey_csv.txt", "sankey_json.txt", "sankey_xml.txt"] {
            let src = std::fs::read_to_string(base.join(fname))
                .unwrap_or_else(|e| panic!("Missing fixture {}: {}", fname, e));
            let cst = CstDocument::parse(&src)
                .unwrap_or_else(|e| panic!("CST parse failed for {}: {}", fname, e));
            assert_eq!(cst.to_diagrammer(), src, "CST verbatim roundtrip failed for {}", fname);

            let canvas = cst.desugar_to_canvas()
                .unwrap_or_else(|e| panic!("Desugar failed for {}: {}", fname, e));
            let sankey_str = crate::generators::make_generator("sankey_json")
                .unwrap()
                .generate(&canvas);
            let doc: serde_json::Value = serde_json::from_str(&sankey_str)
                .unwrap_or_else(|e| panic!("Invalid Sankey JSON for {}: {}", fname, e));
            let nodes = doc.get("nodes").and_then(|v| v.as_array()).expect("nodes array missing");
            let links = doc.get("links").and_then(|v| v.as_array()).expect("links array missing");
            assert_eq!(nodes.len(), 14, "{} should produce all 14 Sankey nodes, got {:?}", fname, nodes);
            assert_eq!(links.len(), 21, "{} should produce all 21 Sankey links, got {}", fname, links.len());
            for link in links {
                let s = link.get("source").and_then(|v| v.as_u64()).unwrap();
                let t = link.get("target").and_then(|v| v.as_u64()).unwrap();
                let val = link.get("value").and_then(|v| v.as_f64()).unwrap_or(0.0);
                assert_ne!(s, t, "{} produced circular self-loop link {:?}", fname, link);
                assert!(val > 0.0, "{} produced non-positive link value {:?}", fname, link);
            }
            assert!(
                links.iter().any(|l| l.get("value").and_then(|v| v.as_f64()) == Some(700.0)),
                "{} must include 700 enter->ad link",
                fname
            );
            assert!(
                links.iter().any(|l| l.get("value").and_then(|v| v.as_f64()) == Some(399.0)),
                "{} must include 399 ad->mobile link",
                fname
            );
        }
    }
}
