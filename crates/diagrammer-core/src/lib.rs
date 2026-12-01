pub mod ast;
pub mod builder;
pub mod cst;
pub mod data;
pub mod generators;
pub mod layout;

use pest_derive::Parser;

#[derive(Parser)]
#[grammar = "diagrammer.pest"]
pub struct DiagrammerParser;

use wasm_bindgen::prelude::*;

pub fn parse_and_generate_with_files(
    input: &str,
    visualizer: &str,
    files_json: Option<&str>,
) -> Result<String, String> {
    let logical_files: Option<std::collections::HashMap<String, String>> = files_json
        .and_then(|json_str| serde_json::from_str(json_str).ok());

    let trimmed = input.trim_start();
    let is_cst_json = trimmed.starts_with('{')
        && trimmed.contains("\"__PSEUDOTYPE\"")
        && trimmed.contains("\"CstDocument\"");
    let is_desugared_json = trimmed.starts_with('{')
        && trimmed.contains("\"__PSEUDOTYPE\"")
        && trimmed.contains("\"GraphCanvas\"");

    // Tier 1 CST outputs (full verbatim Concrete Syntax Tree)
    if visualizer == "cst" {
        let doc = if is_cst_json {
            serde_json::from_str::<cst::CstDocument>(input)
                .map_err(|e| format!("Failed to parse CST JSON: {}", e))?
        } else {
            cst::CstDocument::parse(input)?
        };
        return serde_json::to_string_pretty(&doc)
            .map_err(|e| format!("CST serialization error: {}", e));
    }
    if visualizer == "cst2code" {
        let doc = if is_cst_json {
            serde_json::from_str::<cst::CstDocument>(input)
                .map_err(|e| format!("Failed to parse CST JSON: {}", e))?
        } else {
            cst::CstDocument::parse(input)?
        };
        return Ok(doc.to_diagrammer());
    }

    // Tier 2 Desugared CST (`GraphCanvas`) for all 13 generators & layout engines
    let canvas = if is_desugared_json {
        serde_json::from_str::<ast::GraphCanvas>(input)
            .map_err(|e| format!("Failed to parse Desugared CST JSON: {}", e))?
    } else if is_cst_json {
        let doc = serde_json::from_str::<cst::CstDocument>(input)
            .map_err(|e| format!("Failed to parse CST JSON: {}", e))?;
        doc.desugar_to_canvas_with_files(None, logical_files)?
    } else {
        let mut builder = builder::AstBuilder::new();
        if let Some(files) = logical_files {
            builder = builder.with_logical_files(files);
        }
        builder.build(input)?
    };

    if visualizer == "ast" || visualizer == "desugared_cst" {
        serde_json::to_string_pretty(&canvas)
            .map_err(|e| format!("Serialization error: {}", e))
    } else if let Some(generator) = generators::make_generator(visualizer) {
        Ok(generator.generate(&canvas))
    } else {
        Err(format!("Unknown visualizer '{}'", visualizer))
    }
}

pub fn parse_and_generate(input: &str, visualizer: &str) -> Result<String, String> {
    parse_and_generate_with_files(input, visualizer, None)
}

#[wasm_bindgen]
pub fn wasm_parse_and_generate(input: &str, visualizer: &str) -> Result<String, JsValue> {
    parse_and_generate(input, visualizer).map_err(|e| JsValue::from_str(&e))
}

#[wasm_bindgen]
pub fn wasm_parse_and_generate_with_files(
    input: &str,
    visualizer: &str,
    files_json: Option<String>,
) -> Result<String, JsValue> {
    parse_and_generate_with_files(input, visualizer, files_json.as_deref()).map_err(|e| JsValue::from_str(&e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pest::Parser;

    #[test]
    fn test_parse_simple_edge() {
        let result = DiagrammerParser::parse(Rule::diagram, "a > b");
        assert!(result.is_ok(), "Failed to parse 'a > b': {:?}", result.err());
    }

    #[test]
    fn test_parse_shape_and_color() {
        let input = "shape cloud\nvertex color #ff0000";
        let result = DiagrammerParser::parse(Rule::diagram, input);
        assert!(result.is_ok(), "Failed to parse: {:?}", result.err());
    }

    #[test]
    fn test_parse_chain_with_groups() {
        let input = "node > (a, b, c)";
        let result = DiagrammerParser::parse(Rule::diagram, input);
        assert!(result.is_ok(), "Failed to parse: {:?}", result.err());
    }

    #[test]
    fn test_parse_reverse_chain() {
        let input = "(a, b, c) > node";
        let result = DiagrammerParser::parse(Rule::diagram, input);
        assert!(result.is_ok(), "Failed to parse: {:?}", result.err());
    }

    #[test]
    fn test_parse_group_block() {
        let input = "{\n  router web01 web02\n}";
        let result = DiagrammerParser::parse(Rule::diagram, input);
        assert!(result.is_ok(), "Failed to parse: {:?}", result.err());
    }

    #[test]
    fn test_parse_complex_labeled_chain() {
        let input = "dashed rect a #ff0000 ;dashed red rectangle\nnode > linkedtoanothernode;AndEdgeLabel";
        let result = DiagrammerParser::parse(Rule::diagram, input);
        assert!(result.is_ok(), "Failed to parse: {:?}", result.err());
    }

    #[test]
    fn test_parse_color_group() {
        let content = std::fs::read_to_string("../../tests/test_inputs/flow_control.txt").unwrap();
        let builder = builder::AstBuilder::new();
        let canvas = builder.build(&content).unwrap();
        println!("flow_control objects len: {}", canvas.objects.len());
        for obj in &canvas.objects {
            match obj {
                ast::GraphObject::Group(g) => println!("  Group: {} (cond={:?}, label={:?})", g.name, g.conditional, g.label),
                ast::GraphObject::VertexRef { vertex } => println!("  Vertex: {}", vertex.name),
                ast::GraphObject::Edge { edge } => println!("  Edge: {} -> {}", edge.left, edge.right),
                _ => {}
            }
        }
    }

    #[test]
    fn test_build_ast() {
        let input = "a > b > c";
        let builder = builder::AstBuilder::new();
        let canvas = builder.build(input).expect("Failed to build AST");
        assert_eq!(canvas.root_vertices.len(), 1);
        assert_eq!(canvas.objects.len(), 5); // 3 vertices + 2 edges
    }
}
