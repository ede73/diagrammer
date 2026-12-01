use std::fs;
use std::path::PathBuf;

use diagrammer_core::builder::AstBuilder;
use diagrammer_core::cst::CstDocument;
use diagrammer_core::generators::make_generator;

/// Strict, zero-blind-spot parity test proving Tier 1 CST -> Tier 2 Desugared CST (`GraphCanvas`)
/// preserves EVERY property (labels, colors, shapes, styles, images, URLs, compass ports,
/// group nesting, theme/layout configs, custom definitions, variables) AND produces
/// byte-for-byte identical generator outputs (DOT, Mermaid Flowchart, Desugared CST JSON),
/// 100% comment preservation, and 100% blank-line preservation across every valid fixture.
#[test]
fn test_cst_desugar_parity_across_all_fixtures() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let inputs_dir = manifest_dir.join("../../tests/test_inputs");
    let mut entries: Vec<PathBuf> = fs::read_dir(&inputs_dir)
        .expect("Failed to read tests/test_inputs")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("txt"))
        .collect();
    entries.sort();

    let dot_gen = make_generator("dot").expect("dot generator");
    let mmd_gen = make_generator("mermaid_flowchart").expect("mermaid_flowchart generator");

    let mut tested = 0usize;
    let mut failures: Vec<String> = Vec::new();

    for path in entries {
        let filename = path.file_name().unwrap().to_string_lossy().to_string();
        let content = fs::read_to_string(&path).expect("read fixture");

        let direct = match AstBuilder::new().with_base_dir(&inputs_dir).build(&content) {
            Ok(c) => c,
            Err(_) => continue,
        };

        let cst = match CstDocument::parse(&content) {
            Ok(c) => c,
            Err(e) => {
                failures.push(format!("[{}] CstDocument::parse failed: {}", filename, e));
                continue;
            }
        };

        // 1. CST JSON roundtrip must be exact
        let cst_json = serde_json::to_string(&cst).expect("CST serialize");
        let cst_back: CstDocument = serde_json::from_str(&cst_json).expect("CST deserialize");
        if cst != cst_back {
            failures.push(format!("[{}] CST JSON roundtrip mismatch", filename));
            continue;
        }

        // 2. Desugar Tier 1 CST -> Tier 2 Desugared CST (`GraphCanvas`)
        let desugared = match cst.desugar_to_canvas_with_files(Some(inputs_dir.clone()), None) {
            Ok(c) => c,
            Err(e) => {
                failures.push(format!(
                    "[{}] desugar_to_canvas failed: {}\n--- CST Code ---\n{}",
                    filename,
                    e,
                    cst.to_diagrammer()
                ));
                continue;
            }
        };

        // 3. Full GraphCanvas JSON equality (every label, color, shape, style, URL, group, theme, layout, custom def)
        let direct_val = serde_json::to_value(&direct).expect("serialize direct canvas");
        let desugared_val = serde_json::to_value(&desugared).expect("serialize desugared canvas");
        if direct_val != desugared_val {
            let diff_msg = first_json_diff("$", &direct_val, &desugared_val)
                .unwrap_or_else(|| "unknown JSON diff".to_string());
            failures.push(format!(
                "[{}] Full GraphCanvas mismatch at {}\n--- CST Code (first 30 lines) ---\n{}",
                filename,
                diff_msg,
                cst.to_diagrammer().lines().take(30).collect::<Vec<_>>().join("\n")
            ));
            continue;
        }

        // 4. Full DOT output byte-for-byte parity
        let dot_direct = dot_gen.generate(&direct);
        let dot_desugared = dot_gen.generate(&desugared);
        if dot_direct != dot_desugared {
            failures.push(format!("[{}] DOT generator output mismatch", filename));
            continue;
        }

        // 5. Full Mermaid Flowchart output byte-for-byte parity
        let mmd_direct = mmd_gen.generate(&direct);
        let mmd_desugared = mmd_gen.generate(&desugared);
        if mmd_direct != mmd_desugared {
            failures.push(format!("[{}] Mermaid Flowchart output mismatch", filename));
            continue;
        }

        // 6. FULL VERBATIM ROUNDTRIP: `cst.to_diagrammer()` must be BYTE-FOR-BYTE IDENTICAL
        //    to the original fixture source (every space, tab, CRLF/LF, blank line, comment, casing)!
        let cst_code = cst.to_diagrammer();
        if cst_code != content {
            let first_diff = cst_code
                .bytes()
                .zip(content.bytes())
                .position(|(a, b)| a != b)
                .unwrap_or_else(|| cst_code.len().min(content.len()));
            let ctx_start = first_diff.saturating_sub(40);
            let ctx_orig_end = (first_diff + 60).min(content.len());
            let ctx_emit_end = (first_diff + 60).min(cst_code.len());
            failures.push(format!(
                "[{}] Verbatim roundtrip mismatch at byte {} (orig len {}, emit len {})\n  orig: {:?}\n  emit: {:?}",
                filename,
                first_diff,
                content.len(),
                cst_code.len(),
                &content[ctx_start..ctx_orig_end],
                &cst_code[ctx_start..ctx_emit_end],
            ));
            continue;
        }

        // 7. CST code & tree idempotence: re-parsing CST's emitted code yields identical CST & text
        match CstDocument::parse(&cst_code) {
            Ok(cst2) => {
                if cst2.to_diagrammer() != cst_code {
                    failures.push(format!("[{}] CST code not idempotent on 2nd pass", filename));
                    continue;
                }
                if cst2 != cst {
                    failures.push(format!("[{}] CST tree not idempotent on 2nd pass", filename));
                    continue;
                }
            }
            Err(e) => {
                failures.push(format!("[{}] Re-parsing CST code failed: {}", filename, e));
                continue;
            }
        }

        tested += 1;
    }

    if !failures.is_empty() {
        panic!(
            "Strict CST parity FAILED on {} fixture(s) (passed {}):\n\n{}",
            failures.len(),
            tested,
            failures.join("\n\n========================================\n\n")
        );
    }

    assert!(tested >= 80, "Expected at least 80 fixtures tested, got {}", tested);
    println!(
        "STRICT VERBATIM CST PARITY VERIFIED across all {} fixtures (100% BYTE-FOR-BYTE roundtrip + tree idempotence + full Desugared CST JSON + DOT + Mermaid)!",
        tested
    );
}

fn first_json_diff(path: &str, a: &serde_json::Value, b: &serde_json::Value) -> Option<String> {
    if a == b {
        return None;
    }
    match (a, b) {
        (serde_json::Value::Object(ma), serde_json::Value::Object(mb)) => {
            for (k, va) in ma {
                match mb.get(k) {
                    Some(vb) => {
                        if let Some(d) = first_json_diff(&format!("{}.{}", path, k), va, vb) {
                            return Some(d);
                        }
                    }
                    None => return Some(format!("{}.{}: direct={} vs lowered=<missing>", path, k, va)),
                }
            }
            for (k, vb) in mb {
                if !ma.contains_key(k) {
                    return Some(format!("{}.{}: direct=<missing> vs lowered={}", path, k, vb));
                }
            }
            None
        }
        (serde_json::Value::Array(aa), serde_json::Value::Array(ab)) => {
            for (idx, (va, vb)) in aa.iter().zip(ab.iter()).enumerate() {
                if let Some(d) = first_json_diff(&format!("{}[{}]", path, idx), va, vb) {
                    return Some(d);
                }
            }
            if aa.len() != ab.len() {
                return Some(format!(
                    "{}: array len direct={} vs lowered={}",
                    path,
                    aa.len(),
                    ab.len()
                ));
            }
            None
        }
        _ => Some(format!("{}: direct={} vs lowered={}", path, a, b)),
    }
}
