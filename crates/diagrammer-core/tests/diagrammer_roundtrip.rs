use diagrammer_core::builder::AstBuilder;
use diagrammer_core::generators::diagrammer::DiagrammerGenerator;
use std::fs;
use std::path::Path;

#[test]
fn test_roundtrip_simple_nodes_and_edges() {
    let input = r#"
visualizer layered
landscape

nodeA #ff0000; "Node A Label"
nodeB; "Node B Label"

nodeA > nodeB; "connects"
"#;

    let ast1 = AstBuilder::new().build(input).expect("Failed parsing input");
    let generated = DiagrammerGenerator::generate_diagrammer(&ast1);
    println!("--- GENERATED CODE ---\n{}\n----------------------", generated);

    let ast2 = AstBuilder::new().build(&generated).expect("Failed parsing generated code");

    assert_eq!(ast1.visualizer, ast2.visualizer, "Visualizer must match");
    assert_eq!(ast1.direction, ast2.direction, "Direction must match");
    assert_eq!(ast1.get_edges().len(), ast2.get_edges().len(), "Edge count must match");
}

#[test]
fn test_roundtrip_groups_and_custom_shapes() {
    let input = r#"
visualizer state

{Group1 #112233; Cluster 1
    visualizer tree
    diamond NodeX #334455; Decision
    NodeY; Result
    NodeX > NodeY; passes
}

NodeZ; Exterior
Group1 > NodeZ
"#;

    let ast1 = AstBuilder::new().build(input).expect("Failed parsing input");
    let generated = DiagrammerGenerator::generate_diagrammer(&ast1);
    println!("--- GENERATED CODE ---\n{}\n----------------------", generated);

    let ast2 = AstBuilder::new().build(&generated).expect("Failed parsing generated code");

    assert_eq!(ast1.visualizer, ast2.visualizer);
    assert_eq!(ast1.objects.len(), ast2.objects.len());
}

#[test]
fn test_roundtrip_variable_based_global_defaults() {
    let input = r#"
visualizer layered
$(r:#ff0000)
$(b:#0000ff)
$(g:#00ff00)
EDGE COLOR $(r)
VERTEX COLOR $(b)
GROUP COLOR $(g)

a > b
"#;

    let ast1 = AstBuilder::new().build(input).expect("Failed parsing input");
    let generated = DiagrammerGenerator::generate_diagrammer(&ast1);
    println!("--- GENERATED CODE (VAR DEFAULTS) ---\n{}\n-------------------------------------", generated);

    // Variable definitions must appear before global defaults that reference them
    let var_pos = generated.find("$(r:#ff0000)").expect("Variable definition $(r:#ff0000) missing");
    let edge_color_pos = generated.find("EDGE COLOR $(r)").expect("EDGE COLOR $(r) missing");
    assert!(
        var_pos < edge_color_pos,
        "Variable definitions must be emitted before global defaults"
    );

    let ast2 = AstBuilder::new().build(&generated).expect("Failed parsing generated code");
    assert_eq!(ast1.defaults, ast2.defaults, "Global defaults must match after roundtrip");
    assert_eq!(ast2.defaults.edgecolor.as_deref(), Some("#ff0000"));
    assert_eq!(ast2.defaults.vertexcolor.as_deref(), Some("#0000ff"));
    assert_eq!(ast2.defaults.groupcolor.as_deref(), Some("#00ff00"));
}

#[test]
fn test_roundtrip_declarative_layout_hints() {
    let input = r#"
visualizer layered
layout {
    direction: lr
    rank-sep: 50
    first ingress
    last archive
    auth before billing, analytics
    db, cache after api
    align billing, analytics
    adjacent api, cache
    together w1, w2
    west monitor
}

ingress > auth > api > billing
{Cluster
    x > y
    layout {
        north x
        x before y
    }
}
"#;

    let ast1 = AstBuilder::new().build(input).expect("Failed parsing layout hints input");
    let generated = DiagrammerGenerator::generate_diagrammer(&ast1);
    println!("--- GENERATED CODE (LAYOUT HINTS) ---\n{}\n-------------------------------------", generated);

    let ast2 = AstBuilder::new().build(&generated).expect("Failed re-parsing generated layout hints");
    assert_eq!(ast1.layout, ast2.layout, "Root layout config & constraints must roundtrip losslessly");

    let grp1 = ast1.objects.iter().find_map(|o| match o {
        diagrammer_core::ast::GraphObject::Group(g) if g.name == "Cluster" => Some(g),
        _ => None,
    }).expect("Cluster missing in ast1");
    let grp2 = ast2.objects.iter().find_map(|o| match o {
        diagrammer_core::ast::GraphObject::Group(g) if g.name == "Cluster" => Some(g),
        _ => None,
    }).expect("Cluster missing in ast2");
    assert_eq!(grp1.layout, grp2.layout, "Group-scoped layout config & constraints must roundtrip losslessly");
}

#[test]
fn test_roundtrip_across_all_fixtures() {
    let inputs_dir = Path::new("../../tests/test_inputs");
    if !inputs_dir.exists() {
        eprintln!("tests/test_inputs directory not found at {:?}", inputs_dir);
        return;
    }

    let mut entries: Vec<_> = fs::read_dir(inputs_dir)
        .expect("Failed to read test_inputs directory")
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().map_or(false, |ext| ext == "txt"))
        .collect();

    entries.sort_by_key(|e| e.file_name());

    let mut success_count = 0;
    let mut failure_count = 0;
    let mut failures = Vec::new();

    for entry in &entries {
        let path = entry.path();
        let filename = path.file_name().unwrap().to_string_lossy().to_string();
        let content = fs::read_to_string(&path).expect("Failed reading file");

        let ast1 = match AstBuilder::new().build(&content) {
            Ok(ast) => ast,
            Err(_) => {
                // If fixture didn't parse in the first place, skip roundtrip
                continue;
            }
        };

        let generated = DiagrammerGenerator::generate_diagrammer(&ast1);
        let out_dir = Path::new("../../tests/roundtrip_outputs");
        let _ = fs::create_dir_all(out_dir);
        let _ = fs::write(out_dir.join(&filename), &generated);

        match AstBuilder::new().build(&generated) {
            Ok(ast2) => {
                // Check structural parity:
                let edges1 = ast1.get_edges().len();
                let edges2 = ast2.get_edges().len();
                let unique_verts1: std::collections::HashSet<_> = ast1
                    .get_flattened_vertices()
                    .iter()
                    .map(|v| v.get_name())
                    .collect();
                let unique_verts2: std::collections::HashSet<_> = ast2
                    .get_flattened_vertices()
                    .iter()
                    .map(|v| v.get_name())
                    .collect();

                if edges1 == edges2
                    && unique_verts1 == unique_verts2
                    && ast1.visualizer == ast2.visualizer
                    && ast1.defaults == ast2.defaults
                {
                    success_count += 1;
                } else {
                    failure_count += 1;
                    failures.push(format!(
                        "{} mismatch: edges({} vs {}), unique_verts({} vs {}), vis({:?} vs {:?}), defaults({:?} vs {:?})",
                        filename, edges1, edges2, unique_verts1.len(), unique_verts2.len(), ast1.visualizer, ast2.visualizer, ast1.defaults, ast2.defaults
                    ));
                }
            }
            Err(e) => {
                failure_count += 1;
                failures.push(format!("{} failed re-parsing generated code: {}", filename, e));
            }
        }
    }

    println!("\n=== ROUNDTRIP SUMMARY ===");
    println!("Successful roundtrips: {}", success_count);
    println!("Failures:              {}", failure_count);
    for f in failures.iter().take(20) {
        println!("  - {}", f);
    }

    // We want to see how high the initial pass rate is!
    assert!(
        success_count > 0,
        "Should have successful roundtrips"
    );
}
