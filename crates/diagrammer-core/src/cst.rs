//! Tier 1 Concrete Syntax Tree (CST) for the Diagrammer language.
//!
//! Unlike the Tier 2 Desugared CST ([`crate::ast::GraphCanvas`], which splays
//! fan-outs, Cartesian lists, and chained expressions into flat pairwise edges
//! for layout engines and 3rd-party backends), [`CstDocument`] is a **full
//! verbatim Concrete Syntax Tree**:
//!
//! - Preserves exact whitespace trivia (spaces, tabs, `\r\n` vs `\n`, blank lines, alignment)
//! - Preserves every `// ...` comment verbatim at its exact position
//! - Preserves fan-outs & nested chains (`a > (b, c, d)`, `b > (c > d, e > f) > z`)
//! - Preserves Cartesian lists (`a, b > c, d > e`), groups (`{...}` / `group ... group end`),
//!   `layout { ... }`, `theme { ... }`, `define`, `include`, `if`/`while`/`do..until`, and variables
//! - Guarantees byte-for-byte roundtrip (`CstDocument::parse(src)?.to_diagrammer() == src`)
//!   while supporting surgical structural edits (rename, splice edge, append edge, layout updates)
//!   that leave all untouched bytes verbatim.

use std::collections::HashMap;
use std::path::PathBuf;

use pest::iterators::Pair;
use pest::Parser;
use serde::{Deserialize, Serialize};

use crate::ast::{CompassWall, GraphCanvas, LayoutConstraint, OrderRelation};
use crate::builder::{preprocess_custom_shapes, AstBuilder};
use crate::{DiagrammerParser, Rule};

/// Top-level Tier 1 full-verbatim Concrete Syntax Tree (`CstDocument`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CstDocument {
    #[serde(rename = "__PSEUDOTYPE", default = "default_cst_pseudotype")]
    pub pseudo_type: String,
    #[serde(default = "default_indent", skip_serializing_if = "is_default_indent")]
    pub indent: String,
    #[serde(default = "default_eol", skip_serializing_if = "is_default_eol")]
    pub eol: String,
    pub statements: Vec<CstStatement>,
}

impl Default for CstDocument {
    fn default() -> Self {
        Self {
            pseudo_type: default_cst_pseudotype(),
            indent: default_indent(),
            eol: default_eol(),
            statements: Vec::new(),
        }
    }
}

fn default_cst_pseudotype() -> String {
    "CstDocument".to_string()
}

fn default_indent() -> String {
    "    ".to_string()
}

fn is_default_indent(s: &str) -> bool {
    s == "    "
}

fn default_eol() -> String {
    "\n".to_string()
}

fn is_default_eol(s: &str) -> bool {
    s == "\n"
}

fn strip_custom_shape_marker(s: &str) -> String {
    if s.contains("__custom_shape__") {
        s.replace("__custom_shape__", "")
    } else {
        s.to_string()
    }
}

/// Item inside a `theme { ... }` block (property, verbatim whitespace, or comment).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CstThemeItem {
    Property {
        key: String,
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raw: Option<String>,
    },
    Whitespace {
        raw: String,
    },
    Comment {
        text: String,
    },
}

/// Item inside a `layout { ... }` block (property, constraint, verbatim whitespace, or comment).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CstLayoutItem {
    Property {
        key: String,
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raw: Option<String>,
    },
    Constraint {
        constraint: LayoutConstraint,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raw: Option<String>,
    },
    Whitespace {
        raw: String,
    },
    Comment {
        text: String,
    },
}

/// Explicit loop discriminator in CST.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CstLoopKind {
    While,
    DoUntil,
}

/// A single vertex reference/declaration with all syntactic modifiers and exact verbatim token text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CstVertexSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inline_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    pub name: String,
    /// Inline visual label inside `[...]` (`id[Visual Text]` or freeform `[Visual Text]`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bracket_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compass: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<String>,
    /// Exact verbatim separator (`,`, `, `, `, \n  `, etc.) before this item when inside a `List`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sep_before: Option<String>,
    /// Exact verbatim token text from source (self-validated against structured fields on emit).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<String>,
}

impl CstVertexSpec {
    pub fn simple(name: impl Into<String>) -> Self {
        Self {
            inline_label: None,
            style: None,
            shape: None,
            name: name.into(),
            bracket_label: None,
            compass: None,
            color: None,
            image: None,
            weight: None,
            sep_before: None,
            raw: None,
        }
    }

    fn fields_match(&self, other: &Self) -> bool {
        self.inline_label == other.inline_label
            && self.style == other.style
            && self.shape == other.shape
            && self.name == other.name
            && self.bracket_label == other.bracket_label
            && self.compass == other.compass
            && self.color == other.color
            && self.image == other.image
            && self.weight == other.weight
    }

    pub fn to_diagrammer(&self) -> String {
        if let Some(ref raw) = self.raw {
            if vertex_spec_raw_matches(self, raw) {
                return raw.clone();
            }
        }
        let mut s = String::new();
        if let Some(ref lbl) = self.inline_label {
            s.push_str(lbl);
            s.push(' ');
        }
        if let Some(ref st) = self.style {
            s.push_str(st);
            s.push(' ');
        }
        if let Some(ref sh) = self.shape {
            s.push_str(sh);
            s.push(' ');
        }
        s.push_str(&self.name);
        if let Some(ref bl) = self.bracket_label {
            s.push('[');
            s.push_str(&bl.replace(']', "\\]"));
            s.push(']');
        }
        if let Some(ref comp) = self.compass {
            s.push_str(comp);
        }
        if let Some(ref clr) = self.color {
            s.push(' ');
            s.push_str(clr);
        }
        if let Some(ref img) = self.image {
            s.push(' ');
            s.push_str(img);
        }
        if let Some(ref w) = self.weight {
            s.push(' ');
            s.push_str(w);
        }
        s
    }
}

/// An edge operator connector with optional tail/head labels, compass ports, color, weight, and verbatim text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CstConnector {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tail_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lcompass: Option<String>,
    pub operator: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rcompass: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inline_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<String>,
}

impl CstConnector {
    pub fn simple(op: impl Into<String>) -> Self {
        Self {
            tail_label: None,
            lcompass: None,
            operator: op.into(),
            rcompass: None,
            color: None,
            weight: None,
            inline_label: None,
            raw: None,
        }
    }

    fn fields_match(&self, other: &Self) -> bool {
        self.tail_label == other.tail_label
            && self.lcompass == other.lcompass
            && self.operator == other.operator
            && self.rcompass == other.rcompass
            && self.color == other.color
            && self.weight == other.weight
            && self.inline_label == other.inline_label
    }

    pub fn to_diagrammer(&self) -> String {
        if let Some(ref raw) = self.raw {
            if connector_raw_matches(self, raw) {
                return raw.clone();
            }
        }
        let mut s = String::new();
        if let Some(ref tl) = self.tail_label {
            s.push_str(tl);
            s.push(' ');
        }
        if let Some(ref lc) = self.lcompass {
            s.push_str(lc);
        }
        s.push_str(&self.operator);
        if let Some(ref rc) = self.rcompass {
            s.push_str(rc);
        }
        if let Some(ref clr) = self.color {
            s.push(' ');
            s.push_str(clr);
        }
        if let Some(ref w) = self.weight {
            s.push(' ');
            s.push_str(w);
        }
        if let Some(ref lbl) = self.inline_label {
            s.push(' ');
            s.push_str(lbl);
        }
        s
    }
}

/// A composable target in a chain or declaration: single vertex, comma list, or parenthesized inner graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum CstTarget {
    Item(CstVertexSpec),
    List(Vec<CstVertexSpec>),
    InnerGraph(Vec<CstStatement>),
}

impl CstTarget {
    pub fn to_diagrammer(&self) -> String {
        self.to_diagrammer_ctx(0, "    ", "\n")
    }

    pub fn to_diagrammer_ctx(&self, depth: usize, indent_unit: &str, eol: &str) -> String {
        match self {
            CstTarget::Item(v) => v.to_diagrammer(),
            CstTarget::List(items) => {
                let mut out = String::new();
                for (idx, item) in items.iter().enumerate() {
                    if idx > 0 {
                        if let Some(ref sep) = item.sep_before {
                            out.push_str(sep);
                        } else {
                            out.push_str(", ");
                        }
                    }
                    out.push_str(&item.to_diagrammer());
                }
                out
            }
            CstTarget::InnerGraph(stmts) => {
                let has_explicit_ws = stmts
                    .iter()
                    .any(|st| matches!(st, CstStatement::Whitespace { .. }));
                let mut buf = String::from("(");
                if has_explicit_ws {
                    write_stmts_verbatim(stmts, depth + 1, indent_unit, eol, false, &mut buf);
                } else {
                    // Programmatically constructed InnerGraph without explicit whitespace nodes
                    let has_comment = stmts
                        .iter()
                        .any(|st| matches!(st, CstStatement::Comment { .. }));
                    if !has_comment && stmts.len() <= 1 {
                        for st in stmts {
                            st.write_self(depth + 1, indent_unit, eol, &mut buf);
                        }
                    } else {
                        buf.push_str(eol);
                        let inner_pad = indent_unit.repeat(depth + 1);
                        for st in stmts {
                            buf.push_str(&inner_pad);
                            st.write_self(depth + 1, indent_unit, eol, &mut buf);
                            buf.push_str(eol);
                        }
                        buf.push_str(&indent_unit.repeat(depth));
                    }
                }
                buf.push(')');
                buf
            }
        }
    }

    fn has_parsed_raw(&self) -> bool {
        match self {
            CstTarget::Item(v) => v.raw.is_some(),
            CstTarget::List(items) => items.iter().any(|v| v.raw.is_some()),
            CstTarget::InnerGraph(stmts) => stmts.iter().any(|s| s.has_parsed_raw()),
        }
    }

    pub fn rename_target(&mut self, old_name: &str, new_name: &str) {
        match self {
            CstTarget::Item(v) => {
                if v.name == old_name {
                    v.name = new_name.to_string();
                    v.raw = None;
                }
            }
            CstTarget::List(items) => {
                for v in items {
                    if v.name == old_name {
                        v.name = new_name.to_string();
                        v.raw = None;
                    }
                }
            }
            CstTarget::InnerGraph(stmts) => {
                for st in stmts {
                    st.rename_target(old_name, new_name);
                }
            }
        }
    }

    /// Returns true if this target is a single vertex matching `name`.
    fn matches_single_name(&self, name: &str) -> bool {
        match self {
            CstTarget::Item(v) => v.name == name,
            CstTarget::List(items) if items.len() == 1 => items[0].name == name,
            _ => false,
        }
    }

    /// Removes a specific vertex name from a comma list or simple inner graph `(b, c, d)`.
    /// Returns `(removed, target_still_non_empty)`.
    fn splice_out_vertex(&mut self, name: &str) -> (bool, bool) {
        match self {
            CstTarget::Item(v) => {
                if v.name == name {
                    (true, false)
                } else {
                    (false, true)
                }
            }
            CstTarget::List(items) => {
                let before = items.len();
                items.retain(|v| v.name != name);
                let removed = items.len() < before;
                if let Some(first) = items.first_mut() {
                    first.sep_before = None;
                }
                (removed, !items.is_empty())
            }
            CstTarget::InnerGraph(stmts) => {
                let mut removed = false;
                let mut kept = Vec::with_capacity(stmts.len());
                for mut st in std::mem::take(stmts) {
                    match &mut st {
                        CstStatement::VertexDecl(target) => {
                            let (r, non_empty) = target.splice_out_vertex(name);
                            if r {
                                removed = true;
                            }
                            if non_empty {
                                kept.push(st);
                            }
                        }
                        _ => kept.push(st),
                    }
                }
                let has_semantic = kept.iter().any(|s| !s.is_trivia());
                *stmts = kept;
                (removed, has_semantic)
            }
        }
    }
}

/// One connector + target segment in an edge chain (`> b`, `-> (c, d)`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CstChainStep {
    /// Exact verbatim whitespace/comments before the connector (defaults to `" "` when omitted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_op: Option<String>,
    pub connector: CstConnector,
    /// Exact verbatim whitespace/comments after the connector (defaults to `" "` when omitted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_op: Option<String>,
    pub target: CstTarget,
}

/// A preserved edge chain or labeled target statement (`a > (b, c, d); label`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CstChain {
    pub head: CstTarget,
    pub steps: Vec<CstChainStep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Exact verbatim slice from end of final target through end of `LABEL` (self-validated).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_raw: Option<String>,
}

impl CstChain {
    pub fn to_diagrammer(&self) -> String {
        self.to_diagrammer_ctx(0, "    ", "\n")
    }

    pub fn to_diagrammer_ctx(&self, depth: usize, indent_unit: &str, eol: &str) -> String {
        let mut s = self.head.to_diagrammer_ctx(depth, indent_unit, eol);
        for step in &self.steps {
            if let Some(ref pre) = step.pre_op {
                s.push_str(pre);
            } else {
                s.push(' ');
            }
            s.push_str(&step.connector.to_diagrammer());
            if let Some(ref post) = step.post_op {
                s.push_str(post);
            } else {
                s.push(' ');
            }
            s.push_str(&step.target.to_diagrammer_ctx(depth, indent_unit, eol));
        }
        match (&self.label, &self.label_raw) {
            (Some(lbl), Some(raw)) if label_raw_matches(Some(lbl), raw) => {
                s.push_str(raw);
            }
            (Some(lbl), _) => {
                s.push_str("; ");
                s.push_str(lbl);
            }
            (None, Some(raw)) if label_raw_matches(None, raw) => {
                s.push_str(raw);
            }
            (None, _) => {}
        }
        s
    }

    fn has_parsed_raw(&self) -> bool {
        self.head.has_parsed_raw()
            || self.label_raw.is_some()
            || self
                .steps
                .iter()
                .any(|s| s.connector.raw.is_some() || s.target.has_parsed_raw())
    }
}

/// High-level CST statement preserving author syntax and exact verbatim trivia.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stmt", rename_all = "snake_case")]
pub enum CstStatement {
    Visualizer {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raw: Option<String>,
    },
    Direction {
        value: String,
    },
    Start {
        target: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raw: Option<String>,
    },
    Shape {
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raw: Option<String>,
    },
    Debug {
        raw: String,
    },
    Equal {
        target: CstTarget,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kw_raw: Option<String>,
    },
    Variable {
        name: String,
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raw: Option<String>,
    },
    EdgeColor {
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raw: Option<String>,
    },
    EdgeTextColor {
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raw: Option<String>,
    },
    VertexColor {
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raw: Option<String>,
    },
    VertexTextColor {
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raw: Option<String>,
    },
    GroupColor {
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raw: Option<String>,
    },
    Theme {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        open_raw: Option<String>,
        entries: Vec<CstThemeItem>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        close_raw: Option<String>,
    },
    Layout {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        open_raw: Option<String>,
        items: Vec<CstLayoutItem>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        close_raw: Option<String>,
    },
    Include {
        paths: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raw: Option<String>,
    },
    DefineShape {
        raw: String,
    },
    DefineOperator {
        raw: String,
    },
    Auto {
        raw: String,
    },
    Data {
        raw: String,
    },
    Whitespace {
        raw: String,
    },
    Comment {
        text: String,
    },
    Group {
        scoped: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        open_raw: Option<String>,
        statements: Vec<CstStatement>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        close_raw: Option<String>,
    },
    IfBlock {
        condition: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        if_raw: Option<String>,
        then_body: Vec<CstStatement>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        else_ifs: Vec<(String, Vec<CstStatement>)>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        else_if_raws: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        else_raw: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        else_body: Option<Vec<CstStatement>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        endif_raw: Option<String>,
    },
    LoopBlock {
        kind: CstLoopKind,
        condition: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        open_raw: Option<String>,
        body: Vec<CstStatement>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        close_raw: Option<String>,
    },
    Chain(CstChain),
    VertexDecl(CstTarget),
}

impl CstStatement {
    pub fn is_trivia(&self) -> bool {
        matches!(
            self,
            CstStatement::Whitespace { .. } | CstStatement::Comment { .. }
        )
    }

    fn has_parsed_raw(&self) -> bool {
        match self {
            CstStatement::Visualizer { raw, .. }
            | CstStatement::Start { raw, .. }
            | CstStatement::Shape { raw, .. }
            | CstStatement::Variable { raw, .. }
            | CstStatement::EdgeColor { raw, .. }
            | CstStatement::EdgeTextColor { raw, .. }
            | CstStatement::VertexColor { raw, .. }
            | CstStatement::VertexTextColor { raw, .. }
            | CstStatement::GroupColor { raw, .. }
            | CstStatement::Include { raw, .. } => raw.is_some(),
            CstStatement::Equal { kw_raw, target } => kw_raw.is_some() || target.has_parsed_raw(),
            CstStatement::Theme { open_raw, .. }
            | CstStatement::Layout { open_raw, .. }
            | CstStatement::Group { open_raw, .. }
            | CstStatement::LoopBlock { open_raw, .. } => open_raw.is_some(),
            CstStatement::IfBlock { if_raw, .. } => if_raw.is_some(),
            CstStatement::Direction { .. }
            | CstStatement::Debug { .. }
            | CstStatement::DefineShape { .. }
            | CstStatement::DefineOperator { .. }
            | CstStatement::Auto { .. }
            | CstStatement::Data { .. }
            | CstStatement::Whitespace { .. }
            | CstStatement::Comment { .. } => true,
            CstStatement::Chain(c) => c.has_parsed_raw(),
            CstStatement::VertexDecl(t) => t.has_parsed_raw(),
        }
    }

    fn write_self(&self, depth: usize, indent_unit: &str, eol: &str, out: &mut String) {
        let pad = indent_unit.repeat(depth);
        match self {
            CstStatement::Visualizer { name, raw } => {
                if let Some(r) = raw {
                    if r.split_whitespace().last() == Some(name.as_str()) {
                        out.push_str(r);
                        return;
                    }
                }
                out.push_str("visualizer ");
                out.push_str(name);
            }
            CstStatement::Direction { value } => {
                out.push_str(value);
            }
            CstStatement::Start { target, raw } => {
                if let Some(r) = raw {
                    if r.split_whitespace().last() == Some(target.as_str()) {
                        out.push_str(r);
                        return;
                    }
                }
                out.push_str("start ");
                out.push_str(target);
            }
            CstStatement::Shape { value, raw } => {
                if let Some(r) = raw {
                    if r.split_whitespace().last() == Some(value.as_str()) {
                        out.push_str(r);
                        return;
                    }
                }
                out.push_str("shape ");
                out.push_str(value);
            }
            CstStatement::Debug { raw } => {
                out.push_str(raw);
            }
            CstStatement::Equal { target, kw_raw } => {
                if let Some(kw) = kw_raw {
                    out.push_str(kw);
                } else {
                    out.push_str("equal ");
                }
                out.push_str(&target.to_diagrammer_ctx(depth, indent_unit, eol));
            }
            CstStatement::Variable { name, value, raw } => {
                if let Some(r) = raw {
                    out.push_str(r);
                } else {
                    out.push_str(&format!("$({}:{})", name, value));
                }
            }
            CstStatement::EdgeColor { value, raw } => {
                write_color_directive("edge color", value, raw.as_deref(), out);
            }
            CstStatement::EdgeTextColor { value, raw } => {
                write_color_directive("edge textcolor", value, raw.as_deref(), out);
            }
            CstStatement::VertexColor { value, raw } => {
                write_color_directive("vertex color", value, raw.as_deref(), out);
            }
            CstStatement::VertexTextColor { value, raw } => {
                write_color_directive("vertex textcolor", value, raw.as_deref(), out);
            }
            CstStatement::GroupColor { value, raw } => {
                write_color_directive("group color", value, raw.as_deref(), out);
            }
            CstStatement::Theme {
                open_raw,
                entries,
                close_raw,
            } => {
                let has_explicit_ws = entries
                    .iter()
                    .any(|e| matches!(e, CstThemeItem::Whitespace { .. }));
                if let Some(o) = open_raw {
                    out.push_str(o);
                } else {
                    out.push_str("theme {");
                }
                if has_explicit_ws {
                    write_theme_items_verbatim(entries, depth + 1, indent_unit, eol, out);
                    if let Some(c) = close_raw {
                        out.push_str(c);
                    } else {
                        out.push('}');
                    }
                } else {
                    out.push_str(eol);
                    let inner_pad = indent_unit.repeat(depth + 1);
                    for e in entries {
                        match e {
                            CstThemeItem::Property { key, value, raw } => {
                                out.push_str(&inner_pad);
                                write_theme_prop(key, value, raw.as_deref(), out);
                                out.push_str(eol);
                            }
                            CstThemeItem::Comment { text } => {
                                out.push_str(&inner_pad);
                                out.push_str(text);
                                out.push_str(eol);
                            }
                            CstThemeItem::Whitespace { raw } => out.push_str(raw),
                        }
                    }
                    out.push_str(&pad);
                    out.push_str(close_raw.as_deref().unwrap_or("}"));
                }
            }
            CstStatement::Layout {
                open_raw,
                items,
                close_raw,
            } => {
                let has_explicit_ws = items
                    .iter()
                    .any(|e| matches!(e, CstLayoutItem::Whitespace { .. }));
                if let Some(o) = open_raw {
                    out.push_str(o);
                } else {
                    out.push_str("layout {");
                }
                if has_explicit_ws {
                    write_layout_items_verbatim(items, depth + 1, indent_unit, eol, out);
                    if let Some(c) = close_raw {
                        out.push_str(c);
                    } else {
                        out.push('}');
                    }
                } else {
                    out.push_str(eol);
                    let inner_pad = indent_unit.repeat(depth + 1);
                    for item in items {
                        match item {
                            CstLayoutItem::Property { key, value, raw } => {
                                out.push_str(&inner_pad);
                                write_layout_prop(key, value, raw.as_deref(), out);
                                out.push_str(eol);
                            }
                            CstLayoutItem::Constraint { constraint, raw } => {
                                out.push_str(&inner_pad);
                                write_layout_constraint_item(constraint, raw.as_deref(), out);
                                out.push_str(eol);
                            }
                            CstLayoutItem::Comment { text } => {
                                out.push_str(&inner_pad);
                                out.push_str(text);
                                out.push_str(eol);
                            }
                            CstLayoutItem::Whitespace { raw } => out.push_str(raw),
                        }
                    }
                    out.push_str(&pad);
                    out.push_str(close_raw.as_deref().unwrap_or("}"));
                }
            }
            CstStatement::Include { paths, raw } => {
                if let Some(r) = raw {
                    out.push_str(r);
                } else {
                    for (idx, p) in paths.iter().enumerate() {
                        if idx > 0 {
                            out.push_str(eol);
                            out.push_str(&pad);
                        }
                        out.push_str(&format!("include \"{}\"", p));
                    }
                }
            }
            CstStatement::DefineShape { raw }
            | CstStatement::DefineOperator { raw }
            | CstStatement::Auto { raw }
            | CstStatement::Data { raw } => {
                out.push_str(raw);
            }
            CstStatement::Whitespace { raw } => {
                out.push_str(raw);
            }
            CstStatement::Comment { text } => {
                out.push_str(text);
            }
            CstStatement::Group {
                scoped,
                name,
                color,
                label,
                open_raw,
                statements,
                close_raw,
            } => {
                if let Some(o) = open_raw {
                    if group_open_raw_matches(*scoped, name, color, label, o) {
                        out.push_str(o);
                    } else {
                        write_group_header(*scoped, name, color, label, out);
                    }
                } else {
                    write_group_header(*scoped, name, color, label, out);
                }

                let has_explicit_ws = open_raw.is_some()
                    || statements
                        .iter()
                        .any(|st| matches!(st, CstStatement::Whitespace { .. }));
                if has_explicit_ws {
                    write_stmts_verbatim(statements, depth + 1, indent_unit, eol, false, out);
                    if let Some(c) = close_raw {
                        out.push_str(c);
                    } else {
                        if !out.ends_with('\n') {
                            out.push_str(eol);
                        }
                        out.push_str(&pad);
                        out.push('}');
                    }
                } else {
                    out.push_str(eol);
                    let inner_pad = indent_unit.repeat(depth + 1);
                    for st in statements {
                        if !matches!(st, CstStatement::Whitespace { .. }) {
                            out.push_str(&inner_pad);
                        }
                        st.write_self(depth + 1, indent_unit, eol, out);
                        if !matches!(st, CstStatement::Whitespace { .. }) {
                            out.push_str(eol);
                        }
                    }
                    out.push_str(&pad);
                    out.push_str(close_raw.as_deref().unwrap_or("}"));
                }
            }
            CstStatement::IfBlock {
                condition,
                if_raw,
                then_body,
                else_ifs,
                else_if_raws,
                else_raw,
                else_body,
                endif_raw,
            } => {
                if let Some(r) = if_raw {
                    out.push_str(r);
                } else {
                    out.push_str(&format!("if {} then{}", condition, eol));
                }
                write_stmts_verbatim(then_body, depth + 1, indent_unit, eol, false, out);
                for (idx, (cond, body)) in else_ifs.iter().enumerate() {
                    if let Some(r) = else_if_raws.get(idx) {
                        out.push_str(r);
                    } else {
                        out.push_str(&format!("{}else if {} then{}", pad, cond, eol));
                    }
                    write_stmts_verbatim(body, depth + 1, indent_unit, eol, false, out);
                }
                if let Some(eb) = else_body {
                    if let Some(r) = else_raw {
                        out.push_str(r);
                    } else {
                        out.push_str(&format!("{}else{}", pad, eol));
                    }
                    write_stmts_verbatim(eb, depth + 1, indent_unit, eol, false, out);
                }
                if let Some(r) = endif_raw {
                    out.push_str(r);
                } else {
                    out.push_str(&format!("{}end if", pad));
                }
            }
            CstStatement::LoopBlock {
                kind,
                condition,
                open_raw,
                body,
                close_raw,
            } => match kind {
                CstLoopKind::While => {
                    if let Some(r) = open_raw {
                        out.push_str(r);
                    } else {
                        out.push_str(&format!("while {}{}", condition, eol));
                    }
                    write_stmts_verbatim(body, depth + 1, indent_unit, eol, false, out);
                    if let Some(r) = close_raw {
                        out.push_str(r);
                    } else {
                        out.push_str(&format!("{}end while", pad));
                    }
                }
                CstLoopKind::DoUntil => {
                    if let Some(r) = open_raw {
                        out.push_str(r);
                    } else {
                        out.push_str(&format!("do{}", eol));
                    }
                    write_stmts_verbatim(body, depth + 1, indent_unit, eol, false, out);
                    if let Some(r) = close_raw {
                        out.push_str(r);
                    } else {
                        out.push_str(&format!("{}until {}", pad, condition));
                    }
                }
            },
            CstStatement::Chain(chain) => {
                out.push_str(&chain.to_diagrammer_ctx(depth, indent_unit, eol));
            }
            CstStatement::VertexDecl(target) => {
                out.push_str(&target.to_diagrammer_ctx(depth, indent_unit, eol));
            }
        }
    }

    pub fn rename_target(&mut self, old_name: &str, new_name: &str) {
        match self {
            CstStatement::Start { target, raw } => {
                if target == old_name {
                    *target = new_name.to_string();
                    *raw = None;
                }
            }
            CstStatement::Equal { target, .. } | CstStatement::VertexDecl(target) => {
                target.rename_target(old_name, new_name);
            }
            CstStatement::Chain(chain) => {
                chain.head.rename_target(old_name, new_name);
                for step in &mut chain.steps {
                    step.target.rename_target(old_name, new_name);
                }
            }
            CstStatement::Layout { items, .. } => {
                for item in items {
                    if let CstLayoutItem::Constraint { constraint, raw } = item {
                        if rename_in_constraint(constraint, old_name, new_name) {
                            *raw = None;
                        }
                    }
                }
            }
            CstStatement::Group {
                name,
                open_raw,
                statements,
                ..
            } => {
                if name.as_deref() == Some(old_name) {
                    *name = Some(new_name.to_string());
                    *open_raw = None;
                }
                for st in statements {
                    st.rename_target(old_name, new_name);
                }
            }
            CstStatement::IfBlock {
                then_body,
                else_ifs,
                else_body,
                ..
            } => {
                for st in then_body {
                    st.rename_target(old_name, new_name);
                }
                for (_, body) in else_ifs {
                    for st in body {
                        st.rename_target(old_name, new_name);
                    }
                }
                if let Some(eb) = else_body {
                    for st in eb {
                        st.rename_target(old_name, new_name);
                    }
                }
            }
            CstStatement::LoopBlock { body, .. } => {
                for st in body {
                    st.rename_target(old_name, new_name);
                }
            }
            _ => {}
        }
    }
}

fn write_color_directive(prefix: &str, value: &str, raw: Option<&str>, out: &mut String) {
    if let Some(r) = raw {
        if r.trim_end().ends_with(value) {
            out.push_str(r);
            return;
        }
    }
    out.push_str(prefix);
    out.push(' ');
    out.push_str(value);
}

fn write_group_header(
    scoped: bool,
    name: &Option<String>,
    color: &Option<String>,
    label: &Option<String>,
    out: &mut String,
) {
    out.push('{');
    if scoped {
        out.push('!');
    }
    if let Some(n) = name {
        out.push_str(n);
    }
    if let Some(c) = color {
        if name.is_some() || scoped {
            out.push(' ');
        }
        out.push_str(c);
    }
    if let Some(l) = label {
        out.push_str("; ");
        out.push_str(l);
    }
}

fn write_theme_prop(key: &str, value: &str, raw: Option<&str>, out: &mut String) {
    if let Some(r) = raw {
        if theme_entry_raw_matches(key, value, r) {
            out.push_str(r);
            return;
        }
    }
    out.push_str(&format!("{}: {}", key, value));
}

fn write_layout_prop(key: &str, value: &str, raw: Option<&str>, out: &mut String) {
    if let Some(r) = raw {
        if layout_entry_raw_matches(key, value, r) {
            out.push_str(r);
            return;
        }
    }
    out.push_str(&format!("{} {}", key, value));
}

fn write_layout_constraint_item(c: &LayoutConstraint, raw: Option<&str>, out: &mut String) {
    if let Some(r) = raw {
        if layout_constraint_raw_matches(c, r) {
            out.push_str(r);
            return;
        }
    }
    out.push_str(&format_layout_constraint(c));
}

/// Emits a list of statements verbatim, inserting synthetic indentation / EOL ONLY
/// when statements were programmatically appended/inserted without explicit `Whitespace` nodes.
fn write_stmts_verbatim(
    stmts: &[CstStatement],
    depth: usize,
    indent_unit: &str,
    eol: &str,
    is_root: bool,
    out: &mut String,
) {
    let pad = indent_unit.repeat(depth);
    let mut prev_was_ws = false;

    for (idx, st) in stmts.iter().enumerate() {
        if let CstStatement::Whitespace { raw } = st {
            out.push_str(raw);
            prev_was_ws = true;
            continue;
        }

        // If this node was programmatically inserted without a preceding `Whitespace` node:
        if idx > 0 && !prev_was_ws {
            if !out.ends_with('\n') && !out.is_empty() {
                out.push_str(eol);
            }
            if !pad.is_empty() {
                out.push_str(&pad);
            }
        } else if idx == 0 && !is_root && !st.has_parsed_raw() && !out.ends_with('\n') {
            out.push_str(eol);
            if !pad.is_empty() {
                out.push_str(&pad);
            }
        } else if prev_was_ws && !st.has_parsed_raw() && out.ends_with('\n') && !pad.is_empty() {
            // Synthesized statement appended immediately after a newline `Whitespace` inside a block
            out.push_str(&pad);
        }

        st.write_self(depth, indent_unit, eol, out);
        prev_was_ws = false;
    }

    // If the final statement was programmatically appended (no `raw`, no trailing `Whitespace`),
    // give it a clean trailing EOL matching the document.
    if let Some(last) = stmts.last() {
        if !last.is_trivia() && !last.has_parsed_raw() && !out.ends_with('\n') {
            out.push_str(eol);
        }
    }
}

fn write_theme_items_verbatim(
    items: &[CstThemeItem],
    depth: usize,
    indent_unit: &str,
    eol: &str,
    out: &mut String,
) {
    let pad = indent_unit.repeat(depth);
    let mut prev_was_ws = false;
    for (idx, item) in items.iter().enumerate() {
        match item {
            CstThemeItem::Whitespace { raw } => {
                out.push_str(raw);
                prev_was_ws = true;
            }
            CstThemeItem::Comment { text } => {
                if idx > 0 && !prev_was_ws {
                    out.push_str(eol);
                    out.push_str(&pad);
                }
                out.push_str(text);
                prev_was_ws = false;
            }
            CstThemeItem::Property { key, value, raw } => {
                if idx > 0 && !prev_was_ws {
                    out.push_str(eol);
                    out.push_str(&pad);
                } else if prev_was_ws && raw.is_none() && out.ends_with('\n') {
                    out.push_str(&pad);
                }
                write_theme_prop(key, value, raw.as_deref(), out);
                prev_was_ws = false;
            }
        }
    }
}

fn write_layout_items_verbatim(
    items: &[CstLayoutItem],
    depth: usize,
    indent_unit: &str,
    eol: &str,
    out: &mut String,
) {
    let pad = indent_unit.repeat(depth);
    let mut prev_was_ws = false;
    for (idx, item) in items.iter().enumerate() {
        match item {
            CstLayoutItem::Whitespace { raw } => {
                out.push_str(raw);
                prev_was_ws = true;
            }
            CstLayoutItem::Comment { text } => {
                if idx > 0 && !prev_was_ws {
                    out.push_str(eol);
                    out.push_str(&pad);
                }
                out.push_str(text);
                prev_was_ws = false;
            }
            CstLayoutItem::Property { key, value, raw } => {
                if idx > 0 && !prev_was_ws {
                    out.push_str(eol);
                    out.push_str(&pad);
                } else if prev_was_ws && raw.is_none() && out.ends_with('\n') {
                    out.push_str(&pad);
                }
                write_layout_prop(key, value, raw.as_deref(), out);
                prev_was_ws = false;
            }
            CstLayoutItem::Constraint { constraint, raw } => {
                if idx > 0 && !prev_was_ws {
                    out.push_str(eol);
                    out.push_str(&pad);
                } else if prev_was_ws && raw.is_none() && out.ends_with('\n') {
                    out.push_str(&pad);
                }
                write_layout_constraint_item(constraint, raw.as_deref(), out);
                prev_was_ws = false;
            }
        }
    }
}

// ============================================================================
// Self-Validating `raw` Helpers (Guarantees JSON/API mutations never emit stale raw)
// ============================================================================

fn vertex_spec_raw_matches(spec: &CstVertexSpec, raw: &str) -> bool {
    let candidate = if let Some(ref sh) = spec.shape {
        // If `sh` is a user-defined custom shape (not a builtin `SHAPES` keyword),
        // prefix it for Pest validation just like `preprocess_custom_shapes` does.
        let is_builtin = DiagrammerParser::parse(Rule::SHAPES, sh)
            .map(|mut p| p.next().is_some_and(|m| m.as_str().len() == sh.len()))
            .unwrap_or(false);
        if !is_builtin {
            let mut replaced = raw.to_string();
            if let Some(pos) = replaced.find(sh.as_str()) {
                replaced.insert_str(pos, "__custom_shape__");
            }
            replaced
        } else {
            raw.to_string()
        }
    } else {
        raw.to_string()
    };

    let Ok(mut pairs) = DiagrammerParser::parse(Rule::list_item, &candidate) else {
        return false;
    };
    let Some(pair) = pairs.next() else {
        return false;
    };
    if effective_pair_end(&pair) != candidate.len() {
        return false;
    }
    let parsed = parse_vertex_spec(pair, &candidate, None);
    spec.fields_match(&parsed)
}

fn connector_raw_matches(conn: &CstConnector, raw: &str) -> bool {
    let Ok(mut pairs) = DiagrammerParser::parse(Rule::edge_connector, raw) else {
        return false;
    };
    let Some(pair) = pairs.next() else {
        return false;
    };
    if effective_pair_end(&pair) != raw.len() {
        return false;
    }
    let parsed = parse_connector(pair, raw);
    conn.fields_match(&parsed)
}

fn label_raw_matches(label: Option<&str>, raw: &str) -> bool {
    let Some(semi) = raw.find(';') else {
        return false;
    };
    let text = raw[semi + 1..].trim();
    match label {
        Some(l) => text == l,
        None => text.is_empty(),
    }
}

fn group_open_raw_matches(
    scoped: bool,
    name: &Option<String>,
    color: &Option<String>,
    label: &Option<String>,
    raw: &str,
) -> bool {
    let Ok(mut pairs) = DiagrammerParser::parse(Rule::group_start, raw) else {
        return false;
    };
    let Some(pair) = pairs.next() else {
        return false;
    };
    if pair.as_span().end() != raw.len() {
        return false;
    }
    let (p_scoped, p_name, p_color, p_label) = extract_group_header_fields(pair);
    p_scoped == scoped && &p_name == name && &p_color == color && &p_label == label
}

fn theme_entry_raw_matches(key: &str, value: &str, raw: &str) -> bool {
    let Ok(mut pairs) = DiagrammerParser::parse(Rule::theme_entry, raw) else {
        return false;
    };
    let Some(pair) = pairs.next() else {
        return false;
    };
    let mut k = String::new();
    let mut v = String::new();
    for p in pair.into_inner() {
        match p.as_rule() {
            Rule::theme_key => k = p.as_str().trim().to_string(),
            Rule::theme_value => v = p.as_str().trim().to_string(),
            _ => {}
        }
    }
    k == key && v == value
}

fn layout_entry_raw_matches(key: &str, value: &str, raw: &str) -> bool {
    let Ok(mut pairs) = DiagrammerParser::parse(Rule::layout_entry, raw) else {
        return false;
    };
    let Some(pair) = pairs.next() else {
        return false;
    };
    let mut k = String::new();
    let mut v = String::new();
    for p in pair.into_inner() {
        match p.as_rule() {
            Rule::layout_key => k = p.as_str().trim().to_string(),
            Rule::layout_value => v = p.as_str().trim().to_string(),
            _ => {}
        }
    }
    k == key && v == value
}

fn layout_constraint_raw_matches(c: &LayoutConstraint, raw: &str) -> bool {
    let wrapped = format!("layout {{ {} }}", raw);
    let Ok(mut pairs) = DiagrammerParser::parse(Rule::layout_block, &wrapped) else {
        return false;
    };
    let Some(block) = pairs.next() else {
        return false;
    };
    let items = parse_layout_block_items(block, &wrapped);
    let constraints: Vec<&LayoutConstraint> = items
        .iter()
        .filter_map(|i| match i {
            CstLayoutItem::Constraint { constraint, .. } => Some(constraint),
            _ => None,
        })
        .collect();
    constraints.len() == 1 && constraints[0] == c
}

// ============================================================================
// Verbatim Gap Decomposition (Whitespace + Comments — 100% lossless)
// ============================================================================

/// Decomposes a Pest inter-token gap slice into alternating verbatim `Whitespace`
/// and `Comment` chunks whose concatenation equals `gap` byte-for-byte.
fn split_gap_verbatim(gap: &str) -> Vec<(bool /* is_comment */, String)> {
    let mut out = Vec::new();
    let bytes = gap.as_bytes();
    let mut i = 0;
    let mut ws_start = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            if i > ws_start {
                out.push((false, gap[ws_start..i].to_string()));
            }
            let c_start = i;
            while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
                i += 1;
            }
            out.push((true, gap[c_start..i].to_string()));
            ws_start = i;
            continue;
        }
        i += 1;
    }
    if ws_start < bytes.len() {
        out.push((false, gap[ws_start..].to_string()));
    }
    out
}

fn push_gap_verbatim(gap: &str, root: &mut Vec<CstStatement>, stack: &mut [OpenFrame]) {
    for (is_comment, text) in split_gap_verbatim(gap) {
        if is_comment {
            push_stmt(CstStatement::Comment { text }, root, stack);
        } else {
            push_stmt(CstStatement::Whitespace { raw: text }, root, stack);
        }
    }
}

/// Computes the true syntactic end byte of a Pest `Pair`, stripping any
/// trailing `WHITESPACE | COMMENT` that Pest speculatively consumed while
/// looking ahead for optional suffixes (`LABEL?`, `IMAGE?`, `";"?`, etc.).
fn effective_pair_end(pair: &Pair<Rule>) -> usize {
    match pair.as_rule() {
        Rule::statement
        | Rule::equal
        | Rule::event_chain
        | Rule::edge_connector
        | Rule::vertex_target
        | Rule::vertex_list
        | Rule::list_item
        | Rule::vertex_attrs
        | Rule::theme_entry
        | Rule::layout_entry
        | Rule::layout_order_constraint
        | Rule::layout_prefix_constraint
        | Rule::layout_target_list => pair
            .clone()
            .into_inner()
            .last()
            .map(|last| effective_pair_end(&last))
            .unwrap_or_else(|| pair.as_span().end()),
        _ => pair.as_span().end(),
    }
}

/// Extends an entry's end offset past an immediately-following optional `;` terminator
/// (used for `theme_entry`, `layout_entry`, `layout_*_constraint`) without consuming
/// following whitespace or comments.
fn extend_past_optional_semicolon(src: &str, end: usize, limit: usize) -> usize {
    let bytes = src.as_bytes();
    let mut i = end;
    while i < limit && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    if i < limit && bytes[i] == b';' {
        i + 1
    } else {
        end
    }
}

/// Finds the first `{` byte offset in `src[start..end]` outside `// ...` comments.
fn find_open_brace_outside_comments(src: &str, start: usize, end: usize) -> Option<usize> {
    let slice = &src[start..end];
    let bytes = slice.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i] == b'{' {
            return Some(start + i);
        }
        i += 1;
    }
    None
}

fn detect_indent_unit(src: &str) -> String {
    for line in src.lines() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with('\t') {
            return "\t".to_string();
        }
        let spaces = line.bytes().take_while(|&b| b == b' ').count();
        if spaces == 2 {
            return "  ".to_string();
        }
        if spaces >= 4 {
            return "    ".to_string();
        }
    }
    default_indent()
}

fn detect_eol(src: &str) -> String {
    if src.contains("\r\n") {
        "\r\n".to_string()
    } else {
        "\n".to_string()
    }
}

fn format_layout_constraint(c: &LayoutConstraint) -> String {
    match c {
        LayoutConstraint::Order { lhs, relation, rhs } => {
            let op = match relation {
                OrderRelation::Before => "before",
                OrderRelation::After => "after",
            };
            format!("{} {} {}", lhs.join(", "), op, rhs.join(", "))
        }
        LayoutConstraint::First { targets } => format!("first {}", targets.join(", ")),
        LayoutConstraint::Last { targets } => format!("last {}", targets.join(", ")),
        LayoutConstraint::Align { targets } => format!("align {}", targets.join(", ")),
        LayoutConstraint::Adjacent { targets } => format!("adjacent {}", targets.join(", ")),
        LayoutConstraint::Together { targets } => format!("together {}", targets.join(", ")),
        LayoutConstraint::Wall { wall, targets } => format!("{} {}", wall.as_str(), targets.join(", ")),
    }
}

fn rename_in_constraint(c: &mut LayoutConstraint, old_name: &str, new_name: &str) -> bool {
    let mut changed = false;
    let mut rename_vec = |v: &mut Vec<String>| {
        for item in v.iter_mut() {
            if item == old_name {
                *item = new_name.to_string();
                changed = true;
            }
        }
    };
    match c {
        LayoutConstraint::Order { lhs, rhs, .. } => {
            rename_vec(lhs);
            rename_vec(rhs);
        }
        LayoutConstraint::First { targets }
        | LayoutConstraint::Last { targets }
        | LayoutConstraint::Align { targets }
        | LayoutConstraint::Adjacent { targets }
        | LayoutConstraint::Together { targets }
        | LayoutConstraint::Wall { targets, .. } => rename_vec(targets),
    }
    changed
}

// ============================================================================
// Block Frame Stack & Document Parser
// ============================================================================

enum OpenFrame {
    Group {
        scoped: bool,
        name: Option<String>,
        color: Option<String>,
        label: Option<String>,
        open_raw: String,
        statements: Vec<CstStatement>,
    },
    If {
        condition: String,
        if_raw: String,
        then_body: Vec<CstStatement>,
        else_ifs: Vec<(String, Vec<CstStatement>)>,
        else_if_raws: Vec<String>,
        else_raw: Option<String>,
        else_body: Option<Vec<CstStatement>>,
        active_branch: IfBranch,
    },
    Loop {
        kind: CstLoopKind,
        condition: String,
        open_raw: String,
        body: Vec<CstStatement>,
    },
}

enum IfBranch {
    Then,
    ElseIf(usize),
    Else,
}

impl OpenFrame {
    fn active_body_mut(&mut self) -> &mut Vec<CstStatement> {
        match self {
            OpenFrame::Group { statements, .. } => statements,
            OpenFrame::If {
                then_body,
                else_ifs,
                else_body,
                active_branch,
                ..
            } => match *active_branch {
                IfBranch::Then => then_body,
                IfBranch::ElseIf(idx) => &mut else_ifs[idx].1,
                IfBranch::Else => else_body.get_or_insert_with(Vec::new),
            },
            OpenFrame::Loop { body, .. } => body,
        }
    }

    fn into_statement(self, close_raw: String) -> CstStatement {
        match self {
            OpenFrame::Group {
                scoped,
                name,
                color,
                label,
                open_raw,
                statements,
            } => CstStatement::Group {
                scoped,
                name,
                color,
                label,
                open_raw: Some(open_raw),
                statements,
                close_raw: Some(close_raw),
            },
            OpenFrame::If {
                condition,
                if_raw,
                then_body,
                else_ifs,
                else_if_raws,
                else_raw,
                else_body,
                ..
            } => CstStatement::IfBlock {
                condition,
                if_raw: Some(if_raw),
                then_body,
                else_ifs,
                else_if_raws,
                else_raw,
                else_body,
                endif_raw: Some(close_raw),
            },
            OpenFrame::Loop {
                kind,
                condition,
                open_raw,
                body,
            } => CstStatement::LoopBlock {
                kind,
                condition,
                open_raw: Some(open_raw),
                body,
                close_raw: Some(close_raw),
            },
        }
    }
}

impl CstDocument {
    /// Parses Diagrammer source into a full-verbatim Tier 1 Concrete Syntax Tree (`CstDocument`).
    pub fn parse(input: &str) -> Result<Self, String> {
        let preprocessed = preprocess_custom_shapes(input);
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

        let mut root_stmts: Vec<CstStatement> = Vec::new();
        let mut stack: Vec<OpenFrame> = Vec::new();
        let mut cursor: usize = 0;

        for pair in pairs {
            if pair.as_rule() == Rule::diagram {
                for inner in pair.into_inner() {
                    if inner.as_rule() == Rule::statement {
                        let span_start = inner.as_span().start();
                        let span_end = effective_pair_end(&inner);
                        if span_start > cursor {
                            push_gap_verbatim(
                                &preprocessed[cursor..span_start],
                                &mut root_stmts,
                                &mut stack,
                            );
                        }
                        parse_statement_into(inner, &preprocessed, &mut root_stmts, &mut stack);
                        cursor = span_end;
                    }
                }
            }
        }

        if cursor < preprocessed.len() {
            push_gap_verbatim(&preprocessed[cursor..], &mut root_stmts, &mut stack);
        }

        // Flush any unclosed frames gracefully (with empty close_raw so unclosed source roundtrips verbatim)
        while let Some(frame) = stack.pop() {
            let stmt = frame.into_statement(String::new());
            if let Some(parent) = stack.last_mut() {
                parent.active_body_mut().push(stmt);
            } else {
                root_stmts.push(stmt);
            }
        }

        Ok(CstDocument {
            pseudo_type: default_cst_pseudotype(),
            indent: detect_indent_unit(input),
            eol: detect_eol(input),
            statements: root_stmts,
        })
    }

    /// Emits Diagrammer code directly from the Tier 1 CST.
    /// For unmodified documents, output is byte-for-byte identical to the original source.
    pub fn to_diagrammer(&self) -> String {
        let indent_unit = if self.indent.is_empty() {
            "    "
        } else {
            self.indent.as_str()
        };
        let eol = if self.eol.is_empty() {
            "\n"
        } else {
            self.eol.as_str()
        };
        let mut out = String::new();
        write_stmts_verbatim(&self.statements, 0, indent_unit, eol, true, &mut out);
        out
    }

    /// Desugars Tier 1 CST into the Tier 2 Desugared CST ([`GraphCanvas`])
    /// consumed by all 13 generators and native layout engines.
    pub fn desugar_to_canvas(&self) -> Result<GraphCanvas, String> {
        let code = self.to_diagrammer();
        AstBuilder::new().build(&code)
    }

    /// Desugaring pass with external `include` resolution support (CLI/Web logical files).
    pub fn desugar_to_canvas_with_files(
        &self,
        base_dir: Option<PathBuf>,
        logical_files: Option<HashMap<String, String>>,
    ) -> Result<GraphCanvas, String> {
        let code = self.to_diagrammer();
        let mut builder = AstBuilder::new();
        if let Some(dir) = base_dir {
            builder = builder.with_base_dir(dir);
        }
        if let Some(files) = logical_files {
            builder = builder.with_logical_files(files);
        }
        builder.build(&code)
    }

    /// Appends a new edge `left edge_type right` at the end of the specified scope (`None` = root,
    /// `Some(group_name)` = inside that group) WITHOUT auto-compressing existing fan-out statements,
    /// ensuring node declaration priorities and group ownership are never disturbed.
    pub fn append_edge(
        &mut self,
        scope_group: Option<&str>,
        left: &str,
        edge_type: &str,
        right: &str,
    ) {
        let new_stmt = CstStatement::Chain(CstChain {
            head: CstTarget::Item(CstVertexSpec::simple(left)),
            steps: vec![CstChainStep {
                pre_op: None,
                connector: CstConnector::simple(edge_type),
                post_op: None,
                target: CstTarget::Item(CstVertexSpec::simple(right)),
            }],
            label: None,
            label_raw: None,
        });

        if let Some(grp_name) = scope_group {
            if append_into_group(&mut self.statements, grp_name, new_stmt.clone()) {
                return;
            }
        }
        self.statements.push(new_stmt);
    }

    /// Surgically removes a directed edge `(left, right)` while preserving surrounding composition:
    /// - From `a > (b, c, d)` removing `(a, c)` produces `a > (b, d)`
    /// - From `a > b, c, d` removing `(a, c)` produces `a > b, d`
    /// - From `a > b > c` removing `(b, c)` splits cleanly to `a > b`
    pub fn remove_edge(&mut self, left: &str, right: &str) -> bool {
        remove_edge_in_stmts(&mut self.statements, left, right)
    }

    /// Renames a vertex or group target across all statements, chains, lists, inner graphs,
    /// and layout constraints while preserving original composition and verbatim trivia.
    pub fn rename_target(&mut self, old_name: &str, new_name: &str) {
        for st in &mut self.statements {
            st.rename_target(old_name, new_name);
        }
    }
}

fn append_into_group(stmts: &mut [CstStatement], grp_name: &str, new_stmt: CstStatement) -> bool {
    for st in stmts.iter_mut() {
        if let CstStatement::Group {
            name, statements, ..
        } = st
        {
            if name.as_deref() == Some(grp_name) {
                statements.push(new_stmt);
                return true;
            }
            if append_into_group(statements, grp_name, new_stmt.clone()) {
                return true;
            }
        }
    }
    false
}

fn remove_edge_in_stmts(stmts: &mut Vec<CstStatement>, left: &str, right: &str) -> bool {
    let mut removed_any = false;
    let mut next_stmts = Vec::with_capacity(stmts.len());
    let orig = std::mem::take(stmts);
    let mut iter = orig.into_iter().peekable();

    while let Some(mut st) = iter.next() {
        match &mut st {
            CstStatement::Chain(chain) => {
                if let Some(replacement) = splice_edge_from_chain(chain, left, right) {
                    removed_any = true;
                    if replacement.is_empty() {
                        // Entire statement removed: clean up horizontal spaces before an inline comment
                        // or remove a single redundant trailing line break so no ghost blank line remains.
                        if let Some(CstStatement::Whitespace { raw }) = iter.peek_mut() {
                            if !raw.contains('\n') {
                                // Horizontal space before an inline comment on the deleted line: drop it
                                // so the comment starts cleanly on its own line.
                                iter.next();
                            } else if let Some(rest) =
                                raw.strip_prefix("\r\n").or_else(|| raw.strip_prefix('\n'))
                            {
                                if rest.is_empty() {
                                    iter.next();
                                } else {
                                    *raw = rest.to_string();
                                }
                            }
                        }
                    } else {
                        next_stmts.extend(replacement);
                    }
                    continue;
                }
                next_stmts.push(st);
            }
            CstStatement::Group { statements, .. } => {
                if !removed_any && remove_edge_in_stmts(statements, left, right) {
                    removed_any = true;
                }
                next_stmts.push(st);
            }
            CstStatement::IfBlock {
                then_body,
                else_ifs,
                else_body,
                ..
            } => {
                if !removed_any && remove_edge_in_stmts(then_body, left, right) {
                    removed_any = true;
                }
                for (_, body) in else_ifs {
                    if !removed_any && remove_edge_in_stmts(body, left, right) {
                        removed_any = true;
                    }
                }
                if let Some(eb) = else_body {
                    if !removed_any && remove_edge_in_stmts(eb, left, right) {
                        removed_any = true;
                    }
                }
                next_stmts.push(st);
            }
            CstStatement::LoopBlock { body, .. } => {
                if !removed_any && remove_edge_in_stmts(body, left, right) {
                    removed_any = true;
                }
                next_stmts.push(st);
            }
            _ => next_stmts.push(st),
        }
    }

    *stmts = next_stmts;
    removed_any
}

fn splice_edge_from_chain(
    chain: &CstChain,
    left: &str,
    right: &str,
) -> Option<Vec<CstStatement>> {
    for step_idx in 0..chain.steps.len() {
        let src_target = if step_idx == 0 {
            &chain.head
        } else {
            &chain.steps[step_idx - 1].target
        };
        let dst_target = &chain.steps[step_idx].target;

        if src_target.matches_single_name(left) {
            let mut cloned_dst = dst_target.clone();
            let (removed, still_non_empty) = cloned_dst.splice_out_vertex(right);
            if removed {
                if still_non_empty {
                    let mut updated = chain.clone();
                    updated.steps[step_idx].target = cloned_dst;
                    return Some(vec![CstStatement::Chain(updated)]);
                } else {
                    let mut out = Vec::new();
                    if step_idx > 0 {
                        out.push(CstStatement::Chain(CstChain {
                            head: chain.head.clone(),
                            steps: chain.steps[..step_idx].to_vec(),
                            label: None,
                            label_raw: None,
                        }));
                    }
                    if step_idx + 1 < chain.steps.len() {
                        out.push(CstStatement::Chain(CstChain {
                            head: dst_target.clone(),
                            steps: chain.steps[step_idx + 1..].to_vec(),
                            label: chain.label.clone(),
                            label_raw: chain.label_raw.clone(),
                        }));
                    }
                    return Some(out);
                }
            }
        }
    }
    None
}

fn push_stmt(stmt: CstStatement, root: &mut Vec<CstStatement>, stack: &mut [OpenFrame]) {
    if let Some(frame) = stack.last_mut() {
        frame.active_body_mut().push(stmt);
    } else {
        root.push(stmt);
    }
}

fn extract_group_header_fields(
    pair: Pair<Rule>,
) -> (bool, Option<String>, Option<String>, Option<String>) {
    let raw = pair.as_str();
    let scoped = raw
        .trim_start_matches(|c: char| c == '{' || c.is_whitespace())
        .strip_prefix("group")
        .or_else(|| {
            let trimmed = raw.trim_start_matches(|c: char| c == '{' || c.is_whitespace());
            if trimmed.len() >= 5 && trimmed[..5].eq_ignore_ascii_case("group") {
                Some(&trimmed[5..])
            } else {
                None
            }
        })
        .map(|r| r.trim_start().starts_with('!'))
        .unwrap_or_else(|| {
            raw.trim_start_matches(|c: char| c == '{' || c.is_whitespace())
                .starts_with('!')
        });
    let mut name = None;
    let mut color = None;
    let mut label = None;
    for p in pair.into_inner() {
        match p.as_rule() {
            Rule::NAME => name = Some(p.as_str().trim().to_string()),
            Rule::color_or_variable => color = Some(p.as_str().trim().to_string()),
            Rule::NODE_BRACKET_LABEL => {
                let l = crate::builder::extract_bracket_label_text(p.as_str());
                if !l.is_empty() {
                    label = Some(l);
                }
            }
            Rule::LABEL => {
                let l = p.as_str().trim().trim_start_matches(';').trim().to_string();
                if !l.is_empty() {
                    label = Some(l);
                }
            }
            _ => {}
        }
    }
    (scoped, name, color, label)
}

fn parse_statement_into(
    stmt_pair: Pair<Rule>,
    src: &str,
    root: &mut Vec<CstStatement>,
    stack: &mut Vec<OpenFrame>,
) {
    for inner in stmt_pair.into_inner() {
        let raw_slice = strip_custom_shape_marker(&src[inner.as_span().start()..effective_pair_end(&inner)]);
        match inner.as_rule() {
            Rule::landscape | Rule::portrait => {
                push_stmt(CstStatement::Direction { value: raw_slice }, root, stack);
            }
            Rule::visualizer => {
                for p in inner.into_inner() {
                    if p.as_rule() == Rule::NAME {
                        push_stmt(
                            CstStatement::Visualizer {
                                name: p.as_str().trim().to_string(),
                                raw: Some(raw_slice.clone()),
                            },
                            root,
                            stack,
                        );
                    }
                }
            }
            Rule::debug_stmt => {
                push_stmt(CstStatement::Debug { raw: raw_slice }, root, stack);
            }
            Rule::start => {
                for p in inner.into_inner() {
                    if p.as_rule() == Rule::NAME {
                        push_stmt(
                            CstStatement::Start {
                                target: p.as_str().trim().to_string(),
                                raw: Some(raw_slice.clone()),
                            },
                            root,
                            stack,
                        );
                    }
                }
            }
            Rule::equal => {
                let eq_start = inner.as_span().start();
                for p in inner.into_inner() {
                    if p.as_rule() == Rule::vertex_target {
                        let kw_raw = src[eq_start..p.as_span().start()].to_string();
                        push_stmt(
                            CstStatement::Equal {
                                target: parse_vertex_target(p, src),
                                kw_raw: Some(kw_raw),
                            },
                            root,
                            stack,
                        );
                    }
                }
            }
            Rule::shape_decl => {
                for p in inner.into_inner() {
                    if p.as_rule() == Rule::shape_or_variable {
                        push_stmt(
                            CstStatement::Shape {
                                value: p.as_str().trim().to_string(),
                                raw: Some(raw_slice.clone()),
                            },
                            root,
                            stack,
                        );
                    }
                }
            }
            Rule::edge_color => {
                if let Some(c) = extract_color_or_var(inner) {
                    push_stmt(
                        CstStatement::EdgeColor {
                            value: c,
                            raw: Some(raw_slice),
                        },
                        root,
                        stack,
                    );
                }
            }
            Rule::edge_text_color => {
                if let Some(c) = extract_color_or_var(inner) {
                    push_stmt(
                        CstStatement::EdgeTextColor {
                            value: c,
                            raw: Some(raw_slice),
                        },
                        root,
                        stack,
                    );
                }
            }
            Rule::vertex_color => {
                if let Some(c) = extract_color_or_var(inner) {
                    push_stmt(
                        CstStatement::VertexColor {
                            value: c,
                            raw: Some(raw_slice),
                        },
                        root,
                        stack,
                    );
                }
            }
            Rule::vertex_text_color => {
                if let Some(c) = extract_color_or_var(inner) {
                    push_stmt(
                        CstStatement::VertexTextColor {
                            value: c,
                            raw: Some(raw_slice),
                        },
                        root,
                        stack,
                    );
                }
            }
            Rule::group_color => {
                if let Some(c) = extract_color_or_var(inner) {
                    push_stmt(
                        CstStatement::GroupColor {
                            value: c,
                            raw: Some(raw_slice),
                        },
                        root,
                        stack,
                    );
                }
            }
            Rule::VARIABLE => {
                let trimmed = raw_slice
                    .trim()
                    .strip_prefix("$(")
                    .and_then(|s| s.strip_suffix(')'))
                    .unwrap_or(raw_slice.trim());
                if let Some((k, v)) = trimmed.split_once(':') {
                    push_stmt(
                        CstStatement::Variable {
                            name: k.trim().to_string(),
                            value: v.trim().to_string(),
                            raw: Some(raw_slice),
                        },
                        root,
                        stack,
                    );
                }
            }
            Rule::theme_block => {
                let (open_raw, entries, close_raw) = parse_theme_block(inner, src);
                push_stmt(
                    CstStatement::Theme {
                        open_raw: Some(open_raw),
                        entries,
                        close_raw: Some(close_raw),
                    },
                    root,
                    stack,
                );
            }
            Rule::layout_block => {
                let (open_raw, items, close_raw) = parse_layout_block(inner, src);
                push_stmt(
                    CstStatement::Layout {
                        open_raw: Some(open_raw),
                        items,
                        close_raw: Some(close_raw),
                    },
                    root,
                    stack,
                );
            }
            Rule::data_block => {
                push_stmt(
                    CstStatement::Data {
                        raw: inner.as_str().to_string(),
                    },
                    root,
                    stack,
                );
            }
            Rule::include_stmt | Rule::include_block => {
                let mut paths = Vec::new();
                for p in inner.into_inner() {
                    if p.as_rule() == Rule::include_target {
                        let raw = p.as_str().trim();
                        let unquoted = raw
                            .strip_prefix('"')
                            .and_then(|s| s.strip_suffix('"'))
                            .unwrap_or(raw);
                        paths.push(unquoted.to_string());
                    }
                }
                if !paths.is_empty() {
                    push_stmt(
                        CstStatement::Include {
                            paths,
                            raw: Some(raw_slice),
                        },
                        root,
                        stack,
                    );
                }
            }
            Rule::define_block => {
                push_stmt(CstStatement::DefineShape { raw: raw_slice }, root, stack);
            }
            Rule::define_operator_block => {
                push_stmt(CstStatement::DefineOperator { raw: raw_slice }, root, stack);
            }
            Rule::auto_block | Rule::auto_stmt => {
                push_stmt(CstStatement::Auto { raw: raw_slice }, root, stack);
            }
            Rule::group_start => {
                let (scoped, name, color, label) = extract_group_header_fields(inner);
                stack.push(OpenFrame::Group {
                    scoped,
                    name,
                    color,
                    label,
                    open_raw: raw_slice,
                    statements: Vec::new(),
                });
            }
            Rule::group_end => {
                if let Some(frame) = stack.pop() {
                    push_stmt(frame.into_statement(raw_slice), root, stack);
                }
            }
            Rule::if_stmt => {
                let trimmed = raw_slice.trim();
                let cond = if trimmed.len() >= 2 && trimmed[..2].eq_ignore_ascii_case("if") {
                    trimmed[2..].trim()
                } else {
                    trimmed
                };
                let cond = if cond.len() >= 4 && cond[cond.len() - 4..].eq_ignore_ascii_case("then")
                {
                    cond[..cond.len() - 4].trim().to_string()
                } else {
                    cond.to_string()
                };
                stack.push(OpenFrame::If {
                    condition: cond,
                    if_raw: raw_slice,
                    then_body: Vec::new(),
                    else_ifs: Vec::new(),
                    else_if_raws: Vec::new(),
                    else_raw: None,
                    else_body: None,
                    active_branch: IfBranch::Then,
                });
            }
            Rule::elseif_stmt => {
                if let Some(OpenFrame::If {
                    else_ifs,
                    else_if_raws,
                    active_branch,
                    ..
                }) = stack.last_mut()
                {
                    let trimmed = raw_slice.trim();
                    let lower = trimmed.to_lowercase();
                    let start_idx = lower.find("if").map(|i| i + 2).unwrap_or(0);
                    let end_idx = lower.rfind("then").unwrap_or(trimmed.len());
                    let cond = trimmed[start_idx..end_idx].trim().to_string();
                    else_ifs.push((cond, Vec::new()));
                    else_if_raws.push(raw_slice);
                    *active_branch = IfBranch::ElseIf(else_ifs.len() - 1);
                }
            }
            Rule::else_stmt => {
                if let Some(OpenFrame::If {
                    else_raw,
                    else_body,
                    active_branch,
                    ..
                }) = stack.last_mut()
                {
                    *else_raw = Some(raw_slice);
                    if else_body.is_none() {
                        *else_body = Some(Vec::new());
                    }
                    *active_branch = IfBranch::Else;
                }
            }
            Rule::endif_stmt => {
                if matches!(stack.last(), Some(OpenFrame::If { .. })) {
                    if let Some(frame) = stack.pop() {
                        push_stmt(frame.into_statement(raw_slice), root, stack);
                    }
                }
            }
            Rule::while_stmt => {
                let mut cond = String::new();
                for p in inner.into_inner() {
                    if p.as_rule() == Rule::LINE_REST {
                        cond = p.as_str().trim().to_string();
                    }
                }
                stack.push(OpenFrame::Loop {
                    kind: CstLoopKind::While,
                    condition: cond,
                    open_raw: raw_slice,
                    body: Vec::new(),
                });
            }
            Rule::do_stmt => {
                stack.push(OpenFrame::Loop {
                    kind: CstLoopKind::DoUntil,
                    condition: String::new(),
                    open_raw: raw_slice,
                    body: Vec::new(),
                });
            }
            Rule::endwhile_stmt => {
                if matches!(stack.last(), Some(OpenFrame::Loop { .. })) {
                    if let Some(frame) = stack.pop() {
                        push_stmt(frame.into_statement(raw_slice), root, stack);
                    }
                }
            }
            Rule::until_stmt => {
                let mut cond = String::new();
                for p in inner.into_inner() {
                    if p.as_rule() == Rule::LINE_REST {
                        cond = p.as_str().trim().to_string();
                    }
                }
                if let Some(OpenFrame::Loop { condition, .. }) = stack.last_mut() {
                    *condition = cond;
                    if let Some(frame) = stack.pop() {
                        push_stmt(frame.into_statement(raw_slice), root, stack);
                    }
                }
            }
            Rule::event_chain => {
                let chain = parse_event_chain(inner, src);
                push_stmt(CstStatement::Chain(chain), root, stack);
            }
            Rule::vertex_target => {
                let target = parse_vertex_target(inner, src);
                push_stmt(CstStatement::VertexDecl(target), root, stack);
            }
            _ => {}
        }
    }
}

fn extract_color_or_var(pair: Pair<Rule>) -> Option<String> {
    for p in pair.into_inner() {
        if p.as_rule() == Rule::color_or_variable {
            return Some(p.as_str().trim().to_string());
        }
    }
    None
}

fn parse_theme_block(pair: Pair<Rule>, src: &str) -> (String, Vec<CstThemeItem>, String) {
    let block_span = pair.as_span();
    let close_brace = block_span.end().saturating_sub(1);
    let mut open_raw = String::from("theme {");
    let mut cursor: Option<usize> = None;
    let mut entries = Vec::new();

    for e in pair.into_inner() {
        match e.as_rule() {
            Rule::THEME_KW => {
                if let Some(brace_idx) =
                    find_open_brace_outside_comments(src, e.as_span().end(), close_brace)
                {
                    open_raw = src[block_span.start()..=brace_idx].to_string();
                    cursor = Some(brace_idx + 1);
                }
            }
            Rule::theme_entry => {
                let entry_start = e.as_span().start();
                let entry_end =
                    extend_past_optional_semicolon(src, effective_pair_end(&e), close_brace);
                if let Some(c) = cursor {
                    if entry_start > c {
                        for (is_comment, text) in split_gap_verbatim(&src[c..entry_start]) {
                            if is_comment {
                                entries.push(CstThemeItem::Comment { text });
                            } else {
                                entries.push(CstThemeItem::Whitespace { raw: text });
                            }
                        }
                    }
                }
                let entry_raw = src[entry_start..entry_end].to_string();
                let mut key = String::new();
                let mut value = String::new();
                for p in e.into_inner() {
                    match p.as_rule() {
                        Rule::theme_key => key = p.as_str().trim().to_string(),
                        Rule::theme_value => value = p.as_str().trim().to_string(),
                        _ => {}
                    }
                }
                if !key.is_empty() {
                    entries.push(CstThemeItem::Property {
                        key,
                        value,
                        raw: Some(entry_raw),
                    });
                }
                cursor = Some(entry_end);
            }
            _ => {}
        }
    }

    if let Some(c) = cursor {
        if close_brace > c {
            for (is_comment, text) in split_gap_verbatim(&src[c..close_brace]) {
                if is_comment {
                    entries.push(CstThemeItem::Comment { text });
                } else {
                    entries.push(CstThemeItem::Whitespace { raw: text });
                }
            }
        }
    }

    let close_raw = src[close_brace..block_span.end()].to_string();
    (open_raw, entries, close_raw)
}

fn parse_layout_block(pair: Pair<Rule>, src: &str) -> (String, Vec<CstLayoutItem>, String) {
    let block_span = pair.as_span();
    let close_brace = block_span.end().saturating_sub(1);
    let mut open_raw = String::from("layout {");
    for inner in pair.clone().into_inner() {
        if inner.as_rule() == Rule::LAYOUT_KW {
            if let Some(brace_idx) =
                find_open_brace_outside_comments(src, inner.as_span().end(), close_brace)
            {
                open_raw = src[block_span.start()..=brace_idx].to_string();
            }
            break;
        }
    }
    let items = parse_layout_block_items(pair, src);
    let close_raw = src[close_brace..block_span.end()].to_string();
    (open_raw, items, close_raw)
}

fn parse_layout_block_items(pair: Pair<Rule>, src: &str) -> Vec<CstLayoutItem> {
    let parse_targets = |list_pair: Pair<Rule>| -> Vec<String> {
        list_pair
            .into_inner()
            .filter(|p| p.as_rule() == Rule::layout_target)
            .map(|p| p.as_str().trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    };

    let block_span = pair.as_span();
    let close_brace = block_span.end().saturating_sub(1);
    let mut cursor: Option<usize> = None;
    let mut items = Vec::new();
    for entry in pair.into_inner() {
        if entry.as_rule() == Rule::LAYOUT_KW {
            cursor = find_open_brace_outside_comments(src, entry.as_span().end(), close_brace)
                .map(|idx| idx + 1);
            continue;
        }
        let entry_start = entry.as_span().start();
        let entry_end =
            extend_past_optional_semicolon(src, effective_pair_end(&entry), close_brace);
        if let Some(c) = cursor {
            if entry_start > c {
                for (is_comment, text) in split_gap_verbatim(&src[c..entry_start]) {
                    if is_comment {
                        items.push(CstLayoutItem::Comment { text });
                    } else {
                        items.push(CstLayoutItem::Whitespace { raw: text });
                    }
                }
            }
        }
        let entry_raw = src[entry_start..entry_end].to_string();
        match entry.as_rule() {
            Rule::layout_order_constraint => {
                let mut target_lists: Vec<Vec<String>> = Vec::new();
                let mut ops: Vec<OrderRelation> = Vec::new();
                for p in entry.into_inner() {
                    match p.as_rule() {
                        Rule::layout_target_list => target_lists.push(parse_targets(p)),
                        Rule::layout_order_op => {
                            let rel = if p.as_str().trim().eq_ignore_ascii_case("after") {
                                OrderRelation::After
                            } else {
                                OrderRelation::Before
                            };
                            ops.push(rel);
                        }
                        _ => {}
                    }
                }
                let is_single = ops.len() == 1;
                for (idx, rel) in ops.into_iter().enumerate() {
                    if let (Some(lhs), Some(rhs)) =
                        (target_lists.get(idx), target_lists.get(idx + 1))
                    {
                        if !lhs.is_empty() && !rhs.is_empty() {
                            items.push(CstLayoutItem::Constraint {
                                constraint: LayoutConstraint::Order {
                                    lhs: lhs.clone(),
                                    relation: rel,
                                    rhs: rhs.clone(),
                                },
                                raw: if is_single {
                                    Some(entry_raw.clone())
                                } else {
                                    None
                                },
                            });
                        }
                    }
                }
            }
            Rule::layout_prefix_constraint => {
                let mut kw = String::new();
                let mut targets = Vec::new();
                for p in entry.into_inner() {
                    match p.as_rule() {
                        Rule::layout_prefix_kw => kw = p.as_str().trim().to_lowercase(),
                        Rule::layout_target_list => targets = parse_targets(p),
                        _ => {}
                    }
                }
                if !targets.is_empty() {
                    let c = match kw.as_str() {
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
                    if let Some(constraint) = c {
                        items.push(CstLayoutItem::Constraint {
                            constraint,
                            raw: Some(entry_raw),
                        });
                    }
                }
            }
            Rule::layout_entry => {
                let mut key = String::new();
                let mut value = String::new();
                for p in entry.into_inner() {
                    match p.as_rule() {
                        Rule::layout_key => key = p.as_str().trim().to_string(),
                        Rule::layout_value => value = p.as_str().trim().to_string(),
                        _ => {}
                    }
                }
                if !key.is_empty() {
                    items.push(CstLayoutItem::Property {
                        key,
                        value,
                        raw: Some(entry_raw),
                    });
                }
            }
            _ => {}
        }
        cursor = Some(entry_end);
    }
    if let Some(c) = cursor {
        if close_brace > c {
            for (is_comment, text) in split_gap_verbatim(&src[c..close_brace]) {
                if is_comment {
                    items.push(CstLayoutItem::Comment { text });
                } else {
                    items.push(CstLayoutItem::Whitespace { raw: text });
                }
            }
        }
    }
    items
}

fn parse_vertex_spec(
    list_item_pair: Pair<Rule>,
    src: &str,
    sep_before: Option<String>,
) -> CstVertexSpec {
    let start = list_item_pair.as_span().start();
    let end = effective_pair_end(&list_item_pair);
    let raw = strip_custom_shape_marker(&src[start..end]);

    let mut spec = CstVertexSpec::simple("");
    spec.sep_before = sep_before;
    spec.raw = Some(raw);

    for p in list_item_pair.into_inner() {
        match p.as_rule() {
            Rule::INLINE_STRING => spec.inline_label = Some(p.as_str().trim().to_string()),
            Rule::vertex_attrs => {
                for attr in p.into_inner() {
                    match attr.as_rule() {
                        Rule::vertex_name_spec => {
                            let mut shapes_or_custom = None;
                            let mut name_opt = None;
                            let mut bracket_opt = None;
                            let mut has_vertex_ident = false;
                            for np in attr.into_inner() {
                                match np.as_rule() {
                                    Rule::STYLES => {
                                        spec.style = Some(np.as_str().trim().to_string());
                                    }
                                    Rule::SHAPES => {
                                        shapes_or_custom = Some(np.as_str().trim().to_string());
                                    }
                                    Rule::custom_shape => {
                                        let raw_sh = np.as_str().trim();
                                        let clean = raw_sh
                                            .strip_prefix("__custom_shape__")
                                            .unwrap_or(raw_sh)
                                            .to_string();
                                        shapes_or_custom = Some(clean);
                                    }
                                    Rule::NAME => {
                                        name_opt = Some(np.as_str().trim().to_string());
                                    }
                                    Rule::NODE_BRACKET_LABEL => {
                                        bracket_opt = Some(crate::builder::extract_bracket_label_text(np.as_str()));
                                    }
                                    Rule::vertex_ident => {
                                        has_vertex_ident = true;
                                        for vp in np.into_inner() {
                                            match vp.as_rule() {
                                                Rule::NAME => {
                                                    name_opt = Some(vp.as_str().trim().to_string());
                                                }
                                                Rule::NODE_BRACKET_LABEL => {
                                                    bracket_opt = Some(
                                                        crate::builder::extract_bracket_label_text(
                                                            vp.as_str(),
                                                        ),
                                                    );
                                                }
                                                _ => {}
                                            }
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            if let Some(n) = name_opt {
                                spec.shape = shapes_or_custom;
                                spec.name = n;
                                spec.bracket_label = bracket_opt;
                            } else if has_vertex_ident && bracket_opt.is_some() {
                                // Freeform `[Visual Text]` (optionally preceded by a shape like `diamond [Is Valid?]`)
                                spec.shape = shapes_or_custom;
                                spec.name = String::new();
                                spec.bracket_label = bracket_opt;
                            } else if let Some(sh) = shapes_or_custom {
                                spec.name = sh;
                                spec.bracket_label = bracket_opt;
                            }
                        }
                        Rule::COMPASS => spec.compass = Some(attr.as_str().trim().to_string()),
                        Rule::color_or_variable => {
                            spec.color = Some(attr.as_str().trim().to_string());
                        }
                        Rule::IMAGE => spec.image = Some(attr.as_str().trim().to_string()),
                        Rule::WEIGHT => spec.weight = Some(attr.as_str().trim().to_string()),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    spec
}

fn parse_vertex_target(pair: Pair<Rule>, src: &str) -> CstTarget {
    for p in pair.into_inner() {
        match p.as_rule() {
            Rule::list_item => return CstTarget::Item(parse_vertex_spec(p, src, None)),
            Rule::vertex_list => {
                let mut items = Vec::new();
                let mut prev_end: Option<usize> = None;
                for item_pair in p.into_inner() {
                    if item_pair.as_rule() == Rule::list_item {
                        let start = item_pair.as_span().start();
                        let end = effective_pair_end(&item_pair);
                        let sep = prev_end.map(|pe| src[pe..start].to_string());
                        items.push(parse_vertex_spec(item_pair, src, sep));
                        prev_end = Some(end);
                    }
                }
                return CstTarget::List(items);
            }
            Rule::inner_graph => {
                let ig_span = p.as_span();
                let mut cursor = ig_span.start() + 1; // right after '('
                let close_paren = ig_span.end().saturating_sub(1); // right before ')'
                let mut inner_stmts = Vec::new();
                let mut inner_stack = Vec::new();
                for st in p.into_inner() {
                    if st.as_rule() == Rule::statement {
                        let st_start = st.as_span().start();
                        let st_end = effective_pair_end(&st);
                        if st_start > cursor {
                            push_gap_verbatim(
                                &src[cursor..st_start],
                                &mut inner_stmts,
                                &mut inner_stack,
                            );
                        }
                        parse_statement_into(st, src, &mut inner_stmts, &mut inner_stack);
                        cursor = st_end;
                    }
                }
                if close_paren > cursor {
                    push_gap_verbatim(&src[cursor..close_paren], &mut inner_stmts, &mut inner_stack);
                }
                while let Some(frame) = inner_stack.pop() {
                    inner_stmts.push(frame.into_statement(String::new()));
                }
                return CstTarget::InnerGraph(inner_stmts);
            }
            _ => {}
        }
    }
    CstTarget::Item(CstVertexSpec::simple(""))
}

fn parse_connector(pair: Pair<Rule>, src: &str) -> CstConnector {
    let start = pair.as_span().start();
    let end = effective_pair_end(&pair);
    let mut conn = CstConnector::simple(">");
    conn.raw = Some(strip_custom_shape_marker(&src[start..end]));
    let mut seen_event = false;
    for p in pair.into_inner() {
        match p.as_rule() {
            Rule::COMPASS => {
                if !seen_event {
                    conn.lcompass = Some(p.as_str().trim().to_string());
                } else {
                    conn.rcompass = Some(p.as_str().trim().to_string());
                }
            }
            Rule::EVENT => {
                conn.operator = p.as_str().trim().to_string();
                seen_event = true;
            }
            Rule::color_or_variable | Rule::edge_color_or_variable => {
                conn.color = Some(p.as_str().trim().to_string());
            }
            Rule::WEIGHT => conn.weight = Some(p.as_str().trim().to_string()),
            Rule::INLINE_STRING => {
                if !seen_event {
                    conn.tail_label = Some(p.as_str().trim().to_string());
                } else {
                    conn.inline_label = Some(p.as_str().trim().to_string());
                }
            }
            _ => {}
        }
    }
    conn
}

fn parse_event_chain(pair: Pair<Rule>, src: &str) -> CstChain {
    let mut head: Option<CstTarget> = None;
    let mut pending_conn: Option<(String, CstConnector, usize)> = None;
    let mut steps = Vec::new();
    let mut label = None;
    let mut label_raw = None;
    let mut last_target_end: usize = pair.as_span().start();

    for p in pair.into_inner() {
        match p.as_rule() {
            Rule::vertex_target => {
                let t_start = p.as_span().start();
                let t_end = effective_pair_end(&p);
                let t = parse_vertex_target(p, src);
                if head.is_none() {
                    head = Some(t);
                } else if let Some((pre_op, conn, conn_end)) = pending_conn.take() {
                    let post_op = src[conn_end..t_start].to_string();
                    steps.push(CstChainStep {
                        pre_op: Some(pre_op),
                        connector: conn,
                        post_op: Some(post_op),
                        target: t,
                    });
                }
                last_target_end = t_end;
            }
            Rule::edge_connector => {
                let c_start = p.as_span().start();
                let c_end = effective_pair_end(&p);
                let pre_op = src[last_target_end..c_start].to_string();
                let conn = parse_connector(p, src);
                pending_conn = Some((pre_op, conn, c_end));
            }
            Rule::LABEL => {
                let l_end = p.as_span().end();
                label_raw = Some(strip_custom_shape_marker(&src[last_target_end..l_end]));
                let l = p.as_str().trim().trim_start_matches(';').trim().to_string();
                if !l.is_empty() {
                    label = Some(l);
                }
            }
            _ => {}
        }
    }

    CstChain {
        head: head.unwrap_or_else(|| CstTarget::Item(CstVertexSpec::simple(""))),
        steps,
        label,
        label_raw,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cst_preserves_fanout_and_desugars_equivalently() {
        let input = "a > (b, c, d)\n";
        let cst = CstDocument::parse(input).expect("CST parse failed");
        assert_eq!(cst.to_diagrammer(), input);

        let direct = AstBuilder::new().build(input).expect("direct build");
        let desugared = cst.desugar_to_canvas().expect("desugar_to_canvas");
        let direct_edges: Vec<_> = direct
            .get_edges()
            .into_iter()
            .map(|e| (e.left.clone(), e.right.clone()))
            .collect();
        let desugared_edges: Vec<_> = desugared
            .get_edges()
            .into_iter()
            .map(|e| (e.left.clone(), e.right.clone()))
            .collect();
        assert_eq!(direct_edges, desugared_edges);
        assert_eq!(direct_edges.len(), 3);
    }

    #[test]
    fn test_cst_preserves_cartesian_and_nested_subgraph_chains() {
        let input = "a, b > c, d > e\nb > (c > d, e > f) > z\n";
        let cst = CstDocument::parse(input).expect("CST parse failed");
        assert_eq!(cst.to_diagrammer(), input);

        let direct = AstBuilder::new().build(input).expect("direct build");
        let desugared = cst.desugar_to_canvas().expect("desugar_to_canvas");
        assert_eq!(direct.get_edges().len(), desugared.get_edges().len());
    }

    #[test]
    fn test_cst_surgical_append_edge_preserves_group_ownership() {
        let input = "a; RootNode\n{G1\n    b\n    c\n}\n{G2\n    d\n    e\n}\na > (b, c, d)\n";
        let mut cst = CstDocument::parse(input).expect("CST parse failed");
        cst.append_edge(None, "a", ">", "e");

        let emitted = cst.to_diagrammer();
        assert!(
            emitted.contains("a > (b, c, d)"),
            "Original fanout must stay intact:\n{}",
            emitted
        );
        assert!(
            emitted.contains("a > e"),
            "New edge must be appended:\n{}",
            emitted
        );

        let desugared = cst.desugar_to_canvas().expect("desugar_to_canvas");
        let edges: Vec<_> = desugared
            .get_edges()
            .into_iter()
            .map(|e| (e.left.clone(), e.right.clone()))
            .collect();
        assert_eq!(
            edges,
            vec![
                ("a".into(), "b".into()),
                ("a".into(), "c".into()),
                ("a".into(), "d".into()),
                ("a".into(), "e".into()),
            ]
        );
    }

    #[test]
    fn test_cst_surgical_remove_edge_and_rename_preserve_composition() {
        let mut cst = CstDocument::parse("a > (b, c, d)\nlayout {\n    adjacent b, c, d\n}\n")
            .expect("CST parse failed");
        cst.rename_target("c", "c_new");
        assert!(cst.to_diagrammer().contains("a > (b, c_new, d)"));
        assert!(cst.to_diagrammer().contains("adjacent b, c_new, d"));

        assert!(cst.remove_edge("a", "c_new"));
        assert!(cst.to_diagrammer().contains("a > (b, d)"));
    }

    #[test]
    fn test_cst_verbatim_roundtrip_tabs_crlf_comments_and_alignment() {
        let input = "\
// Top banner\r\n\
\r\n\
VISUALIZER   layered // layered mode\r\n\
\r\n\
theme { // palette\r\n\
\tbackground: #ffffff; // light\r\n\
}\r\n\
\r\n\
layout { // root layout\r\n\
\tdirection: lr; // horizontal\r\n\
\r\n\
\tadjacent a,b // tight comma\r\n\
}\r\n\
\r\n\
group Services // backend\r\n\
\t// core link\r\n\
\ta  >  (\r\n\
\t\t// branch 1\r\n\
\t\tb,\r\n\
\t\t// branch 2\r\n\
\t\tc\r\n\
\t) // fanout\r\n\
group end // done\r\n\
\r\n\
// EOF without newline";

        let cst = CstDocument::parse(input).expect("CST parse failed");
        assert_eq!(cst.indent, "\t");
        assert_eq!(cst.eol, "\r\n");
        let emitted = cst.to_diagrammer();
        assert_eq!(
            emitted, input,
            "Full verbatim CST must reproduce tabs, CRLF, alignment, comments, and EOF byte-for-byte!"
        );

        let cst2 = CstDocument::parse(&emitted).expect("2nd-pass CST parse failed");
        assert_eq!(cst2, cst, "2nd-pass CST tree must be identical");

        // Self-validating raw check: mutating JSON field without clearing `raw` still emits new name!
        let mut mutated = cst.clone();
        if let Some(CstStatement::Group { statements, .. }) = mutated
            .statements
            .iter_mut()
            .find(|s| matches!(s, CstStatement::Group { .. }))
        {
            for st in statements {
                if let CstStatement::Chain(chain) = st {
                    if let CstTarget::Item(ref mut spec) = chain.head {
                        spec.name = "a_renamed".to_string(); // intentionally leave spec.raw untouched!
                    }
                }
            }
        }
        let mutated_code = mutated.to_diagrammer();
        assert!(
            mutated_code.contains("\ta_renamed  >  ("),
            "Mutating structured field without clearing raw must still emit updated name while keeping spacing:\n{}",
            mutated_code
        );
        assert!(
            mutated_code.contains("\r\n\tdirection: lr; // horizontal\r\n"),
            "Untouched lines must stay 100% verbatim:\n{}",
            mutated_code
        );
    }

    #[test]
    fn test_cst_comments_preserve_urls_and_never_corrupt_labels_on_delete() {
        let input = "\
// Header note
a > b; Visit https://www.google.com/
c > d // delete this edge
";
        let mut cst = CstDocument::parse(input).expect("CST parse failed");
        assert_eq!(cst.to_diagrammer(), input);

        assert!(cst.remove_edge("c", "d"));
        let emitted_after = cst.to_diagrammer();
        assert!(
            emitted_after.contains("a > b; Visit https://www.google.com/\n// delete this edge\n"),
            "Deleting c > d must keep comment on its own line without corrupting `;` label:\n{}",
            emitted_after
        );
        let desugared = cst.desugar_to_canvas().expect("desugar after delete");
        let edges = desugared.get_edges();
        assert_eq!(edges.len(), 1);
        assert_eq!(
            edges[0].label.as_deref(),
            Some("Visit https://www.google.com/")
        );
    }

    #[test]
    fn test_cst_bracketed_freeform_aliased_and_multiline_nodes() {
        let input = "\
[Hahah this is awesome]>[yes it is]
[is it really]>[Hahah this is awesome]

id1[this
could also be
pretty visuallyformatted shit]>node2

gw[API Gateway] > \"HTTPS\" (diamond [Is Valid?], cache[Redis] #38bdf8)
";
        let cst = CstDocument::parse(input).expect("CST parse failed");
        assert_eq!(
            cst.to_diagrammer(),
            input,
            "Bracketed freeform/aliased/multiline nodes must round-trip byte-for-byte!"
        );

        let cst2 = CstDocument::parse(&cst.to_diagrammer()).expect("2nd-pass parse failed");
        assert_eq!(cst2, cst, "2nd-pass CST tree must be identical");

        let canvas = cst.desugar_to_canvas().expect("desugar_to_canvas failed");
        let verts = canvas.get_flattened_vertices();
        let edges = canvas.get_edges();

        // `[Hahah this is awesome]` must deduplicate across lines 1 & 2 into ONE vertex
        let awesome_verts: Vec<_> = verts
            .iter()
            .filter(|v| v.get_label() == Some("Hahah this is awesome"))
            .collect();
        assert_eq!(
            awesome_verts.len(),
            1,
            "Repeated `[Hahah this is awesome]` must resolve to the same vertex"
        );
        let awesome_id = awesome_verts[0].get_name();
        assert!(
            edges.iter().any(|e| e.left == awesome_id),
            "First edge must leave `[Hahah this is awesome]`"
        );
        assert!(
            edges.iter().any(|e| e.right == awesome_id),
            "Second edge must enter the same `[Hahah this is awesome]` vertex"
        );

        // Aliased multi-line node `id1[this\ncould also be\npretty visuallyformatted shit]`
        let id1 = verts
            .iter()
            .find(|v| v.get_name() == "id1")
            .expect("id1 vertex missing");
        assert_eq!(
            id1.get_label(),
            Some("this\ncould also be\npretty visuallyformatted shit")
        );

        // Diamond freeform node & colored aliased node inside fan-out
        let valid_v = verts
            .iter()
            .find(|v| v.get_label() == Some("Is Valid?"))
            .expect("diamond [Is Valid?] missing");
        assert_eq!(valid_v.get_shape(), Some("diamond"));

        let cache_v = verts
            .iter()
            .find(|v| v.get_name() == "cache")
            .expect("cache[Redis] missing");
        assert_eq!(cache_v.get_label(), Some("Redis"));
        assert_eq!(cache_v.get_color(), Some("#38bdf8"));

        // Verify native Layered SVG renders `<tspan>` for multiline label, DOT escapes `\n`, Mermaid emits `<br/>`
        let layered_svg = crate::generators::make_generator("layered")
            .unwrap()
            .generate(&canvas);
        assert!(
            layered_svg.contains("<tspan") && layered_svg.contains("pretty visuallyformatted shit"),
            "Layered SVG must render multiline bracket label with <tspan>"
        );
        let dot_out = crate::generators::make_generator("dot")
            .unwrap()
            .generate(&canvas);
        assert!(
            dot_out.contains("this\\ncould also be\\npretty visuallyformatted shit"),
            "DOT must escape multiline newlines to \\n:\n{}",
            dot_out
        );
        let mmd_out = crate::generators::make_generator("mermaid_flowchart")
            .unwrap()
            .generate(&canvas);
        assert!(
            mmd_out.contains("this<br/>could also be<br/>pretty visuallyformatted shit"),
            "Mermaid must render multiline newlines as <br/>:\n{}",
            mmd_out
        );
    }

    #[test]
    fn test_cst_edge_tail_head_and_center_labels() {
        let input = concat!(
            "Order \"1\" > \"0..*\" LineItem; contains\n",
            "node\"edge start\">\"edge end\"node1; edge center\n",
            "a \"only tail\" > b; with center\n",
            "c \"\" > \"only head\" d; head plus center\n",
            "legacy > \"center edge label\" target\n",
            "src[API Gateway] \"req\" > \"resp\" dst[Auth Service]; authenticates\n",
        );

        let cst = CstDocument::parse(input).expect("CST parse failed");
        assert_eq!(cst.to_diagrammer(), input, "CST must roundtrip tail/head edge labels byte-for-byte");

        let canvas = cst.desugar_to_canvas().expect("desugar failed");
        let edges = canvas.get_edges();
        assert_eq!(edges.len(), 6);

        // 1. Order "1" > "0..*" LineItem; contains
        assert_eq!(edges[0].left, "Order");
        assert_eq!(edges[0].right, "LineItem");
        assert_eq!(edges[0].tail_label.as_deref(), Some("1"));
        assert_eq!(edges[0].head_label.as_deref(), Some("0..*"));
        assert_eq!(edges[0].label.as_deref(), Some("contains"));

        // 2. Tight zero-space syntax: node"edge start">"edge end"node1; edge center
        assert_eq!(edges[1].left, "node");
        assert_eq!(edges[1].right, "node1");
        assert_eq!(edges[1].tail_label.as_deref(), Some("edge start"));
        assert_eq!(edges[1].head_label.as_deref(), Some("edge end"));
        assert_eq!(edges[1].label.as_deref(), Some("edge center"));

        // 3. Tail + center only
        assert_eq!(edges[2].tail_label.as_deref(), Some("only tail"));
        assert_eq!(edges[2].head_label, None);
        assert_eq!(edges[2].label.as_deref(), Some("with center"));

        // 4. Empty tail "" enables head-only + center
        assert_eq!(edges[3].tail_label, None);
        assert_eq!(edges[3].head_label.as_deref(), Some("only head"));
        assert_eq!(edges[3].label.as_deref(), Some("head plus center"));

        // 5. Backward compatibility: `legacy > "center edge label" target` keeps center label
        assert_eq!(edges[4].tail_label, None);
        assert_eq!(edges[4].head_label, None);
        assert_eq!(edges[4].label.as_deref(), Some("center edge label"));

        // 6. Combined bracketed nodes + tail/head/center edge labels!
        assert_eq!(edges[5].left, "src");
        assert_eq!(edges[5].right, "dst");
        assert_eq!(edges[5].tail_label.as_deref(), Some("req"));
        assert_eq!(edges[5].head_label.as_deref(), Some("resp"));
        assert_eq!(edges[5].label.as_deref(), Some("authenticates"));

        // DOT emits taillabel + headlabel + label
        let dot_out = crate::generators::make_generator("dot").unwrap().generate(&canvas);
        assert!(dot_out.contains("taillabel=\"1\"") && dot_out.contains("headlabel=\"0..*\"") && dot_out.contains("label=\"contains\""), "DOT output:\n{}", dot_out);

        // Mermaid Class emits native cardinality syntax (swapping tail/head when arrow direction reverses)
        let mmd_class = crate::generators::make_generator("mermaid_class").unwrap().generate(&canvas);
        assert!(mmd_class.contains("LineItem \"0..*\" <|-- \"1\" Order : contains"), "Mermaid Class output:\n{}", mmd_class);

        // Native Layered SVG emits tail, head, and center label elements
        let layered_svg = crate::generators::make_generator("layered").unwrap().generate(&canvas);
        assert!(layered_svg.contains("dl-edge-tail-label") && layered_svg.contains(">1</text>"));
        assert!(layered_svg.contains("dl-edge-head-label") && layered_svg.contains(">0..*</text>"));
        assert!(layered_svg.contains(">contains</text>"));
    }
}
