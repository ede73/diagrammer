use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Allowed defaults in GraphContainer
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllowedDefaults {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edgecolor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub groupcolor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vertexcolor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vertextextcolor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edgetextcolor: Option<String>,
}

/// Compass direction / port for edges (e.g., :n, :ne, :e, :se, :s, :sw, :w, :nw)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompassPoint {
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
    Nw,
    Custom(String),
}

/// Compact representation of a vertex reference in edges and root vertices
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VertexRef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub textcolor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_is_percent: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autoedge: Option<bool>,
}

impl VertexRef {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            label: None,
            shape: None,
            image: None,
            style: None,
            color: None,
            textcolor: None,
            url: None,
            weight: None,
            weight_is_percent: None,
            autoedge: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArrowType {
    None,
    Normal,
    Double,
    Flat,
}

/// Compact edge reference
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EdgeRef {
    #[serde(rename = "edgeType")]
    pub edge_type: String,
    pub left: String,
    pub right: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tail_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_is_percent: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub textcolor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lcompass: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rcompass: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arrowhead: Option<String>,
    #[serde(skip)]
    pub parent: Option<String>,
    #[serde(skip)]
    pub has_explicit_color: bool,
    #[serde(skip)]
    pub has_explicit_textcolor: bool,
}

pub type GraphEdge = EdgeRef;

impl EdgeRef {
    pub fn new(edge_type: impl Into<String>, left: impl Into<String>, right: impl Into<String>) -> Self {
        Self {
            edge_type: edge_type.into(),
            left: left.into(),
            right: right.into(),
            label: None,
            tail_label: None,
            head_label: None,
            weight: None,
            weight_is_percent: None,
            color: None,
            textcolor: None,
            url: None,
            lcompass: None,
            rcompass: None,
            style: None,
            arrowhead: None,
            parent: None,
            has_explicit_color: false,
            has_explicit_textcolor: false,
        }
    }

    pub fn line_type(&self) -> &str {
        for c in self.edge_type.chars().rev() {
            match c {
                '.' => return "dotted",
                '-' => return "dashed",
                '=' => return "double",
                '/' => return "broken",
                _ => {}
            }
        }
        "normal"
    }

    pub fn left_arrow_type(&self) -> ArrowType {
        if self.edge_type.starts_with("<<") {
            ArrowType::Double
        } else if self.edge_type.starts_with('<') {
            ArrowType::Normal
        } else if self.edge_type.starts_with('|') {
            ArrowType::Flat
        } else {
            ArrowType::None
        }
    }

    pub fn right_arrow_type(&self) -> ArrowType {
        if self.edge_type.ends_with(">>") {
            ArrowType::Double
        } else if self.edge_type.ends_with('>') {
            ArrowType::Normal
        } else if self.edge_type.ends_with('|') {
            ArrowType::Flat
        } else {
            ArrowType::None
        }
    }
}

/// Objects contained in a GraphContainer
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum GraphObject {
    Edge {
        #[serde(rename = "GraphEdge")]
        edge: EdgeRef,
    },
    VertexRef {
        #[serde(rename = "GraphVertex")]
        vertex: VertexRef,
    },
    Group(Box<GraphGroup>),
    Vertex(GraphVertex),
    Reference(GraphReference),
}

impl GraphObject {
    pub fn get_name(&self) -> &str {
        match self {
            GraphObject::Edge { .. } => "",
            GraphObject::VertexRef { vertex } => &vertex.name,
            GraphObject::Group(g) => &g.name,
            GraphObject::Vertex(v) => &v.name,
            GraphObject::Reference(r) => &r.name,
        }
    }

    pub fn get_label(&self) -> Option<&str> {
        match self {
            GraphObject::Group(g) => g.label.as_deref(),
            GraphObject::Vertex(v) => v.label.as_deref(),
            GraphObject::VertexRef { vertex } => vertex.label.as_deref(),
            GraphObject::Edge { edge } => edge.label.as_deref(),
            GraphObject::Reference(_) => None,
        }
    }

    pub fn get_color(&self) -> Option<&str> {
        match self {
            GraphObject::Group(g) => g.color.as_deref(),
            GraphObject::Vertex(v) => v.color.as_deref(),
            GraphObject::VertexRef { vertex } => vertex.color.as_deref(),
            GraphObject::Edge { edge } => edge.color.as_deref(),
            GraphObject::Reference(_) => None,
        }
    }

    pub fn get_textcolor(&self) -> Option<&str> {
        match self {
            GraphObject::Group(g) => g.textcolor.as_deref(),
            GraphObject::Vertex(v) => v.textcolor.as_deref(),
            GraphObject::VertexRef { vertex } => vertex.textcolor.as_deref(),
            GraphObject::Edge { edge } => edge.textcolor.as_deref(),
            _ => None,
        }
    }

    pub fn get_url(&self) -> Option<&str> {
        match self {
            GraphObject::Group(_) => None,
            GraphObject::Vertex(v) => v.url.as_deref(),
            GraphObject::VertexRef { vertex } => vertex.url.as_deref(),
            GraphObject::Edge { edge } => edge.url.as_deref(),
            _ => None,
        }
    }

    pub fn get_shape(&self) -> Option<&str> {
        match self {
            GraphObject::Vertex(v) => v.shape.as_deref(),
            GraphObject::VertexRef { vertex } => vertex.shape.as_deref(),
            GraphObject::Reference(r) => r.shape.as_deref(),
            _ => None,
        }
    }

    pub fn get_image(&self) -> Option<&str> {
        match self {
            GraphObject::Vertex(v) => v.image.as_deref(),
            GraphObject::VertexRef { vertex } => vertex.image.as_deref(),
            GraphObject::Reference(r) => r.image.as_deref(),
            _ => None,
        }
    }

    pub fn get_style(&self) -> Option<&str> {
        match self {
            GraphObject::Vertex(v) => v.style.as_deref(),
            GraphObject::VertexRef { vertex } => vertex.style.as_deref(),
            _ => None,
        }
    }

    pub fn get_weight(&self) -> Option<f64> {
        match self {
            GraphObject::Vertex(v) => v.weight,
            GraphObject::VertexRef { vertex } => vertex.weight,
            GraphObject::Edge { edge } => edge.weight,
            _ => None,
        }
    }

    pub fn get_weight_is_percent(&self) -> bool {
        match self {
            GraphObject::Vertex(v) => v.weight_is_percent.unwrap_or(false),
            GraphObject::VertexRef { vertex } => vertex.weight_is_percent.unwrap_or(false),
            GraphObject::Edge { edge } => edge.weight_is_percent.unwrap_or(false),
            _ => false,
        }
    }

    pub fn is_group(&self) -> bool {
        matches!(self, GraphObject::Group(_))
    }

    pub fn is_reference(&self) -> bool {
        matches!(self, GraphObject::Reference(_))
    }

    pub fn is_vertex(&self) -> bool {
        matches!(self, GraphObject::Vertex(_) | GraphObject::VertexRef { .. })
    }

    pub fn is_edge(&self) -> bool {
        matches!(self, GraphObject::Edge { .. })
    }
}

/// Canonical GraphVertex representation
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphVertex {
    #[serde(rename = "__PSEUDOTYPE")]
    pub pseudo_type: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub textcolor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_is_percent: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autoedge: Option<bool>,
}

impl GraphVertex {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            pseudo_type: "GraphVertex".to_string(),
            name: name.into(),
            label: None,
            shape: None,
            image: None,
            style: None,
            color: None,
            textcolor: None,
            url: None,
            weight: None,
            weight_is_percent: None,
            autoedge: None,
        }
    }
}

/// Canonical GraphReference representation
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphReference {
    #[serde(rename = "__PSEUDOTYPE")]
    pub pseudo_type: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

impl GraphReference {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            pseudo_type: "GraphReference".to_string(),
            name: name.into(),
            shape: None,
            image: None,
        }
    }
}

/// Canonical GraphGroup / Subgraph / Container representation
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphGroup {
    #[serde(rename = "__PSEUDOTYPE")]
    pub pseudo_type: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(rename = "_ROOTVERTICES")]
    pub root_vertices: Vec<GraphObject>,
    pub defaults: AllowedDefaults,
    pub equal: Vec<GraphObject>,
    #[serde(rename = "_OBJECTS")]
    pub objects: Vec<GraphObject>,
    #[serde(rename = "isInnerGraph")]
    pub is_inner_graph: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exitvertex: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conditional: Option<String>,
    #[serde(rename = "_conditionalEntryEdge", skip_serializing_if = "Option::is_none")]
    pub conditional_entry_edge: Option<String>,
    #[serde(rename = "_conditionalExitEdge", skip_serializing_if = "Option::is_none")]
    pub conditional_exit_edge: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub textcolor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visualizer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debug: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<LayoutConfig>,
    #[serde(skip)]
    pub chain_terminals: Vec<String>,
    #[serde(skip)]
    pub is_scoped: bool,
}

impl GraphGroup {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            pseudo_type: "GraphGroup".to_string(),
            name: name.into(),
            label: None,
            root_vertices: Vec::new(),
            defaults: AllowedDefaults::default(),
            equal: Vec::new(),
            objects: Vec::new(),
            is_inner_graph: false,
            exitvertex: None,
            conditional: None,
            conditional_entry_edge: None,
            conditional_exit_edge: None,
            color: None,
            textcolor: None,
            visualizer: None,
            debug: None,
            layout: None,
            chain_terminals: Vec::new(),
            is_scoped: false,
        }
    }

    pub fn get_objects(&self, allow_references: bool) -> Vec<&GraphObject> {
        self.objects
            .iter()
            .filter(|obj| match obj {
                GraphObject::Edge { .. } => false,
                GraphObject::Reference(_) => allow_references,
                _ => true,
            })
            .collect()
    }

    /// Recursively flattens all groups and returns only Vertex / VertexRef objects in declaration order.
    pub fn get_flattened_vertices(&self) -> Vec<&GraphObject> {
        fn collect<'a>(objects: &'a [GraphObject], out: &mut Vec<&'a GraphObject>) {
            for obj in objects {
                match obj {
                    GraphObject::Group(grp) => collect(&grp.objects, out),
                    GraphObject::Vertex(_) | GraphObject::VertexRef { .. } => out.push(obj),
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        collect(&self.objects, &mut out);
        out
    }

    /// Recursively collects the names of all Group containers in the canvas.
    pub fn get_group_names(&self) -> std::collections::HashSet<String> {
        fn collect(objects: &[GraphObject], out: &mut std::collections::HashSet<String>) {
            for obj in objects {
                if let GraphObject::Group(grp) = obj {
                    if !grp.name.is_empty() {
                        out.insert(grp.name.clone());
                    }
                    collect(&grp.objects, out);
                }
            }
        }
        let mut out = std::collections::HashSet::new();
        collect(&self.objects, &mut out);
        out
    }
}

/// Theme configuration block in Diagrammer DSL (`theme { ... }`)
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fontsize: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vertexcolor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vertextextcolor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edgecolor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edgetextcolor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub groupcolor: Option<String>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub properties: HashMap<String, String>,
}

impl ThemeConfig {
    pub fn get(&self, key: &str) -> Option<&str> {
        match key.to_lowercase().as_str() {
            "font" | "font-family" | "fontname" => self.font.as_deref(),
            "fontsize" | "font-size" | "size" => self.fontsize.as_deref(),
            "color" | "textcolor" | "fontcolor" => self.color.as_deref(),
            "background" | "bgcolor" | "bg" | "canvas" => self.background.as_deref(),
            "vertexcolor" | "vertex-color" | "nodecolor" | "node-color" | "fill" => self.vertexcolor.as_deref(),
            "vertextextcolor" | "vertex-textcolor" | "nodetextcolor" | "node-textcolor" => self.vertextextcolor.as_deref(),
            "edgecolor" | "edge-color" | "linecolor" | "line-color" | "stroke" => self.edgecolor.as_deref(),
            "edgetextcolor" | "edge-textcolor" => self.edgetextcolor.as_deref(),
            "groupcolor" | "group-color" => self.groupcolor.as_deref(),
            other => self.properties.get(other).map(|s| s.as_str()),
        }
    }

    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        let v = value.into();
        match key.to_lowercase().as_str() {
            "font" | "font-family" | "fontname" => self.font = Some(v),
            "fontsize" | "font-size" | "size" => self.fontsize = Some(v),
            "color" | "textcolor" | "fontcolor" => self.color = Some(v),
            "background" | "bgcolor" | "bg" | "canvas" => self.background = Some(v),
            "vertexcolor" | "vertex-color" | "nodecolor" | "node-color" | "fill" => self.vertexcolor = Some(v),
            "vertextextcolor" | "vertex-textcolor" | "nodetextcolor" | "node-textcolor" => self.vertextextcolor = Some(v),
            "edgecolor" | "edge-color" | "linecolor" | "line-color" | "stroke" => self.edgecolor = Some(v),
            "edgetextcolor" | "edge-textcolor" => self.edgetextcolor = Some(v),
            "groupcolor" | "group-color" => self.groupcolor = Some(v),
            _ => {
                self.properties.insert(key.to_string(), v);
            }
        }
    }
}

/// Flow-axis relative ordering operator (`before` / `after`)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OrderRelation {
    Before,
    After,
}

/// Screen-absolute compass wall anchor in final rendered space (`north`/`south`/`east`/`west`)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompassWall {
    North,
    South,
    East,
    West,
}

impl CompassWall {
    pub fn as_str(&self) -> &'static str {
        match self {
            CompassWall::North => "north",
            CompassWall::South => "south",
            CompassWall::East => "east",
            CompassWall::West => "west",
        }
    }
}

/// Declarative spatial layout constraint scoped to the active container (root canvas or group)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LayoutConstraint {
    /// Relative flow-axis ordering (`A, B before C, D` or `A after B`)
    Order {
        lhs: Vec<String>,
        relation: OrderRelation,
        rhs: Vec<String>,
    },
    /// Pin targets to the leading extreme of the flow axis (`first a, b`)
    First { targets: Vec<String> },
    /// Pin targets to the terminal extreme of the flow axis (`last a, b`)
    Last { targets: Vec<String> },
    /// Place targets on the same flow-axis tier/rank (`align a, b, c`)
    Align { targets: Vec<String> },
    /// Glue targets directly adjacent on the same tier in exact written order (`adjacent a, b, c`)
    Adjacent { targets: Vec<String> },
    /// Soft proximity clustering hint (`together a, b, c`)
    Together { targets: Vec<String> },
    /// Anchor targets to a rendered bounding wall (`north`/`south`/`east`/`west`)
    Wall {
        wall: CompassWall,
        targets: Vec<String>,
    },
}

/// Layout configuration block in Diagrammer DSL (`layout { ... }`)
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direction: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub padding: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nodesep: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ranksep: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edgesize: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margin: Option<String>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub properties: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub constraints: Vec<LayoutConstraint>,
}

impl LayoutConfig {
    pub fn get(&self, key: &str) -> Option<&str> {
        match key.to_lowercase().as_str() {
            "engine" | "visualizer" | "layout" => self.engine.as_deref(),
            "direction" | "dir" | "orientation" => self.direction.as_deref(),
            "padding" | "node-padding" | "nodepadding" => self.padding.as_deref(),
            "nodesep" | "node-sep" | "nodeseparation" | "node-separation" => self.nodesep.as_deref(),
            "ranksep" | "rank-sep" | "rankseparation" | "rank-separation" => self.ranksep.as_deref(),
            "edgesize" | "edge-size" | "edgewidth" | "edge-width" => self.edgesize.as_deref(),
            "margin" => self.margin.as_deref(),
            other => self.properties.get(other).map(|s| s.as_str()),
        }
    }

    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        let v = value.into();
        match key.to_lowercase().as_str() {
            "engine" | "visualizer" | "layout" => self.engine = Some(v),
            "direction" | "dir" | "orientation" => self.direction = Some(v),
            "padding" | "node-padding" | "nodepadding" => self.padding = Some(v),
            "nodesep" | "node-sep" | "nodeseparation" | "node-separation" => self.nodesep = Some(v),
            "ranksep" | "rank-sep" | "rankseparation" | "rank-separation" => self.ranksep = Some(v),
            "edgesize" | "edge-size" | "edgewidth" | "edge-width" => self.edgesize = Some(v),
            "margin" => self.margin = Some(v),
            _ => {
                self.properties.insert(key.to_string(), v);
            }
        }
    }
}

/// Returns true if a direction string denotes a horizontal / left-to-right flow.
pub fn is_landscape_direction(dir: Option<&str>) -> bool {
    matches!(
        dir.map(|s| s.trim().to_lowercase()).as_deref(),
        Some("landscape") | Some("lr") | Some("left-right") | Some("horizontal")
    )
}

/// Parsing context state captured during parse
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ParsingContext {
    #[serde(rename = "CURRENTCONTAINER", skip_serializing_if = "Option::is_none")]
    pub current_container: Option<String>,
    #[serde(rename = "CONTAINER_EXIT", skip_serializing_if = "Option::is_none")]
    pub container_exit: Option<usize>,
    #[serde(rename = "GRAPHINNER_INDEX", skip_serializing_if = "Option::is_none")]
    pub graphinner_index: Option<usize>,
    #[serde(rename = "GROUPIDS", skip_serializing_if = "Option::is_none")]
    pub group_ids: Option<usize>,
    #[serde(rename = "VARIABLES", default)]
    pub variables: HashMap<String, String>,
}

/// Geometry primitive representation inside a user-defined node shape
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeometryPrimitive {
    pub kind: String,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub attributes: HashMap<String, String>,
}

/// Body of a user-defined node shape template
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "content")]
pub enum NodeShapeBody {
    Svg(String),
    Primitives(Vec<GeometryPrimitive>),
}

/// Optional fallback rendering specification for non-SVG generators (DOT, Mermaid, etc.)
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShapeSubstitute {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub textcolor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
}

/// Axis-aligned rectangle in a custom shape's coordinate space (`bounds(...)` / `textbox(...)`)
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ShapeRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// 2D point in a custom shape's coordinate space (`ports { n (x=30, y=2) }`)
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ShapePoint {
    pub x: f64,
    pub y: f64,
}

/// User-defined node shape template (`define <name>(width=W, height=H) { ... }`)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeShapeTemplate {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    pub body: NodeShapeBody,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub substitute: Option<ShapeSubstitute>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<ShapeRect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub textbox: Option<ShapeRect>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub ports: HashMap<String, ShapePoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotate: Option<f64>,
}

impl NodeShapeTemplate {
    /// Returns the effective coordinate viewport for this shape:
    /// explicit `bounds(...)` if present, otherwise the inline `<svg viewBox="...">`,
    /// otherwise `(0, 0, width, height)`.
    pub fn viewbox_rect(&self) -> ShapeRect {
        if let Some(b) = self.bounds {
            return b;
        }
        if let NodeShapeBody::Svg(ref raw_svg) = self.body {
            if let Some(vb) = Self::parse_svg_viewbox(raw_svg) {
                return vb;
            }
        }
        ShapeRect {
            x: 0.0,
            y: 0.0,
            width: self.width.unwrap_or(100.0).max(1.0),
            height: self.height.unwrap_or(60.0).max(1.0),
        }
    }

    fn parse_svg_viewbox(raw_svg: &str) -> Option<ShapeRect> {
        let lower = raw_svg.to_ascii_lowercase();
        let vb_idx = lower.find("viewbox")?;
        let rest = raw_svg[vb_idx + 7..].trim_start();
        let eq_idx = rest.find('=')?;
        let after_eq = rest[eq_idx + 1..].trim();
        let q = after_eq.chars().next()?;
        if q != '"' && q != '\'' {
            return None;
        }
        let val = &after_eq[1..];
        let end_q = val.find(q)?;
        let nums: Vec<f64> = val[..end_q]
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<f64>().ok())
            .collect();
        if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
            Some(ShapeRect {
                x: nums[0],
                y: nums[1],
                width: nums[2],
                height: nums[3],
            })
        } else {
            None
        }
    }

    /// Rotates a point `(px, py)` clockwise by `deg` degrees around `(cx, cy)` (SVG Y-down coords).
    pub fn rotate_point_cw(px: f64, py: f64, cx: f64, cy: f64, deg: f64) -> (f64, f64) {
        if deg.abs() < 1e-9 {
            return (px, py);
        }
        let rad = deg.to_radians();
        let cos_a = rad.cos();
        let sin_a = rad.sin();
        let dx = px - cx;
        let dy = py - cy;
        (cx + dx * cos_a - dy * sin_a, cy + dx * sin_a + dy * cos_a)
    }

    /// Maps a point in the shape's viewBox coordinate space (applying `rotate` clockwise around
    /// the viewBox center) into rendered canvas coordinates `(node_x..node_x+node_w, node_y..node_y+node_h)`.
    pub fn map_shape_point(
        &self,
        px: f64,
        py: f64,
        node_x: f64,
        node_y: f64,
        node_w: f64,
        node_h: f64,
    ) -> (f64, f64) {
        let vb = self.viewbox_rect();
        let cx = vb.x + vb.width / 2.0;
        let cy = vb.y + vb.height / 2.0;
        let deg = self.rotate.unwrap_or(0.0);
        let (rx, ry) = Self::rotate_point_cw(px, py, cx, cy, deg);
        let nx = (rx - vb.x) / vb.width.max(1e-6);
        let ny = (ry - vb.y) / vb.height.max(1e-6);
        (node_x + nx * node_w, node_y + ny * node_h)
    }

    /// Resolves a named/compass edge port (e.g. `"n"`, `"e"`, `"s"`, `"w"`, `"ne"`, ...) on this
    /// shape in rendered canvas coordinates, automatically rotated by `self.rotate`.
    pub fn resolve_port(
        &self,
        dir: &str,
        node_x: f64,
        node_y: f64,
        node_w: f64,
        node_h: f64,
    ) -> Option<(f64, f64)> {
        let key = dir.trim().trim_start_matches(':').to_ascii_lowercase();
        let pt = self.ports.get(&key)?;
        Some(self.map_shape_point(pt.x, pt.y, node_x, node_y, node_w, node_h))
    }

    /// Resolves the center of `textbox(...)` in rendered canvas coordinates (rotated by `self.rotate`).
    pub fn resolve_textbox_center(
        &self,
        node_x: f64,
        node_y: f64,
        node_w: f64,
        node_h: f64,
    ) -> Option<(f64, f64)> {
        let tb = self.textbox?;
        let tcx = tb.x + tb.width / 2.0;
        let tcy = tb.y + tb.height / 2.0;
        Some(self.map_shape_point(tcx, tcy, node_x, node_y, node_w, node_h))
    }
}

/// Viewport and shape specification for edge arrowheads
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArrowheadSpec {
    pub shape: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ref_x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ref_y: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<String>,
}

/// Definition of a custom or overridden operator
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OperatorDefinition {
    pub symbol: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arrowhead: Option<ArrowheadSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
}

/// Registry of user-defined types (shapes, templates, operators)
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TypeRegistry {
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub shapes: HashMap<String, NodeShapeTemplate>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub operators: HashMap<String, OperatorDefinition>,
}

impl TypeRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty() && self.operators.is_empty()
    }

    pub fn insert_shape(&mut self, template: NodeShapeTemplate) {
        self.shapes.insert(template.name.clone(), template);
    }

    pub fn get_shape(&self, name: &str) -> Option<&NodeShapeTemplate> {
        self.shapes
            .get(name)
            .or_else(|| crate::builder::default_shape_library().get(name))
    }

    pub fn has_shape(&self, name: &str) -> bool {
        self.shapes.contains_key(name) || crate::builder::default_shape_library().contains_key(name)
    }

    /// Resolves a custom `define` shape for non-SVG generators (DOT, Mermaid, etc.).
    /// Returns `None` if `name` is not a custom defined shape.
    /// If the custom shape has no `substitute {}` block, defaults to `shape = "rect"` with no text/theme override.
    pub fn resolve_substitute(&self, name: &str) -> Option<ShapeSubstitute> {
        let tpl = self.get_shape(name)?;
        let mut sub = tpl.substitute.clone().unwrap_or_default();
        if sub.shape.is_none() {
            sub.shape = Some("rect".to_string());
        }
        Some(sub)
    }

    pub fn insert_operator(&mut self, op: OperatorDefinition) {
        self.operators.insert(op.symbol.clone(), op);
    }

    pub fn get_operator(&self, symbol: &str) -> Option<&OperatorDefinition> {
        self.operators.get(symbol)
    }

    pub fn has_operator(&self, symbol: &str) -> bool {
        self.operators.contains_key(symbol)
    }
}

/// Top-level AST Canvas representation
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphCanvas {
    #[serde(rename = "__PSEUDOTYPE")]
    pub pseudo_type: String,
    pub name: String,
    #[serde(rename = "_ROOTVERTICES")]
    pub root_vertices: Vec<GraphObject>,
    pub defaults: AllowedDefaults,
    pub equal: Vec<GraphObject>,
    #[serde(rename = "_OBJECTS")]
    pub objects: Vec<GraphObject>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visualizer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debug: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direction: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<ThemeConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<LayoutConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub includes: Vec<String>,
    #[serde(default, skip_serializing_if = "TypeRegistry::is_empty")]
    pub type_registry: TypeRegistry,
    #[serde(rename = "parsingContext", skip_serializing_if = "Option::is_none")]
    pub parsing_context: Option<ParsingContext>,
}

impl Default for GraphCanvas {
    fn default() -> Self {
        Self {
            pseudo_type: "GraphCanvas".to_string(),
            name: String::new(),
            root_vertices: Vec::new(),
            defaults: AllowedDefaults::default(),
            equal: Vec::new(),
            objects: Vec::new(),
            visualizer: None,
            debug: None,
            direction: None,
            start: None,
            shape: None,
            theme: None,
            layout: None,
            includes: Vec::new(),
            type_registry: TypeRegistry::default(),
            parsing_context: None,
        }
    }
}

impl GraphCanvas {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_edges(&self) -> Vec<&EdgeRef> {
        self.objects
            .iter()
            .filter_map(|obj| match obj {
                GraphObject::Edge { edge } => Some(edge),
                _ => None,
            })
            .collect()
    }

    pub fn get_objects(&self, allow_references: bool) -> Vec<&GraphObject> {
        self.objects
            .iter()
            .filter(|obj| match obj {
                GraphObject::Edge { .. } => false,
                GraphObject::Reference(_) => allow_references,
                _ => true,
            })
            .collect()
    }

    /// Recursively flattens all groups and returns only Vertex / VertexRef objects in declaration order.
    pub fn get_flattened_vertices(&self) -> Vec<&GraphObject> {
        fn collect<'a>(objects: &'a [GraphObject], out: &mut Vec<&'a GraphObject>) {
            for obj in objects {
                match obj {
                    GraphObject::Group(grp) => collect(&grp.objects, out),
                    GraphObject::Vertex(_) | GraphObject::VertexRef { .. } => out.push(obj),
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        collect(&self.objects, &mut out);
        out
    }

    /// Recursively collects the names of all Group containers in the canvas.
    pub fn get_group_names(&self) -> std::collections::HashSet<String> {
        fn collect(objects: &[GraphObject], out: &mut std::collections::HashSet<String>) {
            for obj in objects {
                if let GraphObject::Group(grp) = obj {
                    if !grp.name.is_empty() {
                        out.insert(grp.name.clone());
                    }
                    collect(&grp.objects, out);
                }
            }
        }
        let mut out = std::collections::HashSet::new();
        collect(&self.objects, &mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ast_serialization() {
        let mut canvas = GraphCanvas::new();
        canvas.visualizer = Some("ast".to_string());
        canvas.direction = Some("portrait".to_string());
        canvas.defaults.edgecolor = Some("#ff0000".to_string());

        let mut group = GraphGroup::new("G1");
        group.label = Some("Group 1".to_string());
        group.objects.push(GraphObject::VertexRef {
            vertex: VertexRef::new("nodeA"),
        });

        canvas.objects.push(GraphObject::Group(Box::new(group)));
        canvas.objects.push(GraphObject::Edge {
            edge: EdgeRef::new(">", "nodeA", "nodeB"),
        });

        let json = serde_json::to_string_pretty(&canvas).unwrap();
        assert!(json.contains("\"__PSEUDOTYPE\": \"GraphCanvas\""));
        assert!(json.contains("\"edgecolor\": \"#ff0000\""));

        let deserialized: GraphCanvas = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.visualizer.as_deref(), Some("ast"));
        assert_eq!(deserialized.objects.len(), 2);
    }
}
