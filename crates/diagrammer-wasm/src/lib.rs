//! Thin WebAssembly (`wasm-bindgen`) entrypoints for `diagrammer-core`.

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn wasm_parse_and_generate(input: &str, visualizer: &str) -> Result<String, JsValue> {
    diagrammer_core::parse_and_generate(input, visualizer).map_err(|e| JsValue::from_str(&e))
}

#[wasm_bindgen]
pub fn wasm_parse_and_generate_with_files(
    input: &str,
    visualizer: &str,
    files_json: Option<String>,
) -> Result<String, JsValue> {
    diagrammer_core::parse_and_generate_with_files(input, visualizer, files_json.as_deref())
        .map_err(|e| JsValue::from_str(&e))
}

