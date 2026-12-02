//! C-ABI FFI bridge exposing `diagrammer-core` to Kotlin Multiplatform
//! (Desktop JVM via JNA, Android via JNA/.so, and iOS via cinterop/.xcframework).

use std::ffi::{CStr, CString};
use std::os::raw::c_char;

fn to_c_string(s: String) -> *mut c_char {
    // Strip interior NUL bytes safely before creating CString
    let clean = s.replace('\0', "");
    CString::new(clean)
        .unwrap_or_else(|_| CString::new(r#"{"ok":false,"error":"CString allocation failed"}"#).unwrap())
        .into_raw()
}

fn c_str_to_str<'a>(ptr: *const c_char) -> Result<&'a str, String> {
    if ptr.is_null() {
        return Err("Null pointer passed to diagrammer FFI".to_string());
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .map_err(|e| format!("Invalid UTF-8 passed to diagrammer FFI: {}", e))
}

fn json_ok(output: String) -> String {
    serde_json::json!({ "ok": true, "output": output }).to_string()
}

fn json_err(err: String) -> String {
    serde_json::json!({ "ok": false, "error": err }).to_string()
}

/// Parse Diagrammer source and render using `visualizer` (e.g. `"layered"`, `"flowchart"`,
/// `"sankey"`, `"native_sequence"`, `"venn"`, `"chord"`, `"pie"`, `"matrix"`, `"tree"`,
/// `"radialdendrogram"`, `"state"`, `"swimlane"`, `"grid"`, `"force"`).
///
/// Returns a newly allocated UTF-8 JSON string (`{"ok":true,"output":"<svg ...>"}` or
/// `{"ok":false,"error":"..."}`). Caller MUST free the returned pointer with `diagrammer_free_string`.
#[unsafe(no_mangle)]
pub extern "C" fn diagrammer_render(
    input: *const c_char,
    visualizer: *const c_char,
) -> *mut c_char {
    let resp = match (c_str_to_str(input), c_str_to_str(visualizer)) {
        (Ok(src), Ok(vis)) => match diagrammer_core::parse_and_generate(src, vis) {
            Ok(out) => json_ok(out),
            Err(e) => json_err(e),
        },
        (Err(e), _) | (_, Err(e)) => json_err(e),
    };
    to_c_string(resp)
}

/// Same as `diagrammer_render`, plus an optional JSON object mapping logical filenames
/// to file contents (`{"theme.txt": "..."}`) for `include` / `data { load ... }`.
#[unsafe(no_mangle)]
pub extern "C" fn diagrammer_render_with_files(
    input: *const c_char,
    visualizer: *const c_char,
    files_json: *const c_char,
) -> *mut c_char {
    let files_opt = if files_json.is_null() {
        None
    } else {
        match c_str_to_str(files_json) {
            Ok(s) if !s.is_empty() => Some(s),
            Ok(_) => None,
            Err(e) => return to_c_string(json_err(e)),
        }
    };
    let resp = match (c_str_to_str(input), c_str_to_str(visualizer)) {
        (Ok(src), Ok(vis)) => match diagrammer_core::parse_and_generate_with_files(src, vis, files_opt) {
            Ok(out) => json_ok(out),
            Err(e) => json_err(e),
        },
        (Err(e), _) | (_, Err(e)) => json_err(e),
    };
    to_c_string(resp)
}

/// Returns a JSON array describing all built-in pure-Rust native visualizers.
#[unsafe(no_mangle)]
pub extern "C" fn diagrammer_list_visualizers() -> *mut c_char {
    let list = serde_json::json!([
        {"id": "layered",          "name": "Layered DAG"},
        {"id": "flowchart",        "name": "Flowchart (ISO 5807)"},
        {"id": "native_sequence",  "name": "Sequence Diagram"},
        {"id": "state",            "name": "State Machine"},
        {"id": "swimlane",         "name": "Swimlane"},
        {"id": "tree",             "name": "Tree / Dendrogram"},
        {"id": "radialdendrogram", "name": "Radial Dendrogram"},
        {"id": "grid",             "name": "Network Bus"},
        {"id": "force",            "name": "Force Physics"},
        {"id": "sankey",           "name": "Sankey Flow"},
        {"id": "pie",              "name": "Pie Chart"},
        {"id": "donut",            "name": "Donut Chart"},
        {"id": "multipie",         "name": "Multi-level Sunburst"},
        {"id": "matrix",           "name": "Matrix / RACI"},
        {"id": "heatmap",          "name": "Heatmap Matrix"},
        {"id": "venn",             "name": "Venn Diagram"},
        {"id": "chord",            "name": "Chord / Bundling"}
    ]);
    to_c_string(list.to_string())
}

/// Frees a string pointer previously returned by any `diagrammer_*` FFI function.
#[unsafe(no_mangle)]
pub extern "C" fn diagrammer_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            let _ = CString::from_raw(ptr);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ffi_render_and_free_roundtrip() {
        let src = CString::new("visualizer flowchart\nif ok then\n  a[Done]\nelse\n  b[Retry]\nend if\n").unwrap();
        let vis = CString::new("flowchart").unwrap();
        let out_ptr = diagrammer_render(src.as_ptr(), vis.as_ptr());
        assert!(!out_ptr.is_null());
        let out_str = unsafe { CStr::from_ptr(out_ptr) }.to_str().unwrap().to_string();
        diagrammer_free_string(out_ptr);

        let val: serde_json::Value = serde_json::from_str(&out_str).unwrap();
        assert_eq!(val["ok"].as_bool(), Some(true));
        let svg = val["output"].as_str().unwrap();
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("diagrammer-flowchart-svg"));
    }

    #[test]
    fn test_ffi_list_visualizers() {
        let ptr = diagrammer_list_visualizers();
        let s = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap().to_string();
        diagrammer_free_string(ptr);
        let arr: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert!(arr.as_array().unwrap().len() >= 15);
    }
}

