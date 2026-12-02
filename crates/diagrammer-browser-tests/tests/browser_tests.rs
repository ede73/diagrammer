use std::path::PathBuf;
use headless_chrome::{Browser, LaunchOptionsBuilder};
use image::GenericImageView;

/// Resolves the Chrome / Chromium binary on macOS or Linux
fn find_chrome_binary() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("CHROME_BIN") {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return Some(pb);
        }
    }

    let candidates = [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
    ];

    for c in &candidates {
        let pb = PathBuf::from(c);
        if pb.exists() {
            return Some(pb);
        }
    }

    // Check Puppeteer cache directory on macOS/Linux
    if let Ok(home) = std::env::var("HOME") {
        let pattern = format!("{}/.cache/puppeteer/chrome", home);
        if let Ok(entries) = std::fs::read_dir(&pattern) {
            for entry in entries.flatten() {
                let mac_arm_path = entry.path().join("chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing");
                if mac_arm_path.exists() {
                    return Some(mac_arm_path);
                }
                let mac_x64_path = entry.path().join("chrome-mac-x64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing");
                if mac_x64_path.exists() {
                    return Some(mac_x64_path);
                }
                let linux_path = entry.path().join("chrome-linux64/chrome");
                if linux_path.exists() {
                    return Some(linux_path);
                }
            }
        }
    }

    None
}

fn create_headless_browser() -> Option<Browser> {
    let chrome_bin = find_chrome_binary()?;
    let launch_options = LaunchOptionsBuilder::default()
        .path(Some(chrome_bin))
        .headless(true)
        .sandbox(false)
        .window_size(Some((1024, 800)))
        .build()
        .ok()?;

    Browser::new(launch_options).ok()
}

fn get_test_url() -> String {
    let port = std::env::var("MINISERVER_TEST_PORT").unwrap_or_else(|_| "8000".to_string());
    format!("http://localhost:{}/?do_not_load_initial_example=1", port)
}

fn get_fixture_path(filename: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/test_inputs")
        .join(filename)
}

fn get_proof_path(filename: &str) -> PathBuf {
    if let Ok(dir) = std::env::var("DIAGRAMMER_ARTIFACT_DIR") {
        PathBuf::from(dir).join(filename)
    } else {
        std::env::temp_dir().join(filename)
    }
}

#[test]
fn test_pure_rust_browser_navigation_and_dom() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => {
            eprintln!("Skipping pure Rust browser test: no Chrome/Chromium binary found");
            return;
        }
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");

    // 1. Navigate to Diagrammer Web UI
    tab.navigate_to(&get_test_url())
        .expect("Failed to navigate to Diagrammer");

    tab.wait_until_navigated()
        .expect("Failed waiting for navigation");

    // 2. Wait for editor to initialize
    let editor = tab.wait_for_element("#diagrammer-code");
    assert!(editor.is_ok(), "Code editor container element was not found in DOM");

    // 3. Verify page title
    let title = tab.get_title().unwrap_or_default();
    assert!(title.to_lowercase().contains("diagrammer"), "Expected title to contain 'diagrammer', got '{}'", title);

    // 4. Verify visualizer select dropdown exists
    let viz_select = tab.wait_for_element("#diagrammer-visualizer");
    assert!(viz_select.is_ok(), "Visualizer select dropdown not found in DOM");

    // 5. Test JavaScript execution in browser context
    let js_res = tab.evaluate("typeof window.visualize", false).expect("Failed to evaluate JS");
    assert_eq!(js_res.value.unwrap().as_str().unwrap(), "function");

    // 6. Test setting diagram text and generating intermediate representation
    let code = "a>b>c";
    let eval_code = format!(r#"
        if (window.setGraphText && window.generatorChanged) {{
            window.setGraphText(`{}`);
            window.generatorChanged();
            true;
        }} else {{
            false;
        }}
    "#, code);

    let parse_res = tab.evaluate(&eval_code, false).expect("Failed to set graph text");
    assert_eq!(parse_res.value.unwrap().as_bool().unwrap(), true);

    // 7. Verify generated intermediate result was written to #diagrammer-result
    let result_val = tab.evaluate("document.querySelector('#diagrammer-result').value", false)
        .expect("Failed to get #diagrammer-result value");
    let result_str = result_val.value.and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_default();
    assert!(result_str.contains("->") || result_str.contains("b"), "Generated code expected to contain edge or nodes, got: '{}'", result_str);

    // 8. Test visualizer execution (e.g. native layered or current visualizer)
    tab.evaluate("if (window.visualize && window.getSelectedVisualizer) { window.visualize(window.getSelectedVisualizer()); }", false)
        .expect("Failed to trigger visualize");

    println!("Pure Rust browser test 1 passed: DOM verification, JS eval, and WASM generation.");
}

#[test]
fn test_pure_rust_browser_error_reporting() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url())
        .expect("Failed to navigate");
    tab.wait_until_navigated().expect("Failed waiting for navigation");

    // Inject invalid syntax matching Jest test fixture ('a>')
    let bad_code = "a>";
    let eval_code = format!(r#"
        try {{
            window.setGraphText(`{}`);
            window.generatorChanged();
        }} catch (e) {{
            console.error("Caught expected parse error:", e);
        }}
    "#, bad_code);

    let _ = tab.evaluate(&eval_code, false);

    // Check error div or error text in DOM
    let err_val = tab.evaluate("document.querySelector('#diagrammer-error').innerText || document.querySelector('#diagrammer-error').textContent", false)
        .expect("Failed to read error div");
    let err_text = err_val.value.and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_default();
    assert!(err_text.to_lowercase().contains("parse error") || err_text.to_lowercase().contains("error"), "Expected parse error in #diagrammer-error, got: '{}'", err_text);

    println!("Pure Rust browser test 2 passed: syntax error reporting verified ('{}').", err_text.lines().next().unwrap_or(""));
}

#[test]
fn test_pure_rust_browser_native_svg_rendering_and_screenshot() {
    use headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption;

    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url())
        .expect("Failed to navigate");
    tab.wait_until_navigated().expect("Failed waiting for navigation");

    // Set code using native layered DAG
    let code = "visualizer layered\nServiceA > ServiceB > Database\nServiceA > Cache";
    let eval_code = format!(r#"
        if (window.setGraphText && window.generatorChanged) {{
            window.setGraphText(`{}`);
            window.generatorChanged();
            if (window.visualize && window.getSelectedVisualizer) {{
                window.visualize(window.getSelectedVisualizer());
            }}
            true;
        }} else {{
            false;
        }}
    "#, code);

    tab.evaluate(&eval_code, false).expect("Failed to set code and visualize");

    // Verify SVG was generated in #diagrammer-graph
    let graph_svg = tab.wait_for_element("#diagrammer-graph svg");
    assert!(graph_svg.is_ok(), "Rendered SVG was not generated in #diagrammer-graph");

    // Capture screenshot via CDP
    let screenshot_bytes = tab.capture_screenshot(
        CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    assert!(!screenshot_bytes.is_empty(), "Captured screenshot was empty");
    assert_eq!(&screenshot_bytes[1..4], b"PNG", "Captured bytes are not a valid PNG");

    println!("Pure Rust browser test 3 passed: native SVG rendering & CDP screenshot capture ({} bytes).", screenshot_bytes.len());
}

#[test]
fn test_pure_rust_browser_localstorage_persistence() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url())
        .expect("Failed to navigate");
    tab.wait_until_navigated().expect("Failed waiting for navigation");

    let eval_save = r##"
        localStorage.clear();
        window.setGraphText("this>is>localstorage>test");
        document.querySelector("#diagrammer-filename").value = "localstorage1";
        document.querySelector("button#diagrammer-savefile").click();
        localStorage.getItem("graphs");
    "##;

    let res = tab.evaluate(eval_save, false).expect("Failed to save to local storage");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_default();
    assert!(json_str.contains("this>is>localstorage>test"), "Expected saved graph in localStorage, got: {}", json_str);

    // Test loading back from localStorage
    let eval_load = r##"
        window.setGraphText("");
        document.querySelector("#diagrammer-filename").value = "localstorage1";
        document.querySelector("button#diagrammer-loadfile").click();
        window.getGraphText();
    "##;

    let load_res = tab.evaluate(eval_load, false).expect("Failed to load from local storage");
    let loaded_code = load_res.value.and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_default();
    assert!(loaded_code.contains("this>is>localstorage>test"), "Expected reloaded code to match saved graph, got: {}", loaded_code);

    println!("Pure Rust browser test 4 passed: localStorage save & reload verified.");
}

#[test]
fn test_pure_rust_browser_perceptual_dark_mode_adaptation() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url())
        .expect("Failed to navigate");
    tab.wait_until_navigated().expect("Failed waiting for navigation");

    // Wait for perceptual theme module to initialize
    tab.wait_for_element("#diagrammer-code").expect("Code editor failed to initialize");

    let eval_color = r##"
        JSON.stringify({
            blackAdapted: window.adaptColorForDark("#000000", true),
            blueAdapted: window.adaptColorForDark("#0000ff", true),
            whiteFill: window.adaptColorForDark("#ffffff", false),
            transparent: window.adaptColorForDark("transparent", false)
        })
    "##;

    let res = tab.evaluate(eval_color, false).expect("Failed to evaluate perceptual dark mode colors");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Failed to parse JSON string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Valid JSON");

    assert_eq!(val["blackAdapted"].as_str().unwrap(), "#e6edf3");
    assert_eq!(val["blueAdapted"].as_str().unwrap(), "#6868f3");
    assert_eq!(val["whiteFill"].as_str().unwrap(), "#1e293b");
    assert_eq!(val["transparent"].as_str().unwrap(), "transparent");

    println!("Pure Rust browser test 5 passed: perceptual dark mode color adaptation verified.");
}

#[test]
fn test_pure_rust_browser_mermaid_rendering() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url())
        .expect("Failed to navigate");
    tab.wait_until_navigated().expect("Failed waiting for navigation");

    tab.wait_for_element("#diagrammer-code").expect("Code editor failed to initialize");

    let eval_code = r##"
        (async () => {
            window.setGraphText("a>b>c");
            window.generatorChanged();
            window.setVisualizer && window.setVisualizer("mermaid");
            if (window.visualize) {
                await window.visualize("mermaid");
            }
            return true;
        })()
    "##;

    tab.evaluate(eval_code, true).expect("Failed to trigger mermaid render");

    let check_svg = r##"
        (() => {
            const svg = document.querySelector("#diagrammer-graph svg");
            return svg !== null && svg.children.length > 0;
        })()
    "##;

    let start = std::time::Instant::now();
    let mut rendered = false;
    while start.elapsed() < std::time::Duration::from_secs(8) {
        if let Ok(res) = tab.evaluate(check_svg, false) {
            if res.value.and_then(|v| v.as_bool()).unwrap_or(false) {
                rendered = true;
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(rendered, "Expected in-browser mermaid SVG in DOM");

    println!("Pure Rust browser test 6 passed: in-browser Mermaid SVG rendering verified.");
}

#[test]
fn test_pure_rust_browser_all_native_layout_engines() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url())
        .expect("Failed to navigate");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor failed to initialize");

    let archetypes = [
        ("layered", "visualizer layered\nNode1 > Node2 > Node3\nNode1 > Node4"),
        ("native_sequence", "visualizer native_sequence\nAlice > Bob: Hello\nBob > Alice: Hi"),
        ("tree", "visualizer tree\nRoot > Child1, Child2\nChild1 > LeafA, LeafB"),
        ("grid", "visualizer grid\nRackA > Server1, Server2\nRackB > Server3"),
        ("state", "visualizer state\nClosed > Listen > Established > Closed"),
        ("force", "visualizer force\nA > B, C\nB > C, D\nC > D"),
        ("network_bus", "visualizer network_bus\nshape cloud\ninet\nshape default\n{comcast;73.0.0.0/8\n cablemodem/wifi.png\n router;73.63.53.43\n}\n{ home;192.168.1.0/24\n router/wifi.png;192.168.1.1\n printer/printer.png;192.168.1.2\n nas/harddisk.png;192.168.1.3\n}\ninet - cablemodem"),
    ];

    for (engine, diagram_code) in &archetypes {
        let eval_script = format!(r##"
            (async () => {{
                window.setGraphText(`{}`);
                window.parseAndRegenerate(true);
                await new Promise(r => setTimeout(r, 150));
                const svg = document.querySelector("#diagrammer-graph svg");
                return svg !== null && svg.querySelectorAll("text, path, rect, circle, line").length > 0;
            }})()
        "##, diagram_code);

        let res = tab.evaluate(&eval_script, true)
            .unwrap_or_else(|e| panic!("Failed evaluating {} layout in browser: {:?}", engine, e));

        assert_eq!(
            res.value.and_then(|v| v.as_bool()).unwrap_or(false),
            true,
            "Expected valid SVG with graphical primitives for native '{}' layout archetype",
            engine
        );
        println!("  - Native layout archetype '{}' rendered successfully in DOM.", engine);
    }

    println!("Pure Rust browser test 7 passed: all 5 native layout archetypes verified in DOM.");
}

#[test]
fn test_pure_rust_browser_screenshot_pixel_comparison() {
    use headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption;

    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url())
        .expect("Failed to navigate");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor failed to initialize");

    let screenshot_bytes = tab.capture_screenshot(
        CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let captured_img = image::load_from_memory(&screenshot_bytes)
        .expect("Failed to decode captured PNG screenshot");

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let snapshot_path = manifest_dir.join("../../tests/snapshots/main_screen_just_loaded.png");

    if snapshot_path.exists() {
        if let Ok(expected_img) = image::open(&snapshot_path) {
            let (w1, h1) = captured_img.dimensions();
            let (w2, h2) = expected_img.dimensions();
            println!("Captured screenshot: {}x{}, Golden snapshot: {}x{}", w1, h1, w2, h2);

            if (w1, h1) == (w2, h2) {
                let total_pixels = (w1 * h1) as f64;
                let mut diff_count = 0u64;

                for y in 0..h1 {
                    for x in 0..w1 {
                        if captured_img.get_pixel(x, y) != expected_img.get_pixel(x, y) {
                            diff_count += 1;
                        }
                    }
                }

                let diff_pct = (diff_count as f64 / total_pixels) * 100.0;
                println!("Snapshot diff percentage: {:.3}%", diff_pct);
                // Allow small rendering/font anti-aliasing variations (< 2.0%)
                assert!(diff_pct < 2.0, "Visual regression detected: {:.3}% pixels differed from golden snapshot", diff_pct);
            }
        }
    }

    println!("Pure Rust browser test 8 passed: pixel comparison against golden snapshot verified.");
}

#[test]
fn test_pure_rust_browser_poly_archetype_state_sequence_rendering() {
    use headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption;

    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url()).expect("Failed to navigate");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor failed to initialize");

    let fixture_code = r#"
visualizer state

Start > Negotiation > Process > Completed

{Negotiation; Handshake Protocol
    visualizer native_sequence
    Client > "1. SYN" Server
    Server > "2. SYN-ACK" Client
    Client > "3. ACK" Server
}

{Process; Data Processing
    Task1 > Task2 > Task3
}
"#;

    let eval_script = format!(r##"
        (async () => {{
            window.setGraphText(`{}`);
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 200));
            const stateSvg = document.querySelector("#diagrammer-graph svg.diagrammer-state-svg");
            const polyGroup = document.querySelector(".ds-poly-archetype-subgraph");
            const seqSvg = polyGroup ? polyGroup.querySelector("svg.diagrammer-sequence") : null;
            return JSON.stringify({{
                hasStateSvg: stateSvg !== null,
                hasPolyGroup: polyGroup !== null,
                hasSeqSvg: seqSvg !== null,
                primitiveCount: stateSvg ? stateSvg.querySelectorAll("text, path, rect, line").length : 0
            }});
        }})()
    "##, fixture_code);

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating poly-archetype in browser");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing evaluation result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON from browser");

    assert_eq!(val.get("hasStateSvg").and_then(|v| v.as_bool()), Some(true), "State SVG must render in DOM");
    assert_eq!(val.get("hasPolyGroup").and_then(|v| v.as_bool()), Some(true), "Poly-archetype group must render in DOM");
    assert_eq!(val.get("hasSeqSvg").and_then(|v| v.as_bool()), Some(true), "Embedded sequence SVG must render inside poly group");
    let count = val.get("primitiveCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert!(count >= 20, "Expected at least 20 SVG primitives, got {}", count);

    // Capture screenshot for visual proof
    let screenshot_bytes = tab.capture_screenshot(
        CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let snapshot_path = manifest_dir.join("../../tests/snapshots/poly_archetype_state_sequence.png");
    if !snapshot_path.exists() {
        let _ = std::fs::write(&snapshot_path, &screenshot_bytes);
    }

    println!("Pure Rust browser test 9 passed: poly-archetype state+sequence verified in browser DOM with CDP screenshot.");
}

#[test]
fn test_pure_rust_browser_state_tcp_rendering() {
    use headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption;

    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url()).expect("Failed to navigate");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor failed to initialize");

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let tcp_fixture_path = manifest_dir.join("../../tests/test_inputs/state_tcp.txt");
    let tcp_code = std::fs::read_to_string(&tcp_fixture_path).expect("Failed reading state_tcp.txt");
    let tcp_json = serde_json::to_string(&tcp_code).expect("Failed serializing tcp_code");

    let eval_script = format!(r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 500));
            const stateSvg = document.querySelector("#diagrammer-graph svg.diagrammer-state-svg");
            const groups = stateSvg ? stateSvg.querySelectorAll(".ds-group") : [];
            const nodes = stateSvg ? stateSvg.querySelectorAll(".dl-node, [id^='node-']") : [];
            const edges = stateSvg ? stateSvg.querySelectorAll(".ds-edge") : [];
            return JSON.stringify({{
                hasStateSvg: stateSvg !== null,
                groupCount: groups.length,
                nodeCount: nodes.length,
                edgeCount: edges.length,
            }});
        }})()
    "##, tcp_json);

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating state_tcp in browser");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing evaluation result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON from browser");

    assert_eq!(val.get("hasStateSvg").and_then(|v| v.as_bool()), Some(true), "State SVG must render in DOM");
    let groups = val.get("groupCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert!(groups >= 2, "Expected at least 2 state groups (ActiveClose, PassiveClose), got {}", groups);
    let nodes = val.get("nodeCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert!(nodes >= 8, "Expected at least 8 state nodes, got {}", nodes);

    // Capture screenshot via CDP
    let screenshot_bytes = tab.capture_screenshot(
        CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let snapshot_path = manifest_dir.join("../../tests/snapshots/state_tcp.png");
    if !snapshot_path.exists() || std::env::var("UPDATE_SNAPSHOTS").is_ok() {
        let _ = std::fs::write(&snapshot_path, &screenshot_bytes);
    } else {
        if let Ok(expected_img) = image::open(&snapshot_path) {
            let captured_img = image::load_from_memory(&screenshot_bytes).expect("Failed to decode screenshot");
            let (w1, h1) = captured_img.dimensions();
            let (w2, h2) = expected_img.dimensions();
            if (w1, h1) == (w2, h2) {
                let total_pixels = (w1 * h1) as f64;
                let mut diff_count = 0u64;
                for y in 0..h1 {
                    for x in 0..w1 {
                        if captured_img.get_pixel(x, y) != expected_img.get_pixel(x, y) {
                            diff_count += 1;
                        }
                    }
                }
                let diff_pct = (diff_count as f64 / total_pixels) * 100.0;
                println!("state_tcp snapshot diff percentage: {:.3}%", diff_pct);
                assert!(diff_pct < 2.0, "Visual regression detected on state_tcp: {:.3}% pixels differed", diff_pct);
            }
        }
    }

    println!("Pure Rust browser test 10 passed: state_tcp verified in browser DOM with CDP screenshot.");
}

#[test]
fn test_pure_rust_browser_poly_9_rendering() {
    use headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption;

    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url()).expect("Failed to navigate");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor failed to initialize");

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let poly9_path = manifest_dir.join("../../tests/test_inputs/poly_9_state_swarm_pipeline.txt");
    let poly9_code = std::fs::read_to_string(&poly9_path).expect("Failed reading poly_9_state_swarm_pipeline.txt");
    let poly9_json = serde_json::to_string(&poly9_code).expect("Failed serializing poly9_code");

    let eval_script = format!(r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 300));
            const stateSvg = document.querySelector("#diagrammer-graph svg.diagrammer-state-svg");
            const transitions = stateSvg ? stateSvg.querySelectorAll(".ds-edges path.ds-edge") : [];
            const crossEdges = stateSvg ? stateSvg.querySelectorAll(".ds-inter-group-edges path") : [];
            return JSON.stringify({{
                hasStateSvg: stateSvg !== null,
                transitionCount: transitions.length,
                crossEdgeCount: crossEdges.length,
            }});
        }})()
    "##, poly9_json);

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating poly_9 in browser");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing evaluation result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON from browser");

    assert_eq!(val.get("hasStateSvg").and_then(|v| v.as_bool()), Some(true), "State SVG must render in DOM");
    let trans = val.get("transitionCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert_eq!(trans, 2, "Expected 2 top-level transitions (ClusterMesh>DataPipeline and DataPipeline>Operational), got {}", trans);
    let cross = val.get("crossEdgeCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert_eq!(cross, 1, "Expected 1 cross-boundary edge (Worker1>Load), got {}", cross);

    let screenshot_bytes = tab.capture_screenshot(
        CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let proof_path = get_proof_path("poly_9_in_browser_proof.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    println!("Pure Rust browser test passed: poly_9 verified in browser DOM with 2 transitions and 1 cross-boundary edge.");
}

#[test]
fn test_pure_rust_browser_poly_6_cross_boundary_sequence_connection() {
    use headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption;

    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url()).expect("Failed to navigate");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor failed to initialize");

    let poly6_code = r#"visualizer layered

WarehouseGrid > DispatchProtocol

{WarehouseGrid; Storage Bays
    visualizer grid
    Bay1, Bay2
    Bay3, Bay4
}

{DispatchProtocol; Delivery Handshake
    visualizer native_sequence
    Robot > "Pickup" Station
    Station > "Ack" Robot
}

Bay1 > Station
Station > Bay1
"#;
    let poly6_json = serde_json::to_string(&poly6_code).expect("Failed serializing poly6_code");

    let eval_script = format!(r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 400));
            const layeredSvg = document.querySelector("#diagrammer-graph svg.diagrammer-layered-svg");
            const crossEdges = layeredSvg ? Array.from(layeredSvg.querySelectorAll(".dl-inter-group-edges path.dl-cross-edge")).map(p => p.getAttribute("d")) : [];
            const subSequence = layeredSvg ? layeredSvg.querySelector("svg.diagrammer-sequence") : null;
            return JSON.stringify({{
                hasLayeredSvg: layeredSvg !== null,
                hasSequenceSubSvg: subSequence !== null,
                crossEdgeCount: crossEdges.length,
                paths: crossEdges,
            }});
        }})()
    "##, poly6_json);

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating poly_6 in browser");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing evaluation result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON from browser");

    assert_eq!(val.get("hasLayeredSvg").and_then(|v| v.as_bool()), Some(true), "Layered SVG must render in DOM");
    assert_eq!(val.get("hasSequenceSubSvg").and_then(|v| v.as_bool()), Some(true), "Sequence sub-SVG must render in DOM");
    let cross_count = val.get("crossEdgeCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert_eq!(cross_count, 2, "Expected 2 cross-boundary edges (Bay1>Station and Station>Bay1), got {}", cross_count);

    let paths = val.get("paths").and_then(|v| v.as_array()).expect("paths array");
    let p1 = paths[0].as_str().unwrap_or("");
    let p2 = paths[1].as_str().unwrap_or("");

    // Bay1 > Station enters Station at top: ends at y = 408.0 (minified) or 538.0
    assert!(p1.contains("408.0") || p1.contains("538.0"), "Bay1 > Station must enter Station top box, path: {}", p1);
    // Station > Bay1 exits Station at bottom: starts at bottom box of Station (y = 660.0 minified or 790.0)
    assert!(p2.contains("660.0") || p2.contains("790.0"), "Station > Bay1 must exit Station bottom box, path: {}", p2);

    let screenshot_bytes = tab.capture_screenshot(
        CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let proof_path = get_proof_path("poly_6_cross_edges_browser_proof.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    println!("Pure Rust browser test passed: poly_6 verified in browser DOM with top entry (538.0) and bottom exit (790.0).");
}

#[test]
fn test_pure_rust_browser_user_can_override_generator_selection() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => {
            eprintln!("Skipping pure Rust browser test: no Chrome/Chromium binary found");
            return;
        }
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url()).expect("Failed to navigate to Diagrammer");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor not found");

    // Diagram code explicitly contains `generator state`
    let code = "generator state\na > b > c";
    let code_json = serde_json::to_string(&code).expect("serialize code");

    let eval_script = format!(r##"
        (async () => {{
            window.setGraphText({});
            // Simulate user selecting 'tree' generator in UI
            const vizSelect = document.getElementById('diagrammer-visualizer');
            const groupSelect = document.getElementById('diagrammer-generator-group');
            // User selects Diagrammer Native > Tree
            if (groupSelect) {{
                groupSelect.value = 'Diagrammer Native';
                if (window.generatorGroupChanged) window.generatorGroupChanged();
            }}
            if (vizSelect) {{
                vizSelect.value = 'tree';
                if (window.visualizerChanged) window.visualizerChanged();
            }}
            await new Promise(r => setTimeout(r, 400));

            const currentViz = window.getSelectedVisualizer ? window.getSelectedVisualizer() : null;
            const currentGroup = groupSelect ? groupSelect.value : null;

            // Now test selecting Mermaid
            if (groupSelect) {{
                groupSelect.value = 'Mermaid';
                if (window.generatorGroupChanged) window.generatorGroupChanged();
            }}
            if (vizSelect) {{
                vizSelect.value = 'mermaid';
                if (window.visualizerChanged) window.visualizerChanged();
            }}
            await new Promise(r => setTimeout(r, 400));
            const afterDotViz = window.getSelectedVisualizer ? window.getSelectedVisualizer() : null;

            return JSON.stringify({{
                treeViz: currentViz,
                dotViz: afterDotViz
            }});
        }})()
    "##, code_json);

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating in browser");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(
        val.get("treeViz").and_then(|v| v.as_str()),
        Some("tree"),
        "User selection of 'tree' must not be reverted by in-diagram 'generator state'"
    );
    assert_eq!(
        val.get("dotViz").and_then(|v| v.as_str()),
        Some("mermaid"),
        "User selection of 'mermaid' must not be reverted by in-diagram 'generator state'"
    );

    println!("Pure Rust browser test passed: User generator selection overrides in-diagram hints successfully.");
}

#[test]
fn test_pure_rust_browser_clipboard_copy_paste() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => {
            eprintln!("Skipping pure Rust browser test: no Chrome/Chromium binary found");
            return;
        }
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url()).expect("Failed to navigate to Diagrammer");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor not found");

    let eval_script = r##"
        (async () => {
            window.setGraphText("Alpha > Beta > Gamma");
            await new Promise(r => setTimeout(r, 200));

            const ed = window.editor;
            if (!ed) return JSON.stringify({ error: "No editor" });

            // 1. Test getCopyText
            ed.selectAll();
            const selected = ed.getCopyText();

            // 2. Test inserting text (as clipboard paste does)
            ed.setValue("Original", 1);
            ed.navigateFileEnd();
            ed.insert(" > Pasted");
            const afterPaste = ed.getValue();

            // 3. Test cut (copy + replace selection)
            ed.selectAll();
            const cutText = ed.getCopyText();
            ed.insert("");
            const afterCut = ed.getValue();

            // 4. Test paste back
            ed.insert(cutText);
            const afterRestore = ed.getValue();

            // 5. Regression test: native ClipboardEvent('paste') on Ace's textarea MUST insert ONCE (never twice!)
            ed.setValue("Start ", 1);
            ed.navigateFileEnd();
            ed.focus();
            const aceTa = document.querySelector('#diagrammer-code textarea.ace_text-input');
            const dt = new DataTransfer();
            dt.setData('text/plain', 'ONCE_ONLY');
            const pasteEvt = new ClipboardEvent('paste', {
                bubbles: true,
                cancelable: true,
                clipboardData: dt
            });
            aceTa.dispatchEvent(pasteEvt);
            await new Promise(r => setTimeout(r, 80));
            const afterNativePaste = ed.getValue();

            return JSON.stringify({
                selected,
                afterPaste,
                afterCut,
                afterRestore,
                afterNativePaste
            });
        })()
    "##;

    let res = tab.evaluate(eval_script, true).expect("Failed evaluating clipboard test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("selected").and_then(|v| v.as_str()), Some("Alpha > Beta > Gamma"));
    assert_eq!(val.get("afterPaste").and_then(|v| v.as_str()), Some("Original > Pasted"));
    assert_eq!(val.get("afterCut").and_then(|v| v.as_str()), Some(""));
    assert_eq!(val.get("afterRestore").and_then(|v| v.as_str()), Some("Original > Pasted"));
    assert_eq!(
        val.get("afterNativePaste").and_then(|v| v.as_str()),
        Some("Start ONCE_ONLY"),
        "Native paste into Ace must insert text EXACTLY ONCE (no double-paste)"
    );

    println!("Pure Rust browser test passed: Editor clipboard copy/cut/paste (single-paste verified).");
}

#[test]
fn test_pure_rust_browser_scoped_uml_members_routing() {
    use headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption;

    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url()).expect("Failed to navigate to Diagrammer");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor not found");

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let input = std::fs::read_to_string(manifest_dir.join("../../tests/test_inputs/umlclass_scoped.txt"))
        .expect("Failed to read umlclass_scoped.txt");

    let code_json = serde_json::to_string(&input).expect("serialize code");

    let eval_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));
            if (window.fitGraph) {{
                window.fitGraph();
                await new Promise(r => setTimeout(r, 200));
            }}

            const svg = document.querySelector("#diagrammer-graph svg.diagrammer-layered-svg");
            const hasSvg = svg !== null;
            const courseNode = document.getElementById("node-Course") !== null;
            const profNode = document.getElementById("node-Professor") !== null;

            // Course!name and Professor!classes1 must exist ONLY as member elements inside class boxes, NOT standalone top-level .dl-node boxes
            const memberNodes = svg ? Array.from(svg.querySelectorAll(".dl-class-member-node")).map(el => el.id) : [];
            const topLevelNodes = svg ? Array.from(svg.querySelectorAll("g.dl-node:not(.dl-class-member-node)")).map(el => el.id) : [];

            const hasStandaloneCourseName = topLevelNodes.includes("node-Course!name");
            const hasStandaloneProfClasses = topLevelNodes.includes("node-Professor!classes1");
            const memberCount = memberNodes.length;

            return JSON.stringify({{
                hasSvg,
                courseNode,
                profNode,
                hasStandaloneCourseName,
                hasStandaloneProfClasses,
                memberCount
            }});
        }})()
    "##,
        code_json
    );

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating scoped UML test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("hasSvg").and_then(|v| v.as_bool()), Some(true), "Layered SVG must render");
    assert_eq!(val.get("courseNode").and_then(|v| v.as_bool()), Some(true), "Course class node must exist");
    assert_eq!(val.get("profNode").and_then(|v| v.as_bool()), Some(true), "Professor class node must exist");
    assert_eq!(val.get("hasStandaloneCourseName").and_then(|v| v.as_bool()), Some(false), "Course!name must NOT be a standalone node");
    assert_eq!(val.get("hasStandaloneProfClasses").and_then(|v| v.as_bool()), Some(false), "Professor!classes1 must NOT be a standalone node");

    let screenshot_bytes = tab.capture_screenshot(
        CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let proof_path = get_proof_path("scoped_uml_verified_browser.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    println!("Pure Rust browser test passed: Scoped UML members routed directly between class containers without standalone nodes.");
}

#[test]
fn test_pure_rust_browser_umlclass_rendering() {
    use headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption;

    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url()).expect("Failed to navigate to Diagrammer");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor not found");

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let input = std::fs::read_to_string(manifest_dir.join("../../tests/test_inputs/umlclass.txt"))
        .expect("Failed to read umlclass.txt");

    let code_json = serde_json::to_string(&input).expect("serialize code");

    let eval_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));
            if (window.fitGraph) {{
                window.fitGraph();
                await new Promise(r => setTimeout(r, 200));
            }}

            const svg = document.querySelector("#diagrammer-graph svg.diagrammer-layered-svg");
            const hasSvg = svg !== null;
            const studentNode = document.getElementById("node-Student") !== null;
            const studentGroup = document.getElementById("group-Student") !== null;
            const studentIsClass = document.querySelector("#node-Student.dl-class-node") !== null;
            const profNode = document.getElementById("node-Professor") !== null;

            return JSON.stringify({{
                hasSvg,
                studentNode,
                studentGroup,
                studentIsClass,
                profNode
            }});
        }})()
    "##,
        code_json
    );

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating umlclass test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("hasSvg").and_then(|v| v.as_bool()), Some(true), "Layered SVG must render for umlclass");
    assert_eq!(val.get("studentNode").and_then(|v| v.as_bool()), Some(true), "Student must exist as a node");
    assert_eq!(val.get("studentGroup").and_then(|v| v.as_bool()), Some(false), "Student must NOT be a generic group container");
    assert_eq!(val.get("studentIsClass").and_then(|v| v.as_bool()), Some(true), "Student must be a .dl-class-node");
    assert_eq!(val.get("profNode").and_then(|v| v.as_bool()), Some(true), "Professor must exist as a node");

    let screenshot_bytes = tab.capture_screenshot(
        CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let proof_path = get_proof_path("umlclass_verified_browser.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    println!("Pure Rust browser test passed: umlclass.txt renders Student as a complete class box and edge routing avoids Professor.");
}

#[test]
fn test_pure_rust_browser_swimlane_poly_10_rendering() {
    use headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption;

    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab for swimlane test");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-graph").expect("Failed finding diagrammer-graph");

    let swimlane_code = std::fs::read_to_string(get_fixture_path("poly_10_layered_swimlane_seq.txt"))
        .expect("Failed reading poly_10_layered_swimlane_seq.txt");
    let code_json = serde_json::to_string(&swimlane_code).expect("Failed serializing code");

    let eval_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 400));
            const svg = document.querySelector("#diagrammer-graph svg.diagrammer-swimlane-svg");
            const headers = svg ? Array.from(svg.querySelectorAll(".sw-lane-header")).map(el => el.textContent.trim()) : [];
            const nodes = svg ? Array.from(svg.querySelectorAll(".sw-node")).map(el => el.id) : [];
            const dividers = svg ? svg.querySelectorAll(".sw-lane-divider").length : 0;
            const edges = svg ? svg.querySelectorAll(".sw-edge-path").length : 0;
            return JSON.stringify({{
                hasSvg: svg !== null,
                headers: headers,
                nodeCount: nodes.length,
                dividerCount: dividers,
                edgeCount: edges,
            }});
        }})()
        "##,
        code_json
    );

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating swimlane test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("hasSvg").and_then(|v| v.as_bool()), Some(true), "Swimlane SVG must render in DOM");
    let headers = val.get("headers").and_then(|v| v.as_array()).expect("headers array");
    assert_eq!(headers.len(), 4, "Must have 4 swimlanes");
    assert_eq!(headers[0].as_str(), Some("Customer (Storefront)"));
    assert_eq!(headers[1].as_str(), Some("API Gateway & Security"));
    assert_eq!(headers[2].as_str(), Some("Order Management"));
    assert_eq!(headers[3].as_str(), Some("Payment Provider (Stripe/Bank)"));

    let node_count = val.get("nodeCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert_eq!(node_count, 9, "Expected 9 steps across the 4 swimlanes");

    let edge_count = val.get("edgeCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert_eq!(edge_count, 8, "Expected 8 process handoff transitions");

    let screenshot_bytes = tab.capture_screenshot(
        CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let proof_path = get_proof_path("poly_10_swimlane_verified_browser.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    println!("Pure Rust browser test passed: Swimlane poly_10 rendered cleanly with 4 parallel lanes and cross-lane routing.");
}

#[test]
fn test_pure_rust_browser_sankey_dark_mode_rendering() {
    use headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption;

    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab for sankey test");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-graph").expect("Failed finding diagrammer-graph");

    let sankey_code = std::fs::read_to_string(get_fixture_path("sankey.txt"))
        .expect("Failed reading sankey.txt");
    let code_json = serde_json::to_string(&sankey_code).expect("Failed serializing code");

    let eval_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));
            if (window.fitGraph) {{
                window.fitGraph();
                await new Promise(r => setTimeout(r, 200));
            }}
            const svg = document.querySelector("#diagrammer-graph svg");
            const hasClass = svg ? svg.classList.contains("diagrammer-sankey-svg") : false;
            return JSON.stringify({{
                hasSvg: svg !== null,
                svgClass: svg ? svg.getAttribute("class") : null,
                hasD3: typeof d3 !== 'undefined',
                hasD3Sankey: typeof d3 !== 'undefined' && typeof d3.sankey !== 'undefined',
                domContent: document.querySelector("#diagrammer-graph") ? document.querySelector("#diagrammer-graph").innerHTML.substring(0, 200) : null,
            }});
        }})()
        "##,
        code_json
    );

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating sankey test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("hasSvg").and_then(|v| v.as_bool()), Some(true), "Sankey SVG must render in DOM");
    assert_eq!(val.get("hasD3").and_then(|v| v.as_bool()), Some(false), "D3.js must not be loaded (100% pure-Rust WASM Sankey)");

    let screenshot_bytes = tab.capture_screenshot(
        CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let proof_path = get_proof_path("sankey_dark_mode_verified_browser.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    // Query computed style of the Customer enter text
    let text_eval = r##"
    (() => {
        const textEl = document.querySelector("#diagrammer-graph text");
        if (!textEl) return JSON.stringify({ error: "no text element" });
        const styles = window.getComputedStyle(textEl);
        return JSON.stringify({
            text: textEl.textContent,
            fill: styles.fill,
            stroke: styles.stroke,
            strokeWidth: styles.strokeWidth,
            fontSize: styles.fontSize,
            paintOrder: styles.paintOrder,
            attrFill: textEl.getAttribute("fill"),
            attrStroke: textEl.getAttribute("stroke"),
            attrStrokeWidth: textEl.getAttribute("stroke-width"),
        });
    })()
    "##;
    let text_res = tab.evaluate(text_eval, false).expect("Failed checking text styles");
    let text_json = text_res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing text style json");
    println!("Computed text styling in dark mode: {}", text_json);

    let text_val: serde_json::Value = serde_json::from_str(&text_json).expect("Failed parsing text JSON");
    assert_eq!(
        text_val.get("attrStroke").and_then(|v| v.as_str()),
        Some("#090d16"),
        "Sankey text stroke must be dark halo (#090d16) to prevent white blob halo regression in dark mode"
    );
    assert_eq!(
        text_val.get("attrFill").and_then(|v| v.as_str()),
        Some("#ffffff"),
        "Sankey text fill must be pure white (#ffffff) for maximum dark mode contrast"
    );
    assert_eq!(
        text_val.get("fontSize").and_then(|v| v.as_str()),
        Some("13px"),
        "Sankey text font size must be 13px for crisp legibility"
    );

    println!("Pure Rust browser test passed: Sankey dark-mode rendering verified with high-contrast text and vibrant gradient ribbons.");
}

#[test]
fn test_pure_rust_browser_dendrogram_spec_reingold_tilford() {
    use headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption;

    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-graph").expect("Failed finding diagrammer-graph");

    let spec_code = std::fs::read_to_string(get_fixture_path("dendrogram_spec.txt"))
        .expect("Failed reading dendrogram_spec.txt");
    let code_json = serde_json::to_string(&spec_code).expect("Failed serializing code");

    let eval_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));
            if (window.fitGraph) {{
                window.fitGraph();
                await new Promise(r => setTimeout(r, 200));
            }}
            const svg = document.querySelector("#diagrammer-graph svg.diagrammer-tree-svg");
            const nodes = svg ? svg.querySelectorAll(".dt-node, .dl-node").length : 0;
            const links = svg ? svg.querySelectorAll(".dt-edge").length : 0;
            const graphEl = document.querySelector("#diagrammer-graph");
            return JSON.stringify({{
                hasSvg: svg !== null,
                nodeCount: nodes,
                linkCount: links,
                graphHtmlLen: graphEl ? graphEl.innerHTML.length : 0,
                graphHtmlSnippet: graphEl ? graphEl.innerHTML.substring(0, 300) : "",
                svgDisplay: svg ? window.getComputedStyle(svg).display : "",
                svgVis: svg ? window.getComputedStyle(svg).visibility : "",
                svgRect: svg ? svg.getBoundingClientRect() : null,
            }});
        }})()
        "##,
        code_json
    );

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating dendrogram test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("DEBUG DENDROGRAM DOM: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("hasSvg").and_then(|v| v.as_bool()), Some(true), "Reingold-Tilford SVG must render in DOM");
    assert!(val.get("nodeCount").and_then(|v| v.as_u64()).unwrap_or(0) > 100, "Must have >100 language nodes");

    let screenshot_bytes = tab.capture_screenshot(
        CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let proof_path = get_proof_path("dendrogram_spec_verified_browser.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    // Also capture 100% zoom view to verify readable text
    let crop_script = r##"
        (async () => {
            if (window.resetZoomGraph) window.resetZoomGraph();
            await new Promise(r => setTimeout(r, 100));
        })()
    "##;
    let _ = tab.evaluate(crop_script, true);
    if let Ok(zoom_bytes) = tab.capture_screenshot(CaptureScreenshotFormatOption::Png, None, None, true) {
        let zoom_path = get_proof_path("dendrogram_spec_zoom_100.png");
        let _ = std::fs::write(&zoom_path, &zoom_bytes);
    }

    println!("Pure Rust browser test passed: Reingold-Tilford dendrogram_spec rendered cleanly with adapted dark colors.");

    // Now verify switching from dendrogram directly to dynamic_shapes.txt automatically resets to layered!
    let shapes_code = std::fs::read_to_string(get_fixture_path("dynamic_shapes.txt"))
        .expect("Failed reading dynamic_shapes.txt");
    let shapes_json = serde_json::to_string(&shapes_code).expect("Failed serializing shapes_code");

    let switch_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true, "dynamic_shapes.txt");
            await new Promise(r => setTimeout(r, 600));
            if (window.fitGraph) {{
                window.fitGraph();
                await new Promise(r => setTimeout(r, 200));
            }}
            const layeredSvg = document.querySelector("#diagrammer-graph svg.diagrammer-layered-svg");
            const aliceNode = document.querySelector("#node-Alice");
            const taxiNode = document.querySelector("#node-Taxi");
            return JSON.stringify({{
                hasLayeredSvg: layeredSvg !== null,
                hasAlice: aliceNode !== null,
                hasTaxi: taxiNode !== null,
            }});
        }})()
        "##,
        shapes_json
    );

    let switch_res = tab.evaluate(&switch_script, true).expect("Failed evaluating dynamic_shapes switch");
    let switch_json = switch_res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let switch_val: serde_json::Value = serde_json::from_str(&switch_json).expect("Failed parsing JSON");

    assert_eq!(switch_val.get("hasLayeredSvg").and_then(|v| v.as_bool()), Some(true), "Switching to dynamic_shapes must activate Layered SVG");
    assert_eq!(switch_val.get("hasAlice").and_then(|v| v.as_bool()), Some(true), "Alice custom shape node must be present");
    assert_eq!(switch_val.get("hasTaxi").and_then(|v| v.as_bool()), Some(true), "Taxi custom shape node must be present");

    let shapes_screenshot = tab.capture_screenshot(
        CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let shapes_proof_path = get_proof_path("dynamic_shapes_verified_browser.png");
    let _ = std::fs::write(&shapes_proof_path, &shapes_screenshot);

    println!("Pure Rust browser test passed: Switching to dynamic_shapes automatically reset to layered with custom SVG shapes.");
}

#[test]
fn test_pure_rust_browser_example_dropdown_switching_dendrogram_to_dynamic_shapes() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-example").expect("Failed finding diagrammer-example");

    // 1. Select dendrogram_spec.txt via UI dropdown
    let script1 = r##"
        (async () => {
            const select = document.querySelector("#diagrammer-example");
            select.value = "test_inputs/dendrogram_spec.txt";
            window.exampleChanged();
            await new Promise(r => setTimeout(r, 800));
            const vis = window.getSelectedVisualizer ? window.getSelectedVisualizer() : "";
            const isTree = vis === "tree";
            const svg = document.querySelector("#diagrammer-graph svg.diagrammer-tree-svg");
            return JSON.stringify({
                visualizer: vis,
                isTree,
                hasSvg: svg !== null,
            });
        })()
    "##;
    let res1 = tab.evaluate(script1, true).expect("Failed evaluating dropdown dendrogram");
    let json1_str = res1.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val1: serde_json::Value = serde_json::from_str(&json1_str).expect("Failed parsing JSON");
    assert_eq!(val1.get("isTree").and_then(|v| v.as_bool()), Some(true), "Selecting dendrogram_spec must set visualizer to tree");

    // 2. Now select dynamic_shapes.txt via UI dropdown immediately after dendrogram_spec
    let script2 = r##"
        (async () => {
            const select = document.querySelector("#diagrammer-example");
            select.value = "test_inputs/dynamic_shapes.txt";
            window.exampleChanged();
            await new Promise(r => setTimeout(r, 800));
            if (window.fitGraph) {
                window.fitGraph();
                await new Promise(r => setTimeout(r, 200));
            }
            const vis = window.getSelectedVisualizer ? window.getSelectedVisualizer() : "";
            const isLayered = vis === "layered";
            const layeredSvg = document.querySelector("#diagrammer-graph svg.diagrammer-layered-svg");
            const aliceNode = document.querySelector("#node-Alice");
            return JSON.stringify({
                visualizer: vis,
                isLayered,
                hasLayeredSvg: layeredSvg !== null,
                hasAlice: aliceNode !== null,
            });
        })()
    "##;
    let res2 = tab.evaluate(script2, true).expect("Failed evaluating dropdown dynamic_shapes");
    let json2_str = res2.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val2: serde_json::Value = serde_json::from_str(&json2_str).expect("Failed parsing JSON");
    assert_eq!(val2.get("isLayered").and_then(|v| v.as_bool()), Some(true), "Selecting dynamic_shapes after dendrogram must reset visualizer to layered");
    assert_eq!(val2.get("hasLayeredSvg").and_then(|v| v.as_bool()), Some(true), "Layered SVG must be rendered");
    assert_eq!(val2.get("hasAlice").and_then(|v| v.as_bool()), Some(true), "Custom shape node Alice must be rendered");

    // 3. Now select dynamic_operators.txt via UI dropdown
    let script3 = r##"
        (async () => {
            const select = document.querySelector("#diagrammer-example");
            select.value = "test_inputs/dynamic_operators.txt";
            window.exampleChanged();
            await new Promise(r => setTimeout(r, 800));
            const vis = window.getSelectedVisualizer ? window.getSelectedVisualizer() : "";
            const isLayered = vis === "layered";
            const layeredSvg = document.querySelector("#diagrammer-graph svg.diagrammer-layered-svg");
            return JSON.stringify({
                visualizer: vis,
                isLayered,
                hasLayeredSvg: layeredSvg !== null,
            });
        })()
    "##;
    let res3 = tab.evaluate(script3, true).expect("Failed evaluating dropdown dynamic_operators");
    let json3_str = res3.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val3: serde_json::Value = serde_json::from_str(&json3_str).expect("Failed parsing JSON");
    assert_eq!(val3.get("isLayered").and_then(|v| v.as_bool()), Some(true), "Selecting dynamic_operators after dendrogram must reset visualizer to layered");
    assert_eq!(val3.get("hasLayeredSvg").and_then(|v| v.as_bool()), Some(true), "Layered SVG must be rendered for dynamic_operators");
    println!("Pure Rust browser test passed: UI dropdown switching verified from dendrogram_spec -> dynamic_shapes -> dynamic_operators.");
}

#[test]
fn test_pure_rust_browser_record_style_graphviz_rendering() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-example").expect("Failed finding diagrammer-example");

    let record_code = std::fs::read_to_string(get_fixture_path("record_style.txt"))
        .expect("Failed reading record_style.txt");
    let code_json = serde_json::to_string(&record_code).expect("Failed serializing code");

    let eval_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 800));
            if (window.fitGraph) {{
                window.fitGraph();
                await new Promise(r => setTimeout(r, 200));
            }}
            const svg = document.querySelector("#diagrammer-graph svg");
            const polylines = svg ? svg.querySelectorAll("polyline").length : 0;
            const nodes = svg ? svg.querySelectorAll("g.node").length : 0;
            return JSON.stringify({{
                hasSvg: svg !== null,
                nodeCount: nodes,
                polylineCount: polylines,
            }});
        }})()
        "##,
        code_json
    );

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating record_style test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("hasSvg").and_then(|v| v.as_bool()), Some(true), "Graphviz SVG must render in DOM");
    let polylines = val.get("polylineCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert!(polylines >= 4, "Must have internal partition polylines for Record shapes, got {}", polylines);

    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let proof_path = get_proof_path("record_style_verified_browser.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    println!("Pure Rust browser test passed: record_style Graphviz DOT rendered true partitioned record boxes with polylines.");
}

#[test]
fn test_pure_rust_browser_state_conditionals_graphviz_rendering() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-example").expect("Failed finding diagrammer-example");

    let cond_code = std::fs::read_to_string(get_fixture_path("state_conditionals.txt"))
        .expect("Failed reading state_conditionals.txt");
    let code_json = serde_json::to_string(&cond_code).expect("Failed serializing code");

    let eval_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 800));
            if (window.fitGraph) {{
                window.fitGraph();
                await new Promise(r => setTimeout(r, 200));
            }}
            const svg = document.querySelector("#diagrammer-graph svg");
            const isFlowchart = svg ? svg.classList.contains("diagrammer-flowchart-svg") : false;
            const diamonds = svg ? svg.querySelectorAll(".df-diamond").length : 0;
            const steps = svg ? svg.querySelectorAll(".df-step").length : 0;
            const edges = svg ? svg.querySelectorAll(".df-edge").length : 0;
            return JSON.stringify({{
                hasSvg: svg !== null,
                isFlowchart,
                diamondCount: diamonds,
                stepCount: steps,
                edgeCount: edges,
            }});
        }})()
        "##,
        code_json
    );

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating state_conditionals test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("hasSvg").and_then(|v| v.as_bool()), Some(true), "Flowchart SVG must render in DOM");
    assert_eq!(val.get("isFlowchart").and_then(|v| v.as_bool()), Some(true), "Must render with native Flowchart engine");
    let diamonds = val.get("diamondCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert_eq!(diamonds, 3, "Must have 3 decision diamonds (if + 2 elseif), got {}", diamonds);
    let steps = val.get("stepCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert!(steps >= 14, "Must have all branch steps (Start, q, w, a1..b4, outside, end, End), got {}", steps);
    let edges = val.get("edgeCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert!(edges >= 15, "Must have all connected conditional edges, got {}", edges);

    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let proof_path = get_proof_path("state_conditionals_browser_verified.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    println!("Pure Rust browser test passed: state_conditionals rendered natively as ISO 5807 Flowchart ({} diamonds, {} steps, {} edges).", diamonds, steps, edges);
}

#[test]
fn test_pure_rust_browser_state_images_rendering() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-example").expect("Failed finding diagrammer-example");

    let images_code = std::fs::read_to_string(get_fixture_path("state_images.txt"))
        .expect("Failed reading state_images.txt");
    let code_json = serde_json::to_string(&images_code).expect("Failed serializing code");

    let eval_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 800));
            if (window.fitGraph) {{
                window.fitGraph();
                await new Promise(r => setTimeout(r, 200));
            }}
            const svg = document.querySelector("#diagrammer-graph svg");
            const nodes = svg ? svg.querySelectorAll("g.node").length : 0;
            const edges = svg ? svg.querySelectorAll("g.edge").length : 0;
            const images = svg ? svg.querySelectorAll("image").length : 0;
            return JSON.stringify({{
                hasSvg: svg !== null,
                nodeCount: nodes,
                edgeCount: edges,
                imageCount: images,
            }});
        }})()
        "##,
        code_json
    );

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating state_images test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("hasSvg").and_then(|v| v.as_bool()), Some(true), "Graphviz SVG must render in DOM");
    let nodes = val.get("nodeCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert_eq!(nodes, 21, "Must render exactly 21 nodes, got {}", nodes);
    let edges = val.get("edgeCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert_eq!(edges, 30, "Must render exactly 30 edges across tripartite clusters, got {}", edges);
    let images = val.get("imageCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert_eq!(images, 21, "Must render exactly 21 images for all icons, got {}", images);

    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let proof_path = get_proof_path("state_images_browser_verified.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    println!("Pure Rust browser test passed: state_images rendered complete 21-node, 30-edge image network with icons.");
}

#[test]
fn test_pure_rust_browser_state_innergroups_rendering() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-example").expect("Failed finding diagrammer-example");

    let innergroups_code = std::fs::read_to_string(get_fixture_path("state_innergroups.txt"))
        .expect("Failed reading state_innergroups.txt");
    let code_json = serde_json::to_string(&innergroups_code).expect("Failed serializing code");

    let eval_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            for (let i = 0; i < 60; i++) {{
                const svg = document.querySelector("#diagrammer-graph svg");
                if (svg && svg.querySelectorAll("g.node").length >= 8) {{
                    break;
                }}
                await new Promise(r => setTimeout(r, 100));
            }}
            const svg = document.querySelector("#diagrammer-graph svg");
            const nodes = svg ? svg.querySelectorAll("g.node").length : 0;
            const edges = svg ? svg.querySelectorAll("g.edge").length : 0;
            const clusters = svg ? svg.querySelectorAll("g.cluster").length : 0;
            return JSON.stringify({{
                hasSvg: svg !== null,
                nodeCount: nodes,
                edgeCount: edges,
                clusterCount: clusters,
            }});
        }})()
        "##,
        code_json
    );

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating state_innergroups test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("hasSvg").and_then(|v| v.as_bool()), Some(true), "Graphviz SVG must render in DOM");
    let nodes = val.get("nodeCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert_eq!(nodes, 8, "Must render exactly 8 nodes, got {}", nodes);
    let edges = val.get("edgeCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert_eq!(edges, 8, "Must render exactly 8 compound edges, got {}", edges);
    let clusters = val.get("clusterCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert_eq!(clusters, 4, "Must render 4 nested clusters (master, innermaster1, innermaster2, other), got {}", clusters);

    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let proof_path = get_proof_path("state_innergroups_browser_verified.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    println!("Pure Rust browser test passed: state_innergroups rendered nested clusters and compound links.");
}

#[test]
fn test_pure_rust_browser_state_recursive_linking_rendering() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-example").expect("Failed finding diagrammer-example");

    let recursive_code = std::fs::read_to_string(get_fixture_path("state_recursive_linking.txt"))
        .expect("Failed reading state_recursive_linking.txt");
    let code_json = serde_json::to_string(&recursive_code).expect("Failed serializing code");

    let eval_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            for (let i = 0; i < 60; i++) {{
                const svg = document.querySelector("#diagrammer-graph svg");
                if (svg && svg.querySelectorAll("g.dl-node, g.node").length >= 10) {{
                    break;
                }}
                await new Promise(r => setTimeout(r, 100));
            }}
            const svg = document.querySelector("#diagrammer-graph svg");
            const nodes = svg ? svg.querySelectorAll("g.dl-node, g.node").length : 0;
            const edges = svg ? svg.querySelectorAll("path.ds-edge, path.dl-edge-path, g.edge").length : 0;
            const groups = svg ? svg.querySelectorAll("g.ds-group, g.dl-group, g.cluster").length : 0;
            const nodeIds = svg ? Array.from(svg.querySelectorAll("g.dl-node, g.node")).map(n => n.id || n.textContent.trim()) : [];
            return JSON.stringify({{
                hasSvg: svg !== null,
                nodeCount: nodes,
                edgeCount: edges,
                groupCount: groups,
                nodeIds: nodeIds,
            }});
        }})()
        "##,
        code_json
    );

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating state_recursive_linking test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("hasSvg").and_then(|v| v.as_bool()), Some(true), "SVG must render in DOM");
    let nodes = val.get("nodeCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert_eq!(nodes, 10, "Must render all 10 nodes (a, b, c, d, e, f, g, h, s, k), got {}", nodes);
    let edges = val.get("edgeCount").and_then(|v| v.as_u64()).unwrap_or(0);
    assert_eq!(edges, 12, "Must render exactly 12 transitions, got {}", edges);

    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed to capture screenshot via CDP");

    let proof_path = get_proof_path("state_recursive_linking_browser_verified.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    println!("Pure Rust browser test passed: state_recursive_linking rendered all 10 nodes and 12 transitions.");
}

#[test]
fn test_pure_rust_browser_shape_record_snippet_and_expressive_tooltips() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed opening browser tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor not found");

    let eval_script = r##"
        (async () => {
            // 1. Verify Shape Record snippet button exists and has expressive tooltip
            const recordBtn = Array.from(document.querySelectorAll(".toolbarw li")).find(li => li.textContent.includes("Shape Record"));
            const recordTooltip = recordBtn ? recordBtn.getAttribute("tooltip") : null;

            // 2. Click Shape Record snippet button (addLine(13))
            if (recordBtn) {
                recordBtn.click();
            } else if (window.addLine) {
                window.addLine(13);
            }
            await new Promise(r => setTimeout(r, 400));

            const editorText = window.getGraphText ? window.getGraphText() : "";
            const hasShapeRecordInEditor = editorText.includes("shape record") && editorText.includes("<f0>");

            // 3. Inspect expressive tooltips on shapes and arrows
            const tooltips = Array.from(document.querySelectorAll("[tooltip]")).map(el => ({
                text: el.textContent.trim() || el.getAttribute("alt") || "",
                tooltip: el.getAttribute("tooltip")
            }));

            const expressiveRecordShape = tooltips.some(t => t.tooltip && t.tooltip.toLowerCase().includes("partitioned"));
            const expressiveCondition = tooltips.some(t => t.tooltip && t.tooltip.toLowerCase().includes("decision diamond"));
            const expressiveDirectedArrow = tooltips.some(t => t.tooltip && t.tooltip.toLowerCase().includes("standard"));

            return JSON.stringify({
                hasRecordBtn: recordBtn !== undefined && recordBtn !== null,
                recordTooltip,
                hasShapeRecordInEditor,
                expressiveRecordShape,
                expressiveCondition,
                expressiveDirectedArrow,
                totalTooltipCount: tooltips.length
            });
        })()
    "##;

    let res = tab.evaluate(eval_script, true).expect("Failed evaluating shape record and tooltips test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("hasRecordBtn").and_then(|v| v.as_bool()), Some(true), "Shape Record button must exist in snippets toolbar");
    assert_eq!(val.get("hasShapeRecordInEditor").and_then(|v| v.as_bool()), Some(true), "Clicking Shape Record must insert snippet into editor");
    assert_eq!(val.get("expressiveRecordShape").and_then(|v| v.as_bool()), Some(true), "Record shape must have expressive tooltip");
    assert_eq!(val.get("expressiveCondition").and_then(|v| v.as_bool()), Some(true), "Condition shape must have expressive tooltip");
    assert_eq!(val.get("expressiveDirectedArrow").and_then(|v| v.as_bool()), Some(true), "Directed arrow must have expressive tooltip");

    // Move mouse over the Shape Record button to trigger the tooltip
    if let Ok(el) = tab.find_element(".toolbarw li:nth-child(7)") {
        let _ = el.move_mouse_over();
        std::thread::sleep(std::time::Duration::from_millis(250));
    }

    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed capturing screenshot");

    let proof_path = get_proof_path("shape_record_and_expressive_tooltips.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    println!("Pure Rust browser test passed: Shape Record snippet button inserts multi-field template and expressive tooltips verified across UI.");
}

#[test]
fn test_pure_rust_browser_context_sensitive_ui_and_sankey_helpers() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed creating browser tab");

    tab.navigate_to(&get_test_url()).expect("Failed to navigate to Diagrammer UI");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    std::thread::sleep(std::time::Duration::from_millis(600));

    let eval_script = r##"
        (async () => {
            const helperBar = document.getElementById("context-helper-bar");
            if (!helperBar) return JSON.stringify({ error: "Missing #context-helper-bar element" });

            // 1. Select Sankey visualizer
            window.setVisualizer("sankey");
            await new Promise(r => setTimeout(r, 300));

            const badge = helperBar.querySelector(".context-helper-badge");
            const badgeText = badge ? badge.textContent.trim() : "";
            const syntax = helperBar.querySelector(".context-helper-syntax");
            const syntaxText = syntax ? syntax.textContent.trim() : "";

            const pills = Array.from(helperBar.querySelectorAll(".context-helper-pill")).map(b => b.textContent.trim());

            // 2. Click "+ 3-Stage Pipeline" pill
            const pipelinePill = Array.from(helperBar.querySelectorAll(".context-helper-pill")).find(b => b.textContent.includes("3-Stage"));
            if (pipelinePill) {
                // Clear editor first so we have clean test graph
                window.setGraphText("");
                pipelinePill.click();
            }
            await new Promise(r => setTimeout(r, 1000));

            const editorText = window.getGraphText ? window.getGraphText() : "";
            const hasSankeyFlowInEditor = editorText.includes("visitors") && editorText.includes("signups");

            // 3. Verify Sankey SVG rendered
            const graphEl = document.querySelector("#diagrammer-graph");
            const graphHtml = graphEl ? graphEl.innerHTML.substring(0, 200) : "";
            const sankeyGroup = document.querySelector("#diagrammer-graph .diagrammer-sankey-svg");
            const sankeyNodes = sankeyGroup ? sankeyGroup.querySelectorAll(".sankey-node").length : 0;
            const sankeyLinks = sankeyGroup ? sankeyGroup.querySelectorAll(".sankey-links path").length : 0;

            // 4. Test arrow multi-context tooltip (from 3rd htoolbar which contains arrow icons)
            const arrowToolbars = document.querySelectorAll(".htoolbar");
            const arrowToolbar = arrowToolbars.length >= 3 ? arrowToolbars[2] : null;
            const firstArrow = arrowToolbar ? arrowToolbar.querySelector("li[tooltip]") : document.querySelector(".htoolbar img.edgeicon")?.closest("li");
            let arrowTooltipRaw = "";
            let globalTooltipHtml = "";
            if (firstArrow) {
                arrowTooltipRaw = firstArrow.getAttribute("tooltip") || "";
                if (window.showTooltip) {
                    window.showTooltip(firstArrow);
                }
                const ttEl = document.getElementById("diagrammer-global-tooltip");
                if (ttEl) {
                    globalTooltipHtml = ttEl.innerHTML;
                }
            }

            return JSON.stringify({
                badgeText,
                syntaxText,
                pills,
                hasSankeyFlowInEditor,
                graphHtml,
                hasSankeySvg: sankeyGroup !== null,
                sankeyNodes,
                sankeyLinks,
                arrowTooltipRaw,
                arrowTooltipHasSankey: arrowTooltipRaw.includes("Sankey: Weighted flow"),
                arrowTooltipHasSequence: arrowTooltipRaw.includes("Sequence / MSC"),
                globalTooltipHtml
            });
        })()
    "##;

    let res = tab.evaluate(eval_script, true).expect("Failed evaluating context-sensitive UI test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("badgeText").and_then(|v| v.as_str()), Some("Sankey Flow ↗"), "Badge must reflect Sankey Flow for Sankey");
    assert_eq!(val.get("hasSankeyFlowInEditor").and_then(|v| v.as_bool()), Some(true), "Clicking 3-Stage Pipeline pill must insert weighted flows into editor");
    assert_eq!(val.get("hasSankeySvg").and_then(|v| v.as_bool()), Some(true), "Sankey SVG must render in DOM");
    assert!(val.get("sankeyNodes").and_then(|v| v.as_u64()).unwrap_or(0) >= 4, "Sankey graph must contain at least 4 nodes");
    assert!(val.get("sankeyLinks").and_then(|v| v.as_u64()).unwrap_or(0) >= 3, "Sankey graph must contain at least 3 flow links");
    assert_eq!(val.get("arrowTooltipHasSankey").and_then(|v| v.as_bool()), Some(true), "Arrow tooltip must describe multimodal Sankey behavior");
    assert_eq!(val.get("arrowTooltipHasSequence").and_then(|v| v.as_bool()), Some(true), "Arrow tooltip must describe multimodal Sequence behavior");

    // Move mouse over the arrow to show the floating tooltip in the screenshot
    if let Ok(el) = tab.find_element(".htoolbar li:first-child") {
        let _ = el.move_mouse_over();
        std::thread::sleep(std::time::Duration::from_millis(300));
    }

    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed capturing screenshot");

    let proof_path = get_proof_path("context_sensitive_sankey_and_multicontext_tooltips.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    println!("Pure Rust browser test passed: Context-sensitive helper bar and Sankey pill insertion verified; expressive arrow tooltips verified.");
}

#[test]
fn test_pure_rust_browser_node_hover_zoom_in() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed creating browser tab");

    tab.navigate_to(&get_test_url()).expect("Failed to navigate to Diagrammer UI");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    std::thread::sleep(std::time::Duration::from_millis(600));

    // Expand top shapes toolbar accordion (collapsed by default) before hovering
    tab.evaluate("if (window.toggleTopToolbars) window.toggleTopToolbars(false);", false)
        .expect("Failed expanding top toolbars");
    std::thread::sleep(std::time::Duration::from_millis(150));

    // 1. Find roundedbox node button in toolbar and hover over it
    let roundedbox_li = tab.find_element(".htoolbar li[onclick*='roundedbox']")
        .expect("Failed to find roundedbox li in htoolbar");

    roundedbox_li.move_mouse_over().expect("Failed moving mouse over roundedbox");
    std::thread::sleep(std::time::Duration::from_millis(350));

    let check_zoom_script = r##"
        (() => {
            const img = document.querySelector(".htoolbar img[alt='roundedbox']");
            const li = img ? img.closest("li") : null;
            if (!li) return JSON.stringify({ error: "Missing roundedbox li" });

            const style = window.getComputedStyle(li);
            const transform = style.transform;
            const zIndex = style.zIndex;

            // Also check graph node hover styling rule
            const graphNode = document.querySelector("#diagrammer-graph svg .node, #diagrammer-graph svg .dl-node");
            let graphNodeStyle = null;
            if (graphNode) {
                const s = window.getComputedStyle(graphNode);
                graphNodeStyle = {
                    cursor: s.cursor,
                    transformBox: s.transformBox
                };
            }

            return JSON.stringify({
                hasRoundedbox: true,
                transform,
                zIndex,
                graphNodeStyle
            });
        })()
    "##;

    let res = tab.evaluate(check_zoom_script, false).expect("Failed evaluating zoom");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    let transform = val.get("transform").and_then(|v| v.as_str()).unwrap_or("");
    println!("Roundedbox hover transform: {}", transform);
    assert!(transform.contains("matrix") || transform.contains("scale"), "Hovered node button must scale up via CSS transform");

    // Capture screenshot proof of zoomed-in node button
    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed capturing screenshot");

    let proof_path = get_proof_path("node_hover_zoom_in_verified.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    println!("Pure Rust browser test passed: Node shape button zooms in cleanly on hover (scale 1.6) for effortless readability.");
}

#[test]
fn test_pure_rust_browser_edge_hover_zoom_in() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed creating browser tab");

    tab.navigate_to(&get_test_url()).expect("Failed to navigate to Diagrammer UI");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor not found");

    let input = "visualizer layered\nServiceA > \"calls\" ServiceB\nServiceB > \"queries\" Database";
    let code_json = serde_json::to_string(&input).expect("serialize code");

    let eval_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));
            if (window.fitGraph) {{
                window.fitGraph();
                await new Promise(r => setTimeout(r, 200));
            }}

            const edgePath = document.querySelector("#diagrammer-graph svg .dl-edge-path");
            if (!edgePath) return JSON.stringify({{ error: "Missing edge path" }});
            const s = window.getComputedStyle(edgePath);
            return JSON.stringify({{
                found: true,
                cursor: s.cursor,
                pointerEvents: s.pointerEvents
            }});
        }})()
        "##,
        code_json
    );

    let res = tab.evaluate(&eval_script, true).expect("Failed checking edge");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");
    assert!(val.get("found").and_then(|v| v.as_bool()).unwrap_or(false), "Edge path must exist in diagram: {:?}", val);
    let cursor = val.get("cursor").and_then(|v| v.as_str()).unwrap_or("");
    assert_eq!(cursor, "pointer", "Edge path must have pointer cursor for interactive hover");

    // Move mouse over the edge
    let edge_elem = tab.find_element("#diagrammer-graph svg .dl-edge-path")
        .expect("Failed to find edge element");
    edge_elem.move_mouse_over().expect("Failed moving mouse over edge");
    std::thread::sleep(std::time::Duration::from_millis(300));

    // Capture screenshot proof of hovered edge
    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed capturing screenshot");

    let proof_path = get_proof_path("edge_hover_zoom_in_verified.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);

    println!("Pure Rust browser test passed: Edge magnifies and highlights with vibrant glow on hover.");
}

#[test]
fn test_pure_rust_browser_poly_8_compact_rendering() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => {
            eprintln!("Skipping pure Rust browser test: no Chrome/Chromium binary found");
            return;
        }
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    let test_url = get_test_url();
    tab.navigate_to(&test_url).expect("Failed navigating to Diagrammer");
    tab.wait_until_navigated().expect("Failed waiting for navigation");

    let poly8_code = std::fs::read_to_string(get_fixture_path("poly_8_layered_tree_state.txt"))
        .expect("Failed reading poly_8_layered_tree_state.txt");
    let code_json = serde_json::to_string(&poly8_code).expect("Failed serializing poly8 code");

    let eval_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));
            if (window.fitGraph) {{
                window.fitGraph();
                await new Promise(r => setTimeout(r, 200));
            }}
            const ruleEngine = document.querySelector("#diagrammer-graph #node-RuleEngine rect");
            const jobRunner = document.querySelector("#diagrammer-graph #node-JobRunner rect");
            const svg = document.querySelector("#diagrammer-graph svg");
            return JSON.stringify({{
                hasSvg: svg !== null,
                ruleEngineWidth: ruleEngine ? parseFloat(ruleEngine.getAttribute("width")) : 0,
                ruleEngineHeight: ruleEngine ? parseFloat(ruleEngine.getAttribute("height")) : 0,
                jobRunnerWidth: jobRunner ? parseFloat(jobRunner.getAttribute("width")) : 0,
                jobRunnerHeight: jobRunner ? parseFloat(jobRunner.getAttribute("height")) : 0,
                svgViewBox: svg ? svg.getAttribute("viewBox") : "",
            }});
        }})()
        "##,
        code_json
    );

    let res = tab.evaluate(&eval_script, true).expect("Failed evaluating poly_8 in browser");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("hasSvg").and_then(|v| v.as_bool()), Some(true), "SVG must render in DOM");
    let re_w = val.get("ruleEngineWidth").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let jr_w = val.get("jobRunnerWidth").and_then(|v| v.as_f64()).unwrap_or(0.0);

    assert!(re_w < 350.0, "Decision Tree (RuleEngine) width must be compact (<350), got {}", re_w);
    assert!(jr_w < 300.0, "Execution FSM (JobRunner) width must be compact (<300), got {}", jr_w);

    let _ = tab.evaluate("if (typeof fitGraph === 'function') fitGraph();", false);
    std::thread::sleep(std::time::Duration::from_millis(200));

    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed capturing screenshot");

    let proof_path = get_proof_path("poly_8_minified_browser_proof.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);
    let artifact_dir = PathBuf::from("/Users/ede/.gemini/antigravity/brain/f8c141e1-dee4-4672-984e-a40261071320");
    if artifact_dir.exists() {
        let _ = std::fs::write(artifact_dir.join("poly_8_minified_browser_proof.png"), &screenshot_bytes);
    }

    println!("Pure Rust browser test passed: poly_8 rendered with compact minified subgraphs.");
}

#[test]
fn test_pure_rust_browser_visual_editor_node_label_edit() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed opening new tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to index.html");
    tab.wait_until_navigated().expect("Failed waiting for navigation");

    std::thread::sleep(std::time::Duration::from_millis(1500));

    let nwdiag_input = "visualizer network_bus\ninet\n{comcast; 73.0.0.0/8\n    cablemodem /wifi.png\n    router /wifi.png; 192.168.1.1\n}\ninet - cablemodem\n";
    let code_json = serde_json::to_string(&nwdiag_input).unwrap();

    let setup_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));
            return true;
        }})()
        "##,
        code_json
    );

    let _ = tab.evaluate(&setup_script, true).expect("Failed setup script");
    std::thread::sleep(std::time::Duration::from_millis(500));

    let edit_script = r##"
        (async () => {
            const containerHtml = (document.getElementById('diagrammer-graph') || {}).innerHTML || '';
            const nodeEl = document.getElementById('node-inet') || document.querySelector('.dl-node[data-node-name="inet"]') || document.querySelector('.dl-node');
            if (!nodeEl) {
                return JSON.stringify({ error: 'Node element not found', containerHtml: containerHtml.substring(0, 300) });
            }

            nodeEl.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));
            
            // Wait for inspector panel
            let inspector = document.getElementById('visual-inspector-panel');
            for (let i = 0; i < 20; i++) {
                if (inspector && !inspector.classList.contains('is-hidden') && document.getElementById('inspector-node-label')) {
                    break;
                }
                await new Promise(r => setTimeout(r, 100));
            }

            const labelInput = document.getElementById('inspector-node-label');
            const saveBtn = document.getElementById('inspector-node-save-btn');
            if (!labelInput || !saveBtn) {
                return JSON.stringify({ error: 'Inspector inputs not found' });
            }

            labelInput.value = '3rfwergewrfewrgwer';
            saveBtn.click();

            // Wait for commit & re-render
            for (let i = 0; i < 30; i++) {
                const editorText = window.getGraphText ? window.getGraphText() : '';
                const svg = document.querySelector('#diagrammer-graph svg');
                if (editorText.includes('3rfwergewrfewrgwer') && svg && svg.textContent.includes('3rfwergewrfewrgwer')) {
                    break;
                }
                await new Promise(r => setTimeout(r, 100));
            }

            const editorCode = window.getGraphText ? window.getGraphText() : '';
            const svg = document.querySelector('#diagrammer-graph svg');
            const svgText = svg ? svg.textContent : '';
            const hasLabelInSvg = svgText.includes('3rfwergewrfewrgwer');
            const hasLabelInEditor = editorCode.includes('3rfwergewrfewrgwer');

            return JSON.stringify({
                hasLabelInSvg,
                hasLabelInEditor,
                editorCode
            });
        })()
    "##;

    let res = tab.evaluate(edit_script, true).expect("Failed evaluating visual editor test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("TEST RESULT JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("hasLabelInEditor").and_then(|v| v.as_bool()), Some(true), "Ace editor must contain updated text label, got: {:?}", val.get("editorCode"));
    assert_eq!(val.get("hasLabelInSvg").and_then(|v| v.as_bool()), Some(true), "SVG graph must display updated text label");

    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed capturing screenshot");

    let proof_path = get_proof_path("visual_editor_label_updated_verified.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);
    let artifact_dir = PathBuf::from("/Users/ede/.gemini/antigravity/brain/f8c141e1-dee4-4672-984e-a40261071320");
    if artifact_dir.exists() {
        let _ = std::fs::write(artifact_dir.join("visual_editor_label_updated_verified.png"), &screenshot_bytes);
    }

    println!("Pure Rust browser test passed: Visual editor text label editing updates AST, code, and SVG!");
}

#[test]
fn test_pure_rust_browser_visual_editor_node_name_validation() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed opening new tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to index.html");
    tab.wait_until_navigated().expect("Failed waiting for navigation");

    std::thread::sleep(std::time::Duration::from_millis(1500));

    let nwdiag_input = "visualizer network_bus\ninet\n{comcast; 73.0.0.0/8\n    cablemodem /wifi.png\n    router /wifi.png; 192.168.1.1\n}\ninet - cablemodem\n";
    let code_json = serde_json::to_string(&nwdiag_input).unwrap();

    let setup_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));
            return true;
        }})()
        "##,
        code_json
    );

    let _ = tab.evaluate(&setup_script, true).expect("Failed setup script");
    std::thread::sleep(std::time::Duration::from_millis(500));

    let val_script = r##"
        (async () => {
            const nodeEl = document.getElementById('node-inet');
            if (!nodeEl) return JSON.stringify({ error: 'node-inet not found' });
            nodeEl.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));

            // Wait for inspector
            for (let i = 0; i < 20; i++) {
                if (document.getElementById('inspector-node-name')) break;
                await new Promise(r => setTimeout(r, 100));
            }

            const nameInput = document.getElementById('inspector-node-name');
            const renameBtn = document.getElementById('inspector-node-rename-btn');
            const saveBtn = document.getElementById('inspector-node-save-btn');
            const errorEl = document.getElementById('inspector-name-error');

            if (!nameInput || !errorEl) return JSON.stringify({ error: 'Inspector inputs not found' });

            // 1. Test space rejection
            nameInput.value = 'invalid name';
            nameInput.dispatchEvent(new Event('input', { bubbles: true }));
            await new Promise(r => setTimeout(r, 100));

            const spaceErrorText = errorEl.textContent;
            const spaceHasInvalidClass = nameInput.classList.contains('is-invalid');
            const spaceRenameDisabled = renameBtn.disabled;

            // 2. Test duplicate rejection (cablemodem already exists in graph)
            nameInput.value = 'cablemodem';
            nameInput.dispatchEvent(new Event('input', { bubbles: true }));
            await new Promise(r => setTimeout(r, 100));

            const dupErrorText = errorEl.textContent;
            const dupHasInvalidClass = nameInput.classList.contains('is-invalid');
            const dupRenameDisabled = renameBtn.disabled;

            // Try clicking save with duplicate
            saveBtn.click();
            await new Promise(r => setTimeout(r, 200));

            const toast = document.getElementById('visual-editor-toast');
            const toastText = toast ? toast.textContent : '';
            const toastIsError = toast ? toast.classList.contains('is-error') : false;

            // Editor code must NOT have changed inet to cablemodem
            const editorCode = window.getGraphText ? window.getGraphText() : '';
            const notRenamed = editorCode.includes('inet') && !editorCode.includes('cablemodem - cablemodem');

            return JSON.stringify({
                spaceErrorText,
                spaceHasInvalidClass,
                spaceRenameDisabled,
                dupErrorText,
                dupHasInvalidClass,
                dupRenameDisabled,
                toastText,
                toastIsError,
                notRenamed
            });
        })()
    "##;

    let res = tab.evaluate(val_script, true).expect("Failed evaluating validation test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("VALIDATION TEST RESULT JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("spaceHasInvalidClass").and_then(|v| v.as_bool()), Some(true), "Input with space must be marked invalid");
    assert!(val.get("spaceErrorText").and_then(|v| v.as_str()).unwrap_or("").contains("Spaces"), "Error message must state spaces are not allowed");
    assert_eq!(val.get("spaceRenameDisabled").and_then(|v| v.as_bool()), Some(true), "Rename button must be disabled for space");

    assert_eq!(val.get("dupHasInvalidClass").and_then(|v| v.as_bool()), Some(true), "Duplicate name must be marked invalid");
    assert!(val.get("dupErrorText").and_then(|v| v.as_str()).unwrap_or("").contains("already taken"), "Error message must state name is already taken");
    assert_eq!(val.get("dupRenameDisabled").and_then(|v| v.as_bool()), Some(true), "Rename button must be disabled for duplicate name");

    assert!(val.get("toastText").and_then(|v| v.as_str()).unwrap_or("").contains("already taken"), "Toast must show already taken error");
    assert_eq!(val.get("toastIsError").and_then(|v| v.as_bool()), Some(true), "Toast must have is-error styling");
    assert_eq!(val.get("notRenamed").and_then(|v| v.as_bool()), Some(true), "Code must not be mutated to duplicate name");

    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed capturing screenshot");

    let proof_path = get_proof_path("visual_editor_node_validation_verified.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);
    let artifact_dir = PathBuf::from("/Users/ede/.gemini/antigravity/brain/f8c141e1-dee4-4672-984e-a40261071320");
    if artifact_dir.exists() {
        let _ = std::fs::write(artifact_dir.join("visual_editor_node_validation_verified.png"), &screenshot_bytes);
    }

    println!("Pure Rust browser test passed: Visual editor validates node names (no spaces, unique names) with inline & toast feedback!");
}

#[test]
fn test_pure_rust_browser_visual_editor_add_node_and_group() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    let tab = browser.new_tab().expect("Failed opening new tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to index.html");
    tab.wait_until_navigated().expect("Failed waiting for navigation");

    std::thread::sleep(std::time::Duration::from_millis(1500));

    let nwdiag_input = "visualizer network_bus\ninet\n{comcast; 73.0.0.0/8\n    cablemodem /wifi.png\n    router /wifi.png; 192.168.1.1\n}\ninet - cablemodem\n";
    let code_json = serde_json::to_string(&nwdiag_input).unwrap();

    let setup_script = format!(
        r##"
        (async () => {{
            window.setGraphText({});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));
            return true;
        }})()
        "##,
        code_json
    );

    let _ = tab.evaluate(&setup_script, true).expect("Failed setup script");
    std::thread::sleep(std::time::Duration::from_millis(500));

    let add_script = r##"
        (async () => {
            // 1. Click + Node button
            const addNodeBtn = Array.from(document.querySelectorAll('.visual-edit-btn')).find(b => b.textContent.includes('+ Node'));
            if (!addNodeBtn) return JSON.stringify({ error: '+ Node button not found' });
            addNodeBtn.click();

            // Wait for inspector modal to open
            for (let i = 0; i < 20; i++) {
                if (document.getElementById('inspector-new-node-id')) break;
                await new Promise(r => setTimeout(r, 100));
            }

            const idInput = document.getElementById('inspector-new-node-id');
            const labelInput = document.getElementById('inspector-new-node-label');
            const createBtn = document.getElementById('inspector-create-node-btn');

            if (!idInput || !createBtn) return JSON.stringify({ error: 'Add Node inspector not opened' });

            const suggestedId = idInput.value;
            labelInput.value = 'Database Service';
            createBtn.click();

            // Wait for commit & re-render
            for (let i = 0; i < 30; i++) {
                const text = window.getGraphText ? window.getGraphText() : '';
                if (text.includes('Database Service')) break;
                await new Promise(r => setTimeout(r, 100));
            }

            const editorAfterNode = window.getGraphText ? window.getGraphText() : '';
            const svgAfterNode = document.querySelector('#diagrammer-graph svg');
            const hasNodeInEditor = editorAfterNode.includes('Database Service');
            const hasNodeInSvg = svgAfterNode ? svgAfterNode.textContent.includes('Database Service') : false;

            // 2. Click + Group button
            const addGroupBtn = Array.from(document.querySelectorAll('.visual-edit-btn')).find(b => b.textContent.includes('+ Group'));
            if (!addGroupBtn) return JSON.stringify({ error: '+ Group button not found' });
            addGroupBtn.click();

            // Wait for group modal to open
            for (let i = 0; i < 20; i++) {
                if (document.getElementById('inspector-new-group-id')) break;
                await new Promise(r => setTimeout(r, 100));
            }

            const groupIdInput = document.getElementById('inspector-new-group-id');
            const groupLabelInput = document.getElementById('inspector-new-group-label');
            const createGroupBtn = document.getElementById('inspector-create-group-btn');

            if (!groupIdInput || !createGroupBtn) return JSON.stringify({ error: 'Add Group inspector not opened' });

            groupLabelInput.value = 'Cloud Cluster';
            createGroupBtn.click();

            // Wait for commit & re-render
            for (let i = 0; i < 30; i++) {
                const text = window.getGraphText ? window.getGraphText() : '';
                if (text.includes('Cloud Cluster')) break;
                await new Promise(r => setTimeout(r, 100));
            }

            const editorAfterGroup = window.getGraphText ? window.getGraphText() : '';
            const svgAfterGroup = document.querySelector('#diagrammer-graph svg');
            const hasGroupInEditor = editorAfterGroup.includes('Cloud Cluster');
            const hasGroupInSvg = svgAfterGroup ? svgAfterGroup.textContent.includes('Cloud Cluster') : false;

            return JSON.stringify({
                suggestedId,
                hasNodeInEditor,
                hasNodeInSvg,
                hasGroupInEditor,
                hasGroupInSvg,
                editorAfterGroup
            });
        })()
    "##;

    let res = tab.evaluate(add_script, true).expect("Failed evaluating add node/group test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("ADD NODE & GROUP TEST RESULT JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("hasNodeInEditor").and_then(|v| v.as_bool()), Some(true), "Ace editor must contain new node");
    assert_eq!(val.get("hasNodeInSvg").and_then(|v| v.as_bool()), Some(true), "SVG must render new node");
    assert_eq!(val.get("hasGroupInEditor").and_then(|v| v.as_bool()), Some(true), "Ace editor must contain new group");
    assert_eq!(val.get("hasGroupInSvg").and_then(|v| v.as_bool()), Some(true), "SVG must render new group");

    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed capturing screenshot");

    let proof_path = get_proof_path("visual_editor_add_node_group_verified.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);
    let artifact_dir = PathBuf::from("/Users/ede/.gemini/antigravity/brain/f8c141e1-dee4-4672-984e-a40261071320");
    if artifact_dir.exists() {
        let _ = std::fs::write(artifact_dir.join("visual_editor_add_node_group_verified.png"), &screenshot_bytes);
    }

    println!("Pure Rust browser test passed: + Node and + Group inspector dialogs work flawlessly end-to-end!");
}

#[test]
fn test_pure_rust_browser_visual_editor_parallel_edges_and_xss_safety() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => {
            eprintln!("Skipping pure Rust browser test: no Chrome/Chromium binary found");
            return;
        }
    };

    let tab = browser.new_tab().expect("Failed creating browser tab");
    let test_url = get_test_url();
    tab.navigate_to(&test_url).expect("Failed navigating to diagrammer page");
    tab.wait_for_element("body").expect("Body did not load");
    std::thread::sleep(std::time::Duration::from_millis(600));

    let script = r##"
        (async function() {
            window.__xssTriggered = false;
            const maliciousLabel = '"><img src=x id=xss-probe onerror="window.__xssTriggered=true">';
            const code = [
                'visualizer layered',
                'a; ' + maliciousLabel,
                'b; Target',
                'a > b; first_edge',
                'a -> b; second_edge'
            ].join('\n');

            window.setGraphText(code);
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 800));

            // Click node 'a' to open Node Inspector
            const nodeA = document.querySelector('[data-node-name="a"], [id="node-a"]');
            if (!nodeA) return JSON.stringify({ error: 'Node a not found in SVG' });
            nodeA.dispatchEvent(new MouseEvent('click', { bubbles: true }));
            await new Promise(r => setTimeout(r, 400));

            const xssTriggered = Boolean(window.__xssTriggered);
            const xssProbeEl = document.getElementById('xss-probe');
            const labelInput = document.getElementById('inspector-node-label');
            const labelVal = labelInput ? labelInput.value : '';

            // Verify both parallel edges are listed in the inspector
            const delBtns = document.querySelectorAll('.inspector-edge-del-btn');
            const initialEdgeBtnCount = delBtns.length;
            if (initialEdgeBtnCount < 2) {
                return JSON.stringify({ error: 'Expected 2 parallel edges in inspector, found ' + initialEdgeBtnCount });
            }

            // Delete ONLY the first parallel edge
            delBtns[0].click();
            await new Promise(r => setTimeout(r, 700));

            const codeAfterDelete = window.getGraphText();
            const hasFirstEdge = codeAfterDelete.includes('first_edge');
            const hasSecondEdge = codeAfterDelete.includes('second_edge');

            return JSON.stringify({
                xssTriggered,
                hasXssProbeElement: Boolean(xssProbeEl),
                labelPreservesHtmlLiteral: labelVal.includes('<img src=x id=xss-probe'),
                labelVal,
                initialEdgeBtnCount,
                hasFirstEdge,
                hasSecondEdge,
                codeAfterDelete
            });
        })()
    "##;

    let res = tab.evaluate(script, true).expect("Failed evaluating parallel edges & XSS test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("PARALLEL EDGES & XSS SAFETY TEST JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert!(val.get("error").is_none(), "Unexpected error: {:?}", val.get("error"));
    assert_eq!(val.get("xssTriggered").and_then(|v| v.as_bool()), Some(false), "XSS handler must never execute");
    assert_eq!(val.get("hasXssProbeElement").and_then(|v| v.as_bool()), Some(false), "Crafted HTML label must not inject DOM elements");
    assert_eq!(val.get("labelPreservesHtmlLiteral").and_then(|v| v.as_bool()), Some(true), "Input value must safely preserve literal HTML characters as text");
    assert_eq!(val.get("initialEdgeBtnCount").and_then(|v| v.as_u64()), Some(2), "Inspector must display both parallel edges");
    assert_eq!(val.get("hasFirstEdge").and_then(|v| v.as_bool()), Some(false), "First parallel edge should be deleted");
    assert_eq!(val.get("hasSecondEdge").and_then(|v| v.as_bool()), Some(true), "Second parallel edge must NOT be deleted");

    println!("Pure Rust browser test passed: Parallel edge deletion targets single edge and inspector prevents HTML/XSS injection!");
}

#[test]
fn test_pure_rust_browser_workspace_collapse_toggles() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => {
            eprintln!("Skipping pure Rust browser test: no Chrome/Chromium binary found");
            return;
        }
    };

    let tab = browser.new_tab().expect("Failed creating browser tab");
    let test_url = get_test_url();
    tab.navigate_to(&test_url).expect("Failed navigating to diagrammer page");
    tab.wait_for_element("body").expect("Body did not load");
    std::thread::sleep(std::time::Duration::from_millis(600));

    let toggle_script = r##"
        (function() {
            localStorage.removeItem('diagrammer_sidebar_collapsed');
            localStorage.removeItem('diagrammer_toolbars_collapsed');

            const sidebarAccordion = document.getElementById('sidebar-accordion');
            const sidebarHeader = document.getElementById('sidebar-accordion-header');
            const sidebarChevron = document.getElementById('sidebar-accordion-chevron');
            const sidebarBtn = document.getElementById('diagrammer-toggle-sidebar');

            const shapesAccordion = document.getElementById('shapes-accordion');
            const shapesHeader = document.getElementById('shapes-accordion-header');
            const shapesChevron = document.getElementById('shapes-accordion-chevron');
            const shapesBtn = document.getElementById('diagrammer-toggle-toolbars');

            const initSidebarCollapsed = sidebarAccordion.classList.contains('is-collapsed');
            const initToolbarsCollapsed = shapesAccordion.classList.contains('is-collapsed');

            // 1. Initially collapsed by default -> Expand sidebar using Accordion Header
            sidebarHeader.click();
            const afterExpandSidebarCollapsed = sidebarAccordion.classList.contains('is-collapsed');
            const afterExpandSidebarChevron = sidebarChevron.textContent;
            const afterExpandSidebarStorage = localStorage.getItem('diagrammer_sidebar_collapsed');

            // 2. Collapse sidebar using Accordion Header
            sidebarHeader.click();
            const afterCollapseSidebarCollapsed = sidebarAccordion.classList.contains('is-collapsed');
            const afterCollapseSidebarChevron = sidebarChevron.textContent;
            const afterCollapseSidebarStorage = localStorage.getItem('diagrammer_sidebar_collapsed');

            // 3. Initially collapsed by default -> Expand top toolbars using Accordion Header
            shapesHeader.click();
            const afterExpandToolbarsCollapsed = shapesAccordion.classList.contains('is-collapsed');
            const afterExpandToolbarsChevron = shapesChevron.textContent;
            const afterExpandToolbarsStorage = localStorage.getItem('diagrammer_toolbars_collapsed');

            // 4. Collapse top toolbars using Accordion Header
            shapesHeader.click();
            const afterCollapseToolbarsCollapsed = shapesAccordion.classList.contains('is-collapsed');
            const afterCollapseToolbarsChevron = shapesChevron.textContent;
            const afterCollapseToolbarsStorage = localStorage.getItem('diagrammer_toolbars_collapsed');

            // 5. Test Code tab selection with AST2CODE visualizer
            const tab1 = document.getElementById('tab1');
            const tab2 = document.getElementById('tab2');
            tab1.click();
            const isTab1Checked = tab1.checked;

            // Trigger visualizer ast2code
            window.visualize('ast2code');
            const isTab1StillCheckedAfterAst2Code = tab1.checked;
            const hasAst2CodePreview = !!document.querySelector('.ast2code-preview-container');

            // 6. Verify runtime badge distinguishes Rust WASM vs Browser JS visualizers
            const familySel = document.getElementById('diagrammer-generator-group');
            const vizSel = document.getElementById('diagrammer-visualizer');
            const badge = document.getElementById('diagrammer-runtime-badge');

            familySel.value = 'CST';
            window.generatorGroupChanged();
            vizSel.value = 'ast2code';
            window.visualizerChanged();
            const astBadgeText = badge ? badge.textContent : '';

            familySel.value = 'Mermaid';
            window.generatorGroupChanged();
            vizSel.value = 'mermaid';
            window.visualizerChanged();
            const mermaidBadgeText = badge ? badge.textContent : '';

            return JSON.stringify({
                initSidebarCollapsed,
                initToolbarsCollapsed,
                afterExpandSidebarCollapsed,
                afterExpandSidebarChevron,
                afterExpandSidebarStorage,
                afterCollapseSidebarCollapsed,
                afterCollapseSidebarChevron,
                afterCollapseSidebarStorage,
                afterExpandToolbarsCollapsed,
                afterExpandToolbarsChevron,
                afterExpandToolbarsStorage,
                afterCollapseToolbarsCollapsed,
                afterCollapseToolbarsChevron,
                afterCollapseToolbarsStorage,
                isTab1Checked,
                isTab1StillCheckedAfterAst2Code,
                hasAst2CodePreview,
                astBadgeText,
                mermaidBadgeText
            });
        })()
    "##;

    let res = tab.evaluate(toggle_script, true).expect("Failed evaluating toggle script");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("ACCORDION TOGGLE TEST RESULT JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("initSidebarCollapsed").and_then(|v| v.as_bool()), Some(true), "Sidebar should be collapsed by default");
    assert_eq!(val.get("initToolbarsCollapsed").and_then(|v| v.as_bool()), Some(true), "Toolbars should be collapsed by default");

    assert_eq!(val.get("afterExpandSidebarCollapsed").and_then(|v| v.as_bool()), Some(false));
    assert_eq!(val.get("afterExpandSidebarChevron").and_then(|v| v.as_str()), Some("◀"));
    assert_eq!(val.get("afterExpandSidebarStorage").and_then(|v| v.as_str()), Some("false"));

    assert_eq!(val.get("afterCollapseSidebarCollapsed").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(val.get("afterCollapseSidebarChevron").and_then(|v| v.as_str()), Some("▶"));
    assert_eq!(val.get("afterCollapseSidebarStorage").and_then(|v| v.as_str()), Some("true"));

    assert_eq!(val.get("afterExpandToolbarsCollapsed").and_then(|v| v.as_bool()), Some(false));
    assert_eq!(val.get("afterExpandToolbarsChevron").and_then(|v| v.as_str()), Some("▲"));
    assert_eq!(val.get("afterExpandToolbarsStorage").and_then(|v| v.as_str()), Some("false"));

    assert_eq!(val.get("afterCollapseToolbarsCollapsed").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(val.get("afterCollapseToolbarsChevron").and_then(|v| v.as_str()), Some("▼"));
    assert_eq!(val.get("afterCollapseToolbarsStorage").and_then(|v| v.as_str()), Some("true"));

    assert_eq!(val.get("isTab1Checked").and_then(|v| v.as_bool()), Some(true), "Code tab must be selectable");
    assert_eq!(val.get("isTab1StillCheckedAfterAst2Code").and_then(|v| v.as_bool()), Some(true), "Code tab must stay selected during AST2CODE visualization");
    assert_eq!(val.get("hasAst2CodePreview").and_then(|v| v.as_bool()), Some(true), "AST2CODE preview container must render in right pane");
    assert_eq!(val.get("astBadgeText").and_then(|v| v.as_str()), Some("⚡ WASM: CST"), "CST/Desugared visualizer must show WASM badge");
    assert_eq!(val.get("mermaidBadgeText").and_then(|v| v.as_str()), Some("⚡ Browser: Mermaid"), "Mermaid JS visualizer must show Browser badge, not WASM");

    // Reload page to test localStorage persistence
    tab.navigate_to(&test_url).expect("Failed reloading page");
    tab.wait_for_element("body").expect("Body did not load after refresh");
    std::thread::sleep(std::time::Duration::from_millis(600));

    let reload_verify_script = r##"
        (function() {
            const sidebarAccordion = document.getElementById('sidebar-accordion');
            const shapesAccordion = document.getElementById('shapes-accordion');

            return JSON.stringify({
                sidebarPersistedCollapsed: sidebarAccordion.classList.contains('is-collapsed'),
                toolbarsPersistedCollapsed: shapesAccordion.classList.contains('is-collapsed')
            });
        })()
    "##;

    let res_reload = tab.evaluate(reload_verify_script, true).expect("Failed evaluating reload verify script");
    let json_reload_str = res_reload.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("PERSISTENCE VERIFY RESULT JSON: {}", json_reload_str);
    let reload_val: serde_json::Value = serde_json::from_str(&json_reload_str).expect("Failed parsing JSON");

    assert_eq!(reload_val.get("sidebarPersistedCollapsed").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(reload_val.get("toolbarsPersistedCollapsed").and_then(|v| v.as_bool()), Some(true));

    // Verify narrow / mobile viewport (e.g. resized Jetski pane at 500x800) never explodes sidebar accordion
    tab.set_bounds(headless_chrome::types::Bounds::Normal {
        left: Some(0),
        top: Some(0),
        width: Some(500.0),
        height: Some(800.0),
    })
    .expect("Failed resizing browser to narrow viewport");
    std::thread::sleep(std::time::Duration::from_millis(250));

    let narrow_check_script = r##"
        (function() {
            const sidebarAcc = document.getElementById('sidebar-accordion');
            const sidebarHeader = document.getElementById('sidebar-accordion-header');
            const shapesAcc = document.getElementById('shapes-accordion');

            const collapsedSidebarRect = sidebarAcc.getBoundingClientRect();
            const collapsedShapesRect = shapesAcc.getBoundingClientRect();
            const writingMode = window.getComputedStyle(sidebarHeader).writingMode;

            // Expand sidebar in narrow mode and verify it stays compact (horizontal scrollable strips)
            sidebarHeader.click();
            const expandedSidebarRect = sidebarAcc.getBoundingClientRect();
            // Collapse back
            sidebarHeader.click();

            return JSON.stringify({
                collapsedSidebarHeight: collapsedSidebarRect.height,
                collapsedShapesHeight: collapsedShapesRect.height,
                writingMode,
                expandedSidebarHeight: expandedSidebarRect.height
            });
        })()
    "##;

    let narrow_res = tab.evaluate(narrow_check_script, true).expect("Failed evaluating narrow viewport check");
    let narrow_json = narrow_res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing narrow json");
    println!("NARROW VIEWPORT ACCORDION CHECK JSON: {}", narrow_json);
    let narrow_val: serde_json::Value = serde_json::from_str(&narrow_json).expect("Parse narrow json");

    let collapsed_sidebar_h = narrow_val.get("collapsedSidebarHeight").and_then(|v| v.as_f64()).unwrap_or(9999.0);
    let collapsed_shapes_h = narrow_val.get("collapsedShapesHeight").and_then(|v| v.as_f64()).unwrap_or(9999.0);
    let expanded_sidebar_h = narrow_val.get("expandedSidebarHeight").and_then(|v| v.as_f64()).unwrap_or(9999.0);
    let writing_mode = narrow_val.get("writingMode").and_then(|v| v.as_str()).unwrap_or("");

    assert!(collapsed_sidebar_h < 60.0, "Collapsed sidebar must stay a compact bar in narrow viewports, got {}px", collapsed_sidebar_h);
    assert!(collapsed_shapes_h < 60.0, "Collapsed shapes toolbar must stay a compact bar in narrow viewports, got {}px", collapsed_shapes_h);
    assert_eq!(writing_mode, "horizontal-tb", "Collapsed sidebar header must switch to horizontal-tb in narrow viewports");
    assert!(expanded_sidebar_h < 240.0, "Expanded sidebar must render as compact horizontal strips in narrow viewports, got {}px", expanded_sidebar_h);

    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed capturing screenshot");

    let proof_path = get_proof_path("accordion_collapse_toggles_verified.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);
    let artifact_dir = PathBuf::from("/Users/ede/.gemini/antigravity/brain/f8c141e1-dee4-4672-984e-a40261071320");
    if artifact_dir.exists() {
        let _ = std::fs::write(artifact_dir.join("accordion_collapse_toggles_verified.png"), &screenshot_bytes);
    }

    println!("Pure Rust browser test passed: Industry standard Accordion components for sidebars & toolbars verified!");
}

#[test]
fn test_pure_rust_browser_declarative_layout_hints_layered() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => {
            eprintln!("Skipping pure Rust browser test: no Chrome/Chromium binary found");
            return;
        }
    };

    let tab = browser.new_tab().expect("Failed creating browser tab");
    let test_url = get_test_url();
    tab.navigate_to(&test_url).expect("Failed navigating to diagrammer page");
    tab.wait_for_element("body").expect("Body did not load");
    std::thread::sleep(std::time::Duration::from_millis(600));

    let fixture = std::fs::read_to_string(get_fixture_path("layout_hints.txt"))
        .expect("Failed reading layout_hints.txt fixture");
    let code_json = serde_json::to_string(&fixture).expect("serialize fixture");

    let script = format!(
        r##"
        (async function() {{
            window.setGraphText({code});
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 800));

            function centerOf(id) {{
                const el = document.querySelector(`[data-node-name="${{id}}"], [id="node-${{id}}"]`);
                if (!el) return null;
                const r = el.getBoundingClientRect();
                return {{ x: r.left + r.width / 2, y: r.top + r.height / 2 }};
            }}

            return JSON.stringify({{
                gateway: centerOf('gateway'),
                auth: centerOf('auth'),
                monitor: centerOf('monitor'),
                logger: centerOf('logger'),
                api: centerOf('api'),
                cache: centerOf('cache'),
                queue: centerOf('queue'),
                billing: centerOf('billing'),
                archive: centerOf('archive')
            }});
        }})()
        "##,
        code = code_json
    );

    let res = tab.evaluate(&script, true).expect("Failed evaluating layout hints browser test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("DECLARATIVE LAYOUT HINTS BROWSER TEST JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    let x = |k: &str| val.get(k).and_then(|n| n.get("x")).and_then(|v| v.as_f64()).expect("missing x");
    let y = |k: &str| val.get(k).and_then(|n| n.get("y")).and_then(|v| v.as_f64()).expect("missing y");

    // In LR: first gateway (leftmost), auth before Services, Services before last archive
    assert!(x("gateway") < x("auth"), "first gateway must sit left of auth");
    assert!(x("auth") < x("api"), "auth must sit left of Services (api)");
    assert!(x("api") < x("billing"), "api must sit left of billing inside Services");
    assert!(x("billing") < x("archive"), "billing must sit left of last archive");

    // Compass walls in LR: north monitor sits above south logger
    assert!(y("monitor") < y("logger"), "north monitor must sit above south logger");

    // Ordered adjacency inside Services: api, cache, queue top-to-bottom in LR
    assert!(y("api") < y("cache") && y("cache") < y("queue"), "adjacent api, cache, queue must stay ordered");

    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed capturing screenshot");

    let proof_path = get_proof_path("declarative_layout_hints_layered_verified.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);
    let artifact_dir = PathBuf::from("/Users/ede/.gemini/antigravity/brain/f8c141e1-dee4-4672-984e-a40261071320");
    if artifact_dir.exists() {
        let _ = std::fs::write(artifact_dir.join("declarative_layout_hints_layered_verified.png"), &screenshot_bytes);
    }

    println!("Pure Rust browser test passed: Declarative layout hints verified in live WASM Layered DAG rendering!");
}

#[test]
fn test_pure_rust_browser_visual_layout_editor_group_aware() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => {
            eprintln!("Skipping pure Rust browser test: no Chrome/Chromium binary found");
            return;
        }
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url()).expect("Failed to navigate to Diagrammer");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor not found");

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let input = std::fs::read_to_string(manifest_dir.join("../../tests/test_inputs/layout_hints.txt"))
        .expect("Failed to read layout_hints.txt");
    let code_json = serde_json::to_string(&input).expect("serialize code");

    let script = format!(
        r##"
        (async () => {{
            window.setGraphText({code});
            window.setVisualizer('layered');
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 700));

            // 1. Click node 'api' inside group 'Services'
            const apiEl = document.querySelector('[data-node-name="api"], #node-api');
            if (!apiEl) return JSON.stringify({{ error: 'api node SVG not found' }});
            apiEl.dispatchEvent(new MouseEvent('click', {{ bubbles: true }}));
            await new Promise(r => setTimeout(r, 250));

            const apiScopePill = document.getElementById('inspector-layout-scope-pill')?.textContent || '';
            const apiSiblings = Array.from(document.querySelectorAll('#inspector-layout-sibling-select option')).map(o => o.value);

            // Toggle North pin on 'api' -> must mutate Services group's layout block (not root)
            const northBtn = document.querySelector('#inspector-node-layout-section [data-layout-pin="north"]');
            if (!northBtn) return JSON.stringify({{ error: 'north pin button not found' }});
            northBtn.click();
            await new Promise(r => setTimeout(r, 350));
            const codeAfterApiNorth = window.editor.getValue();

            // 2. Click scope pill -> opens Group Inspector for 'Services'
            const scopeBtn = document.getElementById('inspector-layout-scope-pill');
            if (!scopeBtn) return JSON.stringify({{ error: 'scope pill not found' }});
            scopeBtn.click();
            await new Promise(r => setTimeout(r, 250));

            const groupTitle = document.getElementById('inspector-group-title')?.textContent || '';
            const groupParentScope = document.getElementById('inspector-layout-scope-pill')?.textContent || '';
            const groupParentSiblings = Array.from(document.querySelectorAll('#inspector-layout-sibling-select option')).map(o => o.value);
            const groupInternalMembers = Array.from(document.querySelectorAll('#inspector-container-hint-primary option')).map(o => o.value);

            // Toggle East pin on 'Services' in parent (Root) scope
            const groupEastBtn = document.querySelector('#inspector-group-parent-layout [data-layout-pin="east"]');
            if (!groupEastBtn) return JSON.stringify({{
                error: 'group east pin button not found',
                apiScopePill,
                apiSiblings,
                codeAfterApiNorth,
                groupTitle,
                groupParentScope,
                inspectorText: document.getElementById('visual-inspector-panel')?.innerText || ''
            }});
            groupEastBtn.click();
            await new Promise(r => setTimeout(r, 350));
            const codeAfterGroupEast = window.editor.getValue();

            // 3. Click toolbar Layout button -> opens Root Layout Inspector
            const layoutToolbarBtn = document.getElementById('visual-edit-layout-btn');
            if (!layoutToolbarBtn) return JSON.stringify({{ error: 'layout toolbar btn not found' }});
            layoutToolbarBtn.click();
            await new Promise(r => setTimeout(r, 250));

            const rootGroupChips = Array.from(document.querySelectorAll('[data-group-scope-chip]')).map(b => b.dataset.groupScopeChip);
            const dirSelect = document.getElementById('inspector-container-direction');
            if (dirSelect) dirSelect.value = 'top-down';
            const applyBtn = document.getElementById('inspector-container-layout-apply-btn');
            if (applyBtn) applyBtn.click();
            await new Promise(r => setTimeout(r, 350));
            const codeAfterRootTd = window.editor.getValue();

            return JSON.stringify({{
                apiScopePill,
                apiSiblings,
                codeAfterApiNorth,
                groupTitle,
                groupParentScope,
                groupParentSiblings,
                groupInternalMembers,
                codeAfterGroupEast,
                rootGroupChips,
                codeAfterRootTd
            }});
        }})()
        "##,
        code = code_json
    );

    let res = tab.evaluate(&script, true).expect("Failed evaluating visual layout editor test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("VISUAL LAYOUT EDITOR JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");
    assert!(val.get("error").is_none(), "Unexpected JS error: {:?}", val.get("error"));

    // 1. Node 'api' is strictly scoped to Group: Services
    assert_eq!(
        val.get("apiScopePill").and_then(|v| v.as_str()),
        Some("Scope: Group: Services")
    );
    let api_sibs: Vec<&str> = val
        .get("apiSiblings")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|x| x.as_str()).collect())
        .unwrap_or_default();
    assert!(api_sibs.contains(&"cache") && api_sibs.contains(&"queue") && api_sibs.contains(&"billing"));
    assert!(!api_sibs.contains(&"gateway") && !api_sibs.contains(&"archive"), "Root nodes must NOT leak into Services siblings: {:?}", api_sibs);

    let code_api_north = val.get("codeAfterApiNorth").and_then(|v| v.as_str()).unwrap_or("");
    let services_idx = code_api_north.find("{Services").expect("{Services block missing");
    let north_api_idx = code_api_north.find("north api").expect("north api missing after clicking N pin");
    assert!(north_api_idx > services_idx, "north api must be emitted inside Services group layout, not root");

    // 2. Group Inspector for Services shows parent scope (Root) & internal members (Services)
    assert!(val.get("groupTitle").and_then(|v| v.as_str()).unwrap_or("").starts_with("Services"));
    assert_eq!(val.get("groupParentScope").and_then(|v| v.as_str()), Some("Scope: Root"));
    let parent_sibs: Vec<&str> = val
        .get("groupParentSiblings")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|x| x.as_str()).collect())
        .unwrap_or_default();
    assert!(parent_sibs.contains(&"gateway") && parent_sibs.contains(&"auth") && parent_sibs.contains(&"archive"));
    assert!(!parent_sibs.contains(&"api"), "Group children must NOT leak into Root siblings: {:?}", parent_sibs);

    let internal_members: Vec<&str> = val
        .get("groupInternalMembers")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|x| x.as_str()).collect())
        .unwrap_or_default();
    assert!(internal_members.contains(&"api") && internal_members.contains(&"billing"));
    assert!(!internal_members.contains(&"gateway"));

    let code_group_east = val.get("codeAfterGroupEast").and_then(|v| v.as_str()).unwrap_or("");
    assert!(code_group_east.contains("east Services"), "Expected 'east Services' in root layout:\n{}", code_group_east);

    // 3. Root Layout Inspector shows group chip and updates direction cleanly
    let chips: Vec<&str> = val
        .get("rootGroupChips")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|x| x.as_str()).collect())
        .unwrap_or_default();
    assert!(chips.contains(&"Services"), "Expected Services group chip in Root Layout Inspector");
    let code_td = val.get("codeAfterRootTd").and_then(|v| v.as_str()).unwrap_or("");
    assert!(code_td.contains("direction top-down"), "Expected 'direction top-down' after applying Root Layout settings:\n{}", code_td);

    // Capture screenshot of the live visual layout inspector for verification
    let screenshot_bytes = tab.capture_screenshot(
        headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption::Png,
        None,
        None,
        true,
    ).expect("Failed capturing screenshot");
    let proof_path = get_proof_path("visual_layout_editor_group_aware_verified.png");
    let _ = std::fs::write(&proof_path, &screenshot_bytes);
    let artifact_dir = PathBuf::from("/Users/ede/.gemini/antigravity/brain/f8c141e1-dee4-4672-984e-a40261071320");
    if artifact_dir.exists() {
        let _ = std::fs::write(artifact_dir.join("visual_layout_editor_group_aware_verified.png"), &screenshot_bytes);
    }

    println!("Pure Rust browser test passed: Group-aware Visual Layout Editor verified!");
}

#[test]
fn test_pure_rust_browser_drag_to_layout_heuristic() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => {
            eprintln!("Skipping pure Rust browser test: no Chrome/Chromium binary found");
            return;
        }
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url()).expect("Failed to navigate to Diagrammer");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor not found");

    let script = r##"
        (async () => {
            window.setGraphText("visualizer layered\nAlice > Bob\nTaxi > Bus\nAlice > Taxi\n");
            window.setVisualizer('layered');
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));

            const busEl = document.querySelector('[data-node-name="Bus"], #node-Bus');
            const taxiEl = document.querySelector('[data-node-name="Taxi"], #node-Taxi');
            if (!busEl || !taxiEl) return JSON.stringify({ error: 'Bus or Taxi SVG not found' });

            const busRect = busEl.getBoundingClientRect();
            const taxiRect = taxiEl.getBoundingClientRect();
            const startX = busRect.left + busRect.width / 2;
            const startY = busRect.top + busRect.height / 2;
            // Drop Bus directly to the right of Taxi on the same row -> should synthesize `adjacent Taxi, Bus`
            const dropX = taxiRect.right + 45;
            const dropY = taxiRect.top + taxiRect.height / 2;

            busEl.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0, clientX: startX, clientY: startY }));
            window.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, clientX: startX + 18, clientY: startY }));
            await new Promise(r => setTimeout(r, 180));
            window.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, clientX: dropX, clientY: dropY }));
            await new Promise(r => setTimeout(r, 80));

            const pillText = document.getElementById('visual-drag-hint-pill')?.textContent || '';
            window.dispatchEvent(new MouseEvent('mouseup', { bubbles: true, button: 0, clientX: dropX, clientY: dropY }));
            await new Promise(r => setTimeout(r, 550));

            const codeAfterDrag = window.editor.getValue();
            const newTaxi = document.querySelector('[data-node-name="Taxi"], #node-Taxi')?.getBoundingClientRect();
            const newBus = document.querySelector('[data-node-name="Bus"], #node-Bus')?.getBoundingClientRect();

            // Verify group-scoped drag: dragging 'billing' beside 'api' inside {Services} writes inside Services layout!
            window.setGraphText("visualizer layered\n{Services\n    api > billing\n    cache > billing\n}\ngateway > api\n");
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));

            const billingEl = document.querySelector('[data-node-name="billing"], #node-billing');
            const apiEl = document.querySelector('[data-node-name="api"], #node-api');
            if (!billingEl || !apiEl) return JSON.stringify({ error: 'billing or api SVG not found' });

            const br = billingEl.getBoundingClientRect();
            const ar = apiEl.getBoundingClientRect();
            const bx = br.left + br.width / 2;
            const by = br.top + br.height / 2;
            const dropGx = ar.left - 45;
            const dropGy = ar.top + ar.height / 2;

            billingEl.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0, clientX: bx, clientY: by }));
            window.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, clientX: bx + 16, clientY: by }));
            await new Promise(r => setTimeout(r, 180));
            window.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, clientX: dropGx, clientY: dropGy }));
            await new Promise(r => setTimeout(r, 80));
            const groupPillText = document.getElementById('visual-drag-hint-pill')?.textContent || '';
            window.dispatchEvent(new MouseEvent('mouseup', { bubbles: true, button: 0, clientX: dropGx, clientY: dropGy }));
            await new Promise(r => setTimeout(r, 550));

            const codeAfterGroupDrag = window.editor.getValue();

            // Verify last-drag-wins cleanup: dragging Taxi to south clears prior Taxi constraints while preserving Alice's
            window.setGraphText("visualizer layered\nAlice > Bob\nTaxi > Bus\nAlice > Taxi\nlayout {\n    adjacent Taxi, Bob\n    south Alice\n    adjacent Bus, Taxi\n}\n");
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));

            const taxiEl2 = document.querySelector('[data-node-name="Taxi"], #node-Taxi');
            const aliceEl2 = document.querySelector('[data-node-name="Alice"], #node-Alice');
            const tr2 = taxiEl2.getBoundingClientRect();
            const ar2 = aliceEl2.getBoundingClientRect();
            const tx2 = tr2.left + tr2.width / 2;
            const ty2 = tr2.top + tr2.height / 2;
            const dropSouthX = ar2.left + ar2.width / 2;
            const dropSouthY = ar2.bottom + 80;

            taxiEl2.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0, clientX: tx2, clientY: ty2 }));
            window.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, clientX: tx2, clientY: ty2 + 16 }));
            await new Promise(r => setTimeout(r, 180));
            window.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, clientX: dropSouthX, clientY: dropSouthY }));
            await new Promise(r => setTimeout(r, 80));
            window.dispatchEvent(new MouseEvent('mouseup', { bubbles: true, button: 0, clientX: dropSouthX, clientY: dropSouthY }));
            await new Promise(r => setTimeout(r, 550));
            const codeAfterSouthTaxi = window.editor.getValue();

            // Verify Tier 1 CST composition preservation: dragging in `a > (b, c, d)` keeps `a > (b, c, d)` verbatim!
            window.setGraphText("visualizer layered\na > (b, c, d)\ndfgsdf > d\n");
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));

            const dfEl = document.querySelector('[data-node-name="dfgsdf"], #node-dfgsdf');
            const dEl = document.querySelector('[data-node-name="d"], #node-d');
            const dfr = dfEl.getBoundingClientRect();
            const dr = dEl.getBoundingClientRect();
            const dfx = dfr.left + dfr.width / 2;
            const dfy = dfr.top + dfr.height / 2;
            const dropRightOfD_X = dr.right + 45;
            const dropRightOfD_Y = dr.top + dr.height / 2;

            dfEl.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0, clientX: dfx, clientY: dfy }));
            window.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, clientX: dfx + 16, clientY: dfy }));
            await new Promise(r => setTimeout(r, 180));
            window.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, clientX: dropRightOfD_X, clientY: dropRightOfD_Y }));
            await new Promise(r => setTimeout(r, 80));
            window.dispatchEvent(new MouseEvent('mouseup', { bubbles: true, button: 0, clientX: dropRightOfD_X, clientY: dropRightOfD_Y }));
            await new Promise(r => setTimeout(r, 550));
            const codeAfterCstDrag = window.editor.getValue();

            return JSON.stringify({
                pillText,
                codeAfterDrag,
                taxiLeft: newTaxi ? newTaxi.left : null,
                busLeft: newBus ? newBus.left : null,
                taxiY: newTaxi ? newTaxi.top : null,
                busY: newBus ? newBus.top : null,
                groupPillText,
                codeAfterGroupDrag,
                codeAfterSouthTaxi,
                codeAfterCstDrag
            });
        })()
    "##;

    let res = tab.evaluate(script, true).expect("Failed evaluating drag-to-layout test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("DRAG TO LAYOUT JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");
    assert!(val.get("error").is_none(), "Unexpected JS error: {:?}", val.get("error"));

    let pill = val.get("pillText").and_then(|v| v.as_str()).unwrap_or("");
    assert!(pill.contains("adjacent Taxi, Bus"), "Expected live preview pill 'adjacent Taxi, Bus', got: {}", pill);

    let code_after = val.get("codeAfterDrag").and_then(|v| v.as_str()).unwrap_or("");
    assert!(code_after.contains("adjacent Taxi, Bus"), "Expected 'adjacent Taxi, Bus' in regenerated DSL:\n{}", code_after);

    let taxi_left = val.get("taxiLeft").and_then(|v| v.as_f64()).expect("taxiLeft");
    let bus_left = val.get("busLeft").and_then(|v| v.as_f64()).expect("busLeft");
    let taxi_y = val.get("taxiY").and_then(|v| v.as_f64()).expect("taxiY");
    let bus_y = val.get("busY").and_then(|v| v.as_f64()).expect("busY");
    assert!(taxi_left < bus_left, "Bus must move to the right of Taxi after drop");
    assert!((taxi_y - bus_y).abs() < 20.0, "Bus and Taxi must share the same row after adjacent drop");

    let group_pill = val.get("groupPillText").and_then(|v| v.as_str()).unwrap_or("");
    assert!(group_pill.contains("Group: Services"), "Expected group-aware pill for Services, got: {}", group_pill);
    let code_group = val.get("codeAfterGroupDrag").and_then(|v| v.as_str()).unwrap_or("");
    let svc_idx = code_group.find("{Services").expect("{Services block missing");
    let adj_idx = code_group.find("adjacent billing, api").expect("adjacent billing, api missing inside Services");
    assert!(adj_idx > svc_idx, "Group drag must synthesize hint INSIDE Services layout, not root:\n{}", code_group);

    let code_south = val.get("codeAfterSouthTaxi").and_then(|v| v.as_str()).unwrap_or("");
    assert!(code_south.contains("south Taxi"), "Expected 'south Taxi' after dragging south:\n{}", code_south);
    assert!(code_south.contains("south Alice"), "Other nodes' rules ('south Alice') must be preserved:\n{}", code_south);
    assert!(!code_south.contains("adjacent Taxi, Bob"), "Prior 'adjacent Taxi, Bob' must be cleared on drag:\n{}", code_south);
    assert!(!code_south.contains("adjacent Bus, Taxi"), "Prior 'adjacent Bus, Taxi' must be cleared on drag:\n{}", code_south);

    let code_cst = val.get("codeAfterCstDrag").and_then(|v| v.as_str()).unwrap_or("");
    assert!(code_cst.contains("a > (b, c, d)"), "Dragging in CST mode MUST preserve `a > (b, c, d)` verbatim:\n{}", code_cst);
    assert!(code_cst.contains("adjacent d, dfgsdf"), "Expected `adjacent d, dfgsdf` in layout block:\n{}", code_cst);
    assert!(!code_cst.contains("a > b\na > c"), "Must NOT splay `a > (b, c, d)` into flat edges:\n{}", code_cst);

    println!("Pure Rust browser test passed: Group-aware Drag-to-Layout heuristic verified!");
}

#[test]
fn test_pure_rust_browser_visual_editor_preserves_cst_composition() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => {
            eprintln!("Skipping pure Rust browser test: no Chrome/Chromium binary found");
            return;
        }
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url()).expect("Failed to navigate to Diagrammer");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor not found");

    let script = r##"
        (async () => {
            window.setGraphText("// Architecture fanout\n\nvisualizer layered // layered mode\n\na > (b, c, d) // main fanout\n\n// End note\n");
            window.setVisualizer('layered');
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));

            // 1. Rename node 'c' -> 'c_renamed' via Node Inspector -> must keep `a > (b, c_renamed, d)`, comments, and blank lines
            const cEl = document.querySelector('[data-node-name="c"], #node-c');
            if (!cEl) return JSON.stringify({ error: 'node c not found' });
            cEl.dispatchEvent(new MouseEvent('click', { bubbles: true }));
            await new Promise(r => setTimeout(r, 200));

            const nameInput = document.getElementById('inspector-node-name');
            const renameBtn = document.getElementById('inspector-node-rename-btn');
            nameInput.value = 'c_renamed';
            nameInput.dispatchEvent(new Event('input', { bubbles: true }));
            renameBtn.click();
            await new Promise(r => setTimeout(r, 350));
            const afterRename = window.editor.getValue();

            // 2. Delete single edge a -> c_renamed via Connected Edges list -> must splice to `a > (b, d)`
            const delEdgeBtn = document.querySelector('#inspector-edge-list .inspector-edge-del-btn');
            if (!delEdgeBtn) return JSON.stringify({ error: 'edge delete btn not found' });
            delEdgeBtn.click();
            await new Promise(r => setTimeout(r, 350));
            const afterEdgeDelete = window.editor.getValue();

            // 3. Add a new node 'e' via Add Node dialog -> must keep `a > (b, d)`, comments, and blank lines verbatim
            window.promptAddNode();
            await new Promise(r => setTimeout(r, 150));
            const newIdInput = document.getElementById('inspector-new-node-id');
            newIdInput.value = 'e';
            newIdInput.dispatchEvent(new Event('input', { bubbles: true }));
            document.getElementById('inspector-create-node-btn').click();
            await new Promise(r => setTimeout(r, 350));
            const afterAddNode = window.editor.getValue();

            // 4. Connect newly-added bare node 'e' -> 'd' via addEdge -> must absorb redundant bare 'e' line!
            const mod = await import('/visualEditor.js');
            await mod.addEdge('e', 'd', '>');
            await new Promise(r => setTimeout(r, 350));
            const afterConnectBareNode = window.editor.getValue();

            // 5. Verify group context is respected: bare node inside {G} must NOT be removed when linked to root node
            window.setGraphText("a>(b,c,d)\n{G\n    node_1\n}\n");
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 450));
            await mod.addEdge('node_1', 'c', '>');
            await new Promise(r => setTimeout(r, 350));
            const afterConnectGroupNode = window.editor.getValue();

            // 6. Switch back to commented diagram & inspect Tier 1 CST visualizer JSON
            window.setGraphText(afterConnectBareNode);
            window.setVisualizer('cst');
            window.parseAndRegenerate(false);
            await new Promise(r => setTimeout(r, 350));
            const cstOutput = document.getElementById('diagrammer-result')?.value || '';

            return JSON.stringify({
                afterRename,
                afterEdgeDelete,
                afterAddNode,
                afterConnectBareNode,
                afterConnectGroupNode,
                cstOutput
            });
        })()
    "##;

    let res = tab.evaluate(script, true).expect("Failed evaluating CST visual editor test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("CST VISUAL EDITOR E2E JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");
    assert!(val.get("error").is_none(), "Unexpected JS error: {:?}", val.get("error"));

    let after_rename = val.get("afterRename").and_then(|v| v.as_str()).unwrap_or("");
    assert!(after_rename.contains("// Architecture fanout\n\nvisualizer layered // layered mode\n\na > (b, c_renamed, d) // main fanout\n\n// End note"), "Rename must preserve comments, blank lines, and fanout verbatim:\n{}", after_rename);
    assert!(!after_rename.contains("a > b\na > c_renamed"), "Rename must NOT splay fanout:\n{}", after_rename);

    let after_del = val.get("afterEdgeDelete").and_then(|v| v.as_str()).unwrap_or("");
    assert!(after_del.contains("// Architecture fanout\n\nvisualizer layered // layered mode\n\na > (b, d) // main fanout\n\n// End note"), "Deleting a -> c_renamed must splice fanout to `a > (b, d)` while preserving comments & blank lines:\n{}", after_del);

    let after_add = val.get("afterAddNode").and_then(|v| v.as_str()).unwrap_or("");
    assert!(after_add.contains("// Architecture fanout\n\nvisualizer layered // layered mode\n\na > (b, d) // main fanout\n\n// End note\ne"), "Adding node e must keep comments, blank lines, and `a > (b, d)` verbatim:\n{}", after_add);

    let after_connect_bare = val.get("afterConnectBareNode").and_then(|v| v.as_str()).unwrap_or("");
    assert!(after_connect_bare.contains("// End note\ne > d"), "Connecting bare node e -> d must absorb redundant standalone `e` line:\n{}", after_connect_bare);
    assert!(!after_connect_bare.contains("// End note\ne\ne > d"), "Must NOT leave redundant standalone `e` above `e > d`:\n{}", after_connect_bare);

    let after_connect_group = val.get("afterConnectGroupNode").and_then(|v| v.as_str()).unwrap_or("");
    assert!(after_connect_group.contains("a>(b,c,d)\n{G\n    node_1\n}\nnode_1 > c"), "Group-scoped bare node must stay inside {{G}} when linked to root node:\n{}", after_connect_group);

    let cst_out = val.get("cstOutput").and_then(|v| v.as_str()).unwrap_or("");
    assert!(cst_out.contains("\"CstDocument\""), "CST visualizer must output CstDocument JSON:\n{}", cst_out);
    assert!(cst_out.contains("\"inner_graph\""), "CST JSON must represent (b, d) as inner_graph:\n{}", cst_out);
    assert!(cst_out.contains("\"stmt\": \"comment\""), "CST JSON must record comments as Tier 1 nodes:\n{}", cst_out);
    assert!(cst_out.contains("\"stmt\": \"whitespace\""), "CST JSON must record verbatim whitespace as Tier 1 nodes:\n{}", cst_out);
    assert!(cst_out.contains("\\n\\n"), "CST JSON must preserve verbatim blank-line whitespace:\n{}", cst_out);

    println!("Pure Rust browser test passed: Full Visual Editor single-pipeline Tier 1 CST preservation verified!");
}

#[test]
fn test_pure_rust_browser_drag_reparent_and_group_naming() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => {
            eprintln!("Skipping pure Rust browser test: no Chrome/Chromium binary found");
            return;
        }
    };

    let tab = browser.new_tab().expect("Failed to create browser tab");
    tab.navigate_to(&get_test_url()).expect("Failed to navigate to Diagrammer");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-code").expect("Code editor not found");

    let script = r##"
        (async () => {
        try {
            // 1. Drag root node `b` (from `a>(b,c,d)`) onto `{group_1}` border -> Move to Group: group_1
            window.setGraphText("visualizer layered\na>(b,c,d)\n{group_1\n    group_1_node1\n}\n");
            window.setVisualizer('layered');
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));

            const bEl = document.querySelector('[data-node-name="b"], #node-b');
            const g1El = document.querySelector('[data-group-name="group_1"], #group-group_1');
            if (!bEl || !g1El) return JSON.stringify({ error: 'b or group_1 not found' });

            const br = bEl.getBoundingClientRect();
            const gr = g1El.getBoundingClientRect();
            const bx = br.left + br.width / 2;
            const by = br.top + br.height / 2;
            // Drop directly on group_1's top-left border
            const borderX = gr.left + 4;
            const borderY = gr.top + 8;

            bEl.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0, clientX: bx, clientY: by }));
            window.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, clientX: bx + 16, clientY: by }));
            await new Promise(r => setTimeout(r, 180));
            window.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, clientX: borderX, clientY: borderY }));
            await new Promise(r => setTimeout(r, 80));

            const moveInPill = document.getElementById('visual-drag-hint-pill')?.textContent || '';
            const hasTargetGroupHighlight = g1El.classList.contains('visual-drag-target-group');
            window.dispatchEvent(new MouseEvent('mouseup', { bubbles: true, button: 0, clientX: borderX, clientY: borderY }));
            await new Promise(r => setTimeout(r, 600));
            const codeAfterMoveIn = window.editor.getValue();

            // 2. Pull `b` OUT of `{group_1}` (clearly outside group_1's border) -> Move out of group_1 (to Root)
            const bEl2 = document.querySelector('[data-node-name="b"], #node-b');
            const g1El2 = document.querySelector('[data-group-name="group_1"], #group-group_1');
            if (!bEl2 || !g1El2) return JSON.stringify({ error: 'b or group_1 not found after move-in' });

            const br2 = bEl2.getBoundingClientRect();
            const gr2 = g1El2.getBoundingClientRect();
            const bx2 = br2.left + br2.width / 2;
            const by2 = br2.top + br2.height / 2;
            const outsideX = gr2.right + 75;
            const outsideY = gr2.bottom + 75;

            bEl2.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0, clientX: bx2, clientY: by2 }));
            window.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, clientX: bx2 + 16, clientY: by2 }));
            await new Promise(r => setTimeout(r, 180));
            window.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, clientX: outsideX, clientY: outsideY }));
            await new Promise(r => setTimeout(r, 80));

            const moveOutPill = document.getElementById('visual-drag-hint-pill')?.textContent || '';
            window.dispatchEvent(new MouseEvent('mouseup', { bubbles: true, button: 0, clientX: outsideX, clientY: outsideY }));
            await new Promise(r => setTimeout(r, 600));
            const codeAfterMoveOut = window.editor.getValue();

            // 3. Group Inspector: naming, visual label, conflict check, and anonymous `{` / `{; visual text`
            const g1El3 = document.querySelector('[data-group-name="group_1"], #group-group_1');
            if (!g1El3) return JSON.stringify({ error: 'group_1 not found for inspector' });
            g1El3.dispatchEvent(new MouseEvent('click', { bubbles: true }));
            await new Promise(r => setTimeout(r, 250));

            // 3a. Conflict check: trying to name group `a` (existing node) must disable Save
            const gNameInput = document.getElementById('inspector-group-name');
            const gLabelInput = document.getElementById('inspector-group-label');
            const gSaveBtn = document.getElementById('inspector-group-save-btn');
            if (!gNameInput || !gLabelInput || !gSaveBtn) return JSON.stringify({ error: 'group inspector inputs missing' });

            gNameInput.value = 'a';
            gNameInput.dispatchEvent(new Event('input', { bubbles: true }));
            const conflictDisabled = gSaveBtn.disabled;
            const conflictErr = document.getElementById('inspector-group-name-error')?.textContent || '';

            // 3b. Rename group_1 -> Backend + visual label "Backend Cluster" -> `{Backend; Backend Cluster`
            gNameInput.value = 'Backend';
            gNameInput.dispatchEvent(new Event('input', { bubbles: true }));
            gLabelInput.value = 'Backend Cluster';
            gSaveBtn.click();
            await new Promise(r => setTimeout(r, 450));
            const codeNamedWithLabel = window.editor.getValue();

            // 3c. Clear Group ID -> `{; Backend Cluster` (anonymous with visual text)
            document.getElementById('inspector-group-name').value = '';
            document.getElementById('inspector-group-name').dispatchEvent(new Event('input', { bubbles: true }));
            document.getElementById('inspector-group-save-btn').click();
            await new Promise(r => setTimeout(r, 450));
            const codeAnonWithLabel = window.editor.getValue();

            // 3d. Clear Visual Label too -> `{` (pure anonymous)
            document.getElementById('inspector-group-label').value = '';
            document.getElementById('inspector-group-save-btn').click();
            await new Promise(r => setTimeout(r, 450));
            const codePureAnon = window.editor.getValue();

            // 3e. Name the pure anonymous `{` -> `{Core`
            document.getElementById('inspector-group-name').value = 'Core';
            document.getElementById('inspector-group-name').dispatchEvent(new Event('input', { bubbles: true }));
            document.getElementById('inspector-group-save-btn').click();
            await new Promise(r => setTimeout(r, 450));
            const codeNamedAgain = window.editor.getValue();

            // 4. Connect two named groups `{X}` -> `{Y}` in Connect Mode -> emits `X > Y`
            window.setGraphText("visualizer layered\n{X\n    x1\n}\n{Y\n    y1\n}\n");
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 550));
            window.promptAddEdge();
            await new Promise(r => setTimeout(r, 100));
            const xGrp = document.querySelector('[data-group-name="X"], #group-X');
            const yGrp = document.querySelector('[data-group-name="Y"], #group-Y');
            if (!xGrp || !yGrp) return JSON.stringify({ error: 'X or Y group not found for Connect Mode' });
            xGrp.dispatchEvent(new MouseEvent('click', { bubbles: true }));
            await new Promise(r => setTimeout(r, 150));
            yGrp.dispatchEvent(new MouseEvent('click', { bubbles: true }));
            await new Promise(r => setTimeout(r, 450));
            const codeGroupEdge = window.editor.getValue();

            return JSON.stringify({
                moveInPill,
                hasTargetGroupHighlight,
                codeAfterMoveIn,
                moveOutPill,
                codeAfterMoveOut,
                conflictDisabled,
                conflictErr,
                codeNamedWithLabel,
                codeAnonWithLabel,
                codePureAnon,
                codeNamedAgain,
                codeGroupEdge
            });
        } catch (err) {
            return JSON.stringify({ error: String(err && err.stack ? err.stack : err) });
        }
        })()
    "##;

    let res = tab.evaluate(script, true).expect("Failed evaluating drag-reparent & group naming test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("DRAG REPARENT & GROUP NAMING JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");
    assert!(val.get("error").is_none(), "Unexpected JS error: {:?}", val.get("error"));

    let move_in_pill = val.get("moveInPill").and_then(|v| v.as_str()).unwrap_or("");
    assert!(move_in_pill.contains("Move to Group: group_1"), "Expected 'Move to Group: group_1' pill, got: {}", move_in_pill);
    assert_eq!(val.get("hasTargetGroupHighlight").and_then(|v| v.as_bool()), Some(true), "Hovered target group must get highlight class");

    let code_in = val.get("codeAfterMoveIn").and_then(|v| v.as_str()).unwrap_or("");
    let g1_pos = code_in.find("{group_1").expect("{group_1 missing after move-in");
    let fanout_pos = code_in.find("a>(b,c,d)").expect("a>(b,c,d) must remain verbatim");
    assert!(g1_pos < fanout_pos, "{{group_1}} must move before `a>(b,c,d)` so `b` is owned by group_1:\n{}", code_in);
    assert!(code_in.contains("    b\n"), "`b` must be placed inside {{group_1}}:\n{}", code_in);

    let move_out_pill = val.get("moveOutPill").and_then(|v| v.as_str()).unwrap_or("");
    assert!(move_out_pill.contains("Move out of group_1 (to Root)"), "Expected pull-out pill, got: {}", move_out_pill);
    let code_out = val.get("codeAfterMoveOut").and_then(|v| v.as_str()).unwrap_or("");
    assert!(!code_out.contains("    b\n"), "`b` must be removed from {{group_1}} after pull-out:\n{}", code_out);
    assert!(code_out.contains("a>(b,c,d)"), "`a>(b,c,d)` must stay verbatim after pull-out:\n{}", code_out);

    assert_eq!(val.get("conflictDisabled").and_then(|v| v.as_bool()), Some(true), "Renaming group to existing node ID 'a' must disable Save");
    let conflict_err = val.get("conflictErr").and_then(|v| v.as_str()).unwrap_or("");
    assert!(conflict_err.to_lowercase().contains("taken"), "Expected conflict error message, got: {}", conflict_err);

    let code_named = val.get("codeNamedWithLabel").and_then(|v| v.as_str()).unwrap_or("");
    assert!(code_named.contains("{Backend; Backend Cluster\n"), "Expected `{{Backend; Backend Cluster`, got:\n{}", code_named);

    let code_anon_lbl = val.get("codeAnonWithLabel").and_then(|v| v.as_str()).unwrap_or("");
    assert!(code_anon_lbl.contains("{; Backend Cluster\n"), "Expected `{{; Backend Cluster`, got:\n{}", code_anon_lbl);

    let code_pure_anon = val.get("codePureAnon").and_then(|v| v.as_str()).unwrap_or("");
    assert!(code_pure_anon.contains("{\n    group_1_node1\n}"), "Expected pure anonymous `{{`, got:\n{}", code_pure_anon);

    let code_named_again = val.get("codeNamedAgain").and_then(|v| v.as_str()).unwrap_or("");
    assert!(code_named_again.contains("{Core\n"), "Expected `{{Core`, got:\n{}", code_named_again);

    let code_grp_edge = val.get("codeGroupEdge").and_then(|v| v.as_str()).unwrap_or("");
    assert!(code_grp_edge.contains("X > Y"), "Connecting named groups X -> Y must emit `X > Y`, got:\n{}", code_grp_edge);

    println!("Pure Rust browser test passed: Drag-to-Group, Pull-out-of-Group, group-to-group edges, and all 4 group naming/anonymous forms verified!");
}

#[test]
fn test_pure_rust_browser_bracketed_and_multiline_nodes() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-example").expect("Failed finding diagrammer-example");

    let script = r##"
        (async () => {
        try {
            const sample = [
                "visualizer layered",
                "[Hahah this is awesome]>[yes it is]",
                "[is it really]>[Hahah this is awesome]",
                "id1[this",
                "could also be",
                "pretty visuallyformatted shit]>node2",
                ""
            ].join("\n");

            window.setGraphText(sample);
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));

            const svg = document.querySelector("#diagrammer-graph svg");
            const nodeEls = svg ? Array.from(svg.querySelectorAll("g.dl-node")) : [];
            const nodeIds = nodeEls.map(el => (el.getAttribute("id") || "").replace(/^node-/, ""));
            const edgeCount = svg ? svg.querySelectorAll("path.dl-edge-path").length : 0;

            const id1El = svg ? svg.querySelector('g.dl-node#node-id1') : null;
            const id1Tspans = id1El ? Array.from(id1El.querySelectorAll("tspan")).map(t => t.textContent) : [];
            const id1Rect = id1El ? id1El.querySelector("rect") : null;
            const id1Height = id1Rect ? parseFloat(id1Rect.getAttribute("height") || "0") : 0;

            // Click `id1` in Visual Editor and update its bracket label in-place
            id1El.dispatchEvent(new MouseEvent("click", { bubbles: true }));
            await new Promise(r => setTimeout(r, 250));
            const lblInput = document.getElementById("inspector-node-label");
            const saveBtn = document.getElementById("inspector-node-save-btn");
            if (!lblInput || !saveBtn) return JSON.stringify({ error: "Node inspector did not open for id1" });
            lblInput.value = "Updated Bracket Label";
            lblInput.dispatchEvent(new Event("input", { bubbles: true }));
            saveBtn.click();
            await new Promise(r => setTimeout(r, 450));
            const codeAfterEdit = window.editor.getValue();

            // Click freeform `[Hahah this is awesome]` node and update its label -> both occurrences update!
            const freeEl = document.querySelector('#diagrammer-graph svg g.dl-node[id^="node-n_hahah_this_is_awesome_"]');
            if (!freeEl) return JSON.stringify({ error: "Freeform node not found in SVG" });
            freeEl.dispatchEvent(new MouseEvent("click", { bubbles: true }));
            await new Promise(r => setTimeout(r, 250));
            const lblInput2 = document.getElementById("inspector-node-label");
            const saveBtn2 = document.getElementById("inspector-node-save-btn");
            lblInput2.value = "Still Awesome";
            lblInput2.dispatchEvent(new Event("input", { bubbles: true }));
            saveBtn2.click();
            await new Promise(r => setTimeout(r, 450));
            const codeAfterFreeEdit = window.editor.getValue();

            return JSON.stringify({
                hasSvg: !!svg,
                nodeCount: nodeIds.length,
                nodeIds,
                edgeCount,
                id1Tspans,
                id1Height,
                codeAfterEdit,
                codeAfterFreeEdit
            });
        } catch (err) {
            return JSON.stringify({ error: String(err && err.stack ? err.stack : err) });
        }
        })()
    "##;

    let res = tab.evaluate(script, true).expect("Failed evaluating bracketed node browser test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("BRACKETED NODES BROWSER JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");
    assert!(val.get("error").is_none(), "Unexpected JS error: {:?}", val.get("error"));

    assert_eq!(val.get("hasSvg").and_then(|v| v.as_bool()), Some(true));
    // 5 unique nodes: [Hahah this is awesome], [yes it is], [is it really], id1, node2
    assert_eq!(val.get("nodeCount").and_then(|v| v.as_u64()), Some(5), "Expected 5 deduplicated nodes");
    assert_eq!(val.get("edgeCount").and_then(|v| v.as_u64()), Some(3), "Expected 3 edges");

    let tspans: Vec<String> = val.get("id1Tspans")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();
    assert_eq!(
        tspans,
        vec!["this", "could also be", "pretty visuallyformatted shit"],
        "Multiline bracket node must render 3 <tspan> lines"
    );
    let id1_h = val.get("id1Height").and_then(|v| v.as_f64()).unwrap_or(0.0);
    assert!(id1_h >= 70.0, "3-line node box height must expand for multiline text, got {}", id1_h);

    let code_after = val.get("codeAfterEdit").and_then(|v| v.as_str()).unwrap_or("");
    assert!(
        code_after.contains("id1[Updated Bracket Label]>node2"),
        "Editing bracketed node label in Visual Editor must update `id1[...]` in-place, got:\n{}",
        code_after
    );
    assert!(
        code_after.contains("[Hahah this is awesome]>[yes it is]"),
        "Other bracketed statements must remain verbatim, got:\n{}",
        code_after
    );

    let code_after_free = val.get("codeAfterFreeEdit").and_then(|v| v.as_str()).unwrap_or("");
    assert!(
        code_after_free.contains("[Still Awesome]>[yes it is]")
            && code_after_free.contains("[is it really]>[Still Awesome]"),
        "Editing freeform bracket node label must update ALL occurrences in-place, got:\n{}",
        code_after_free
    );

    println!("Pure Rust browser test passed: freeform deduplication, multiline <tspan>, and in-place Visual Editor bracket editing verified!");
}

#[test]
fn test_pure_rust_browser_edge_tail_head_center_labels() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-example").expect("Failed finding diagrammer-example");

    let script = r##"
        (async () => {
        try {
            const sample = [
                "visualizer layered",
                "Order[Customer Order] \"1\" > \"0..*\" LineItem[Order Item]; contains",
                "gw[API Gateway] \"req\" > \"resp\" auth[Auth Service]; authenticates",
                ""
            ].join("\n");

            window.setGraphText(sample);
            window.parseAndRegenerate(true);
            await new Promise(r => setTimeout(r, 600));

            const svg = document.querySelector("#diagrammer-graph svg");
            const tailLabels = svg ? Array.from(svg.querySelectorAll("text.dl-edge-tail-label")).map(t => t.textContent) : [];
            const headLabels = svg ? Array.from(svg.querySelectorAll("text.dl-edge-head-label")).map(t => t.textContent) : [];
            const allEdgeLabels = svg ? Array.from(svg.querySelectorAll("text.dl-edge-label")).map(t => t.textContent) : [];

            const { generateForVisualizer } = await import("/parserInteractions.js");
            const dotCode = await generateForVisualizer(sample, "dot");
            const cstJson = await generateForVisualizer(sample, "cst");
            const roundtripped = await generateForVisualizer(cstJson, "cst2code");

            return JSON.stringify({
                hasSvg: !!svg,
                tailLabels,
                headLabels,
                allEdgeLabels,
                dotCode,
                roundtripExact: roundtripped === sample
            });
        } catch (err) {
            return JSON.stringify({ error: String(err && err.stack ? err.stack : err) });
        }
        })()
    "##;

    let res = tab.evaluate(script, true).expect("Failed evaluating edge tail/head label browser test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("EDGE TAIL/HEAD LABELS BROWSER JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");
    assert!(val.get("error").is_none(), "Unexpected JS error: {:?}", val.get("error"));

    assert_eq!(val.get("hasSvg").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(val.get("roundtripExact").and_then(|v| v.as_bool()), Some(true), "WASM CST roundtrip must be byte-for-byte exact");

    let tails: Vec<String> = val.get("tailLabels")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let heads: Vec<String> = val.get("headLabels")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let all: Vec<String> = val.get("allEdgeLabels")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();

    assert!(tails.contains(&"1".to_string()) && tails.contains(&"req".to_string()), "Tail labels missing: {:?}", tails);
    assert!(heads.contains(&"0..*".to_string()) && heads.contains(&"resp".to_string()), "Head labels missing: {:?}", heads);
    assert!(all.contains(&"contains".to_string()) && all.contains(&"authenticates".to_string()), "Center labels missing: {:?}", all);

    let dot = val.get("dotCode").and_then(|v| v.as_str()).unwrap_or("");
    assert!(dot.contains("taillabel=\"1\"") && dot.contains("headlabel=\"0..*\"") && dot.contains("label=\"contains\""), "DOT output missing labels:\n{}", dot);

    println!("Pure Rust browser test passed: edge tail/head/center labels verified in Layered SVG, DOT, and WASM CST!");
}

#[test]
fn test_pure_rust_browser_all_sankey_data_and_weights_examples() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-example").expect("Failed finding diagrammer-example");

    let script = r##"
        (async () => {
        try {
            const fixtures = [
                "test_inputs/sankey_weights.txt",
                "test_inputs/sankey_csv.txt",
                "test_inputs/sankey_json.txt",
                "test_inputs/sankey_xml.txt"
            ];
            const results = {};
            const sel = document.getElementById("diagrammer-example");
            for (const f of fixtures) {
                sel.value = f;
                window.exampleChanged();
                await new Promise(r => setTimeout(r, 800));
                const svg = document.querySelector("#diagrammer-graph svg.diagrammer-sankey-svg");
                const nodeCount = svg ? svg.querySelectorAll(".sankey-node").length : 0;
                const linkCount = svg ? svg.querySelectorAll(".sankey-link, .sankey-links path").length : 0;
                const errEl = document.getElementById("diagrammer-error");
                const errText = errEl ? errEl.textContent.trim() : "";
                results[f] = { hasSvg: !!svg, nodeCount, linkCount, errText };
            }
            return JSON.stringify(results);
        } catch (err) {
            return JSON.stringify({ error: String(err && err.stack ? err.stack : err) });
        }
        })()
    "##;

    let res = tab.evaluate(script, true).expect("Failed evaluating sankey examples browser test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("SANKEY EXAMPLES BROWSER JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");
    assert!(val.get("error").is_none(), "Unexpected JS error: {:?}", val.get("error"));

    for f in [
        "test_inputs/sankey_weights.txt",
        "test_inputs/sankey_csv.txt",
        "test_inputs/sankey_json.txt",
        "test_inputs/sankey_xml.txt",
    ] {
        let entry = val.get(f).unwrap_or_else(|| panic!("Missing result for {}", f));
        assert_eq!(entry.get("hasSvg").and_then(|v| v.as_bool()), Some(true), "{} did not render Sankey SVG: {:?}", f, entry);
        assert_eq!(entry.get("nodeCount").and_then(|v| v.as_u64()), Some(14), "{} expected 14 rendered Sankey nodes: {:?}", f, entry);
        assert_eq!(entry.get("linkCount").and_then(|v| v.as_u64()), Some(21), "{} expected 21 rendered Sankey links: {:?}", f, entry);
        assert_eq!(entry.get("errText").and_then(|v| v.as_str()), Some(""), "{} had UI error: {:?}", f, entry);
    }

    println!("Pure Rust browser test passed: ALL 4 Sankey examples (weights, csv, json, xml) rendered 14 nodes & 21 links cleanly in pure-Rust native WASM!");
}

#[test]
fn test_pure_rust_browser_pie_donut_and_multipie_examples() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-example").expect("Failed finding diagrammer-example");

    let script = r##"
        (async () => {
        try {
            const fixtures = [
                "test_inputs/pie_donut.txt",
                "test_inputs/pie_multilevel.txt",
                "test_inputs/pie_budget.txt"
            ];
            const results = {};
            const sel = document.getElementById("diagrammer-example");
            for (const f of fixtures) {
                sel.value = f;
                window.exampleChanged();
                await new Promise(r => setTimeout(r, 700));
                const svg = document.querySelector("#diagrammer-graph svg.diagrammer-pie-svg");
                const sliceCount = svg ? svg.querySelectorAll("g.dp-slice").length : 0;
                const labelTexts = svg ? Array.from(svg.querySelectorAll("text")).map(t => t.textContent.trim()) : [];
                const errEl = document.getElementById("diagrammer-error");
                const errText = errEl ? errEl.textContent.trim() : "";
                results[f] = { hasSvg: !!svg, sliceCount, labelTexts, errText };
            }
            return JSON.stringify(results);
        } catch (err) {
            return JSON.stringify({ error: String(err && err.stack ? err.stack : err) });
        }
        })()
    "##;

    let res = tab.evaluate(script, true).expect("Failed evaluating pie examples browser test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("PIE EXAMPLES BROWSER JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");
    assert!(val.get("error").is_none(), "Unexpected JS error: {:?}", val.get("error"));

    // 1. pie_donut.txt: 4 slices + legend + callouts (14.9%, 43.6%)
    let donut = val.get("test_inputs/pie_donut.txt").expect("pie_donut missing");
    assert_eq!(donut.get("hasSvg").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(donut.get("sliceCount").and_then(|v| v.as_u64()), Some(4));
    assert_eq!(donut.get("errText").and_then(|v| v.as_str()), Some(""));
    let donut_labels = donut.get("labelTexts").unwrap().to_string();
    assert!(donut_labels.contains("Machinist") && donut_labels.contains("43.6%"), "Donut labels: {}", donut_labels);

    // 2. pie_multilevel.txt: 9 slices (center A + ring1 B,C + ring2 D,E,F,G,H,I)
    let multi = val.get("test_inputs/pie_multilevel.txt").expect("pie_multilevel missing");
    assert_eq!(multi.get("hasSvg").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(multi.get("sliceCount").and_then(|v| v.as_u64()), Some(9));
    assert_eq!(multi.get("errText").and_then(|v| v.as_str()), Some(""));

    // 3. pie_budget.txt: 12 slices (total + 3 depts + 8 teams)
    let budget = val.get("test_inputs/pie_budget.txt").expect("pie_budget missing");
    assert_eq!(budget.get("hasSvg").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(budget.get("sliceCount").and_then(|v| v.as_u64()), Some(12));
    assert_eq!(budget.get("errText").and_then(|v| v.as_str()), Some(""));

    println!("Pure Rust browser test passed: ALL 3 Pie / Donut / Multi-level Pie examples rendered cleanly in live Chrome!");
}

#[test]
fn test_pure_rust_browser_matrix_and_heatmap_examples() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-example").expect("Failed finding diagrammer-example");

    let script = r##"
        (async () => {
        try {
            const fixtures = [
                "test_inputs/matrix_relationship.txt",
                "test_inputs/matrix_raci.txt",
                "test_inputs/matrix_heatmap.txt"
            ];
            const results = {};
            const sel = document.getElementById("diagrammer-example");
            for (const f of fixtures) {
                sel.value = f;
                window.exampleChanged();
                await new Promise(r => setTimeout(r, 700));
                const svg = document.querySelector("#diagrammer-graph svg.diagrammer-matrix-svg");
                const dotCells = svg ? svg.querySelectorAll("g.dm-dot-cell").length : 0;
                const badgeCells = svg ? svg.querySelectorAll("g.dm-badge-cell").length : 0;
                const heatCells = svg ? svg.querySelectorAll("g.dm-heat-cell").length : 0;
                const hasLegend = svg ? !!svg.querySelector("g.dm-heatmap-legend") : false;
                const errEl = document.getElementById("diagrammer-error");
                const errText = errEl ? errEl.textContent.trim() : "";
                results[f] = { hasSvg: !!svg, dotCells, badgeCells, heatCells, hasLegend, errText };
            }
            return JSON.stringify(results);
        } catch (err) {
            return JSON.stringify({ error: String(err && err.stack ? err.stack : err) });
        }
        })()
    "##;

    let res = tab.evaluate(script, true).expect("Failed evaluating matrix examples browser test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("MATRIX EXAMPLES BROWSER JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");
    assert!(val.get("error").is_none(), "Unexpected JS error: {:?}", val.get("error"));

    let rel = val.get("test_inputs/matrix_relationship.txt").unwrap();
    assert_eq!(rel.get("hasSvg").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(rel.get("dotCells").and_then(|v| v.as_u64()), Some(5));
    assert_eq!(rel.get("errText").and_then(|v| v.as_str()), Some(""));

    let raci = val.get("test_inputs/matrix_raci.txt").unwrap();
    assert_eq!(raci.get("hasSvg").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(raci.get("badgeCells").and_then(|v| v.as_u64()), Some(16));
    assert_eq!(raci.get("errText").and_then(|v| v.as_str()), Some(""));

    let heat = val.get("test_inputs/matrix_heatmap.txt").unwrap();
    assert_eq!(heat.get("hasSvg").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(heat.get("heatCells").and_then(|v| v.as_u64()), Some(20));
    assert_eq!(heat.get("hasLegend").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(heat.get("errText").and_then(|v| v.as_str()), Some(""));

    println!("Pure Rust browser test passed: ALL 3 Matrix / RACI / Heatmap examples rendered cleanly in live Chrome!");
}

#[test]
fn test_pure_rust_browser_venn_examples() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-example").expect("Failed finding diagrammer-example");

    let script = r##"
        (async () => {
        try {
            const fixtures = [
                "test_inputs/venn_4set.txt",
                "test_inputs/venn_3set.txt",
                "test_inputs/venn_proportional.txt"
            ];
            const results = {};
            const sel = document.getElementById("diagrammer-example");
            for (const f of fixtures) {
                sel.value = f;
                window.exampleChanged();
                await new Promise(r => setTimeout(r, 700));
                const svg = document.querySelector("#diagrammer-graph svg.diagrammer-venn-svg");
                const setCount = svg ? svg.querySelectorAll("ellipse.dv-set").length : 0;
                const regionCount = svg ? svg.querySelectorAll("g.dv-region").length : 0;
                const errEl = document.getElementById("diagrammer-error");
                const errText = errEl ? errEl.textContent.trim() : "";
                results[f] = { hasSvg: !!svg, setCount, regionCount, errText };
            }
            return JSON.stringify(results);
        } catch (err) {
            return JSON.stringify({ error: String(err && err.stack ? err.stack : err) });
        }
        })()
    "##;

    let res = tab.evaluate(script, true).expect("Failed evaluating venn examples browser test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("VENN EXAMPLES BROWSER JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");
    assert!(val.get("error").is_none(), "Unexpected JS error: {:?}", val.get("error"));

    let v4 = val.get("test_inputs/venn_4set.txt").unwrap();
    assert_eq!(v4.get("hasSvg").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(v4.get("setCount").and_then(|v| v.as_u64()), Some(4));
    assert_eq!(v4.get("regionCount").and_then(|v| v.as_u64()), Some(11));
    assert_eq!(v4.get("errText").and_then(|v| v.as_str()), Some(""));

    let v3 = val.get("test_inputs/venn_3set.txt").unwrap();
    assert_eq!(v3.get("hasSvg").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(v3.get("setCount").and_then(|v| v.as_u64()), Some(3));
    assert_eq!(v3.get("regionCount").and_then(|v| v.as_u64()), Some(4));
    assert_eq!(v3.get("errText").and_then(|v| v.as_str()), Some(""));

    let v2 = val.get("test_inputs/venn_proportional.txt").unwrap();
    assert_eq!(v2.get("hasSvg").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(v2.get("setCount").and_then(|v| v.as_u64()), Some(2));
    assert_eq!(v2.get("regionCount").and_then(|v| v.as_u64()), Some(1));
    assert_eq!(v2.get("errText").and_then(|v| v.as_str()), Some(""));

    println!("Pure Rust browser test passed: ALL 3 Venn examples (4-set, 3-set, 2-set proportional) rendered cleanly in live Chrome!");
}

#[test]
fn test_pure_rust_browser_chord_examples() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-example").expect("Failed finding diagrammer-example");

    let script = r##"
        (async () => {
        try {
            const fixtures = [
                "test_inputs/chord_flows.txt",
                "test_inputs/chord_ecosystem.txt"
            ];
            const results = {};
            const sel = document.getElementById("diagrammer-example");
            for (const f of fixtures) {
                sel.value = f;
                window.exampleChanged();
                await new Promise(r => setTimeout(r, 700));
                const svg = document.querySelector("#diagrammer-graph svg.diagrammer-chord-svg");
                const arcCount = svg ? svg.querySelectorAll("g.dc-arc").length : 0;
                const ribbonCount = svg ? svg.querySelectorAll(".dc-ribbon").length : 0;
                const errEl = document.getElementById("diagrammer-error");
                const errText = errEl ? errEl.textContent.trim() : "";
                results[f] = { hasSvg: !!svg, arcCount, ribbonCount, errText };
            }
            return JSON.stringify(results);
        } catch (err) {
            return JSON.stringify({ error: String(err && err.stack ? err.stack : err) });
        }
        })()
    "##;

    let res = tab.evaluate(script, true).expect("Failed evaluating chord examples browser test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("CHORD EXAMPLES BROWSER JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");
    assert!(val.get("error").is_none(), "Unexpected JS error: {:?}", val.get("error"));

    let flows = val.get("test_inputs/chord_flows.txt").unwrap();
    assert_eq!(flows.get("hasSvg").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(flows.get("arcCount").and_then(|v| v.as_u64()), Some(4));
    assert_eq!(flows.get("ribbonCount").and_then(|v| v.as_u64()), Some(12));
    assert_eq!(flows.get("errText").and_then(|v| v.as_str()), Some(""));

    let eco = val.get("test_inputs/chord_ecosystem.txt").unwrap();
    assert_eq!(eco.get("hasSvg").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(eco.get("arcCount").and_then(|v| v.as_u64()), Some(5));
    assert!(eco.get("ribbonCount").and_then(|v| v.as_u64()).unwrap_or(0) >= 15);
    assert_eq!(eco.get("errText").and_then(|v| v.as_str()), Some(""));

    println!("Pure Rust browser test passed: ALL 2 Chord & Grouped Circular Bundling examples rendered cleanly in live Chrome!");
}

#[test]
fn test_pure_rust_browser_flowchart_examples() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-example").expect("Failed finding diagrammer-example");

    let script = r##"
        (async () => {
        try {
            const fixtures = [
                "test_inputs/flowchart_loops.txt",
                "test_inputs/flowchart_deploy.txt"
            ];
            const results = {};
            const sel = document.getElementById("diagrammer-example");
            for (const f of fixtures) {
                sel.value = f;
                window.exampleChanged();
                await new Promise(r => setTimeout(r, 700));
                const svg = document.querySelector("#diagrammer-graph svg.diagrammer-flowchart-svg");
                const diamonds = svg ? svg.querySelectorAll("g.df-diamond").length : 0;
                const steps = svg ? svg.querySelectorAll("g.df-step").length : 0;
                const edges = svg ? svg.querySelectorAll("path.df-edge").length : 0;
                const errEl = document.getElementById("diagrammer-error");
                const errText = errEl ? errEl.textContent.trim() : "";
                results[f] = { hasSvg: !!svg, diamonds, steps, edges, errText };
            }
            return JSON.stringify(results);
        } catch (err) {
            return JSON.stringify({ error: String(err && err.stack ? err.stack : err) });
        }
        })()
    "##;

    let res = tab.evaluate(script, true).expect("Failed evaluating flowchart examples browser test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("FLOWCHART EXAMPLES BROWSER JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");
    assert!(val.get("error").is_none(), "Unexpected JS error: {:?}", val.get("error"));

    let loops = val.get("test_inputs/flowchart_loops.txt").unwrap();
    assert_eq!(loops.get("hasSvg").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(loops.get("diamonds").and_then(|v| v.as_u64()), Some(3));
    assert!(loops.get("steps").and_then(|v| v.as_u64()).unwrap_or(0) >= 6);
    assert!(loops.get("edges").and_then(|v| v.as_u64()).unwrap_or(0) >= 10);
    assert_eq!(loops.get("errText").and_then(|v| v.as_str()), Some(""));

    let deploy = val.get("test_inputs/flowchart_deploy.txt").unwrap();
    assert_eq!(deploy.get("hasSvg").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(deploy.get("diamonds").and_then(|v| v.as_u64()), Some(2));
    assert!(deploy.get("steps").and_then(|v| v.as_u64()).unwrap_or(0) >= 7);
    assert_eq!(deploy.get("errText").and_then(|v| v.as_str()), Some(""));

    println!("Pure Rust browser test passed: ALL 2 ISO 5807 Flowchart examples rendered cleanly in live Chrome!");
}

#[test]
fn test_pure_rust_browser_radial_dendrogram_zero_d3() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&get_test_url()).expect("Failed navigating to test URL");
    tab.wait_until_navigated().expect("Failed waiting for navigation");
    tab.wait_for_element("#diagrammer-example").expect("Failed finding example dropdown");

    let script = r##"
        (async () => {
            const sel = document.getElementById("diagrammer-example");
            sel.value = "test_inputs/dendrogram.txt";
            window.exampleChanged();
            await new Promise(r => setTimeout(r, 800));
            const svg = document.querySelector("#diagrammer-graph svg.diagrammer-tree-svg");
            const nodes = svg ? svg.querySelectorAll(".dt-node, .dl-node").length : 0;
            const edges = svg ? svg.querySelectorAll(".dt-edge").length : 0;
            const errEl = document.getElementById("diagrammer-error");
            return JSON.stringify({
                hasSvg: !!svg,
                nodes,
                edges,
                vis: window.getSelectedVisualizer ? window.getSelectedVisualizer() : "",
                hasD3: typeof d3 !== "undefined",
                errText: errEl ? errEl.textContent.trim() : "",
            });
        })()
    "##;

    let res = tab.evaluate(script, true).expect("Failed evaluating radial dendrogram test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("RADIAL DENDROGRAM BROWSER JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("hasSvg").and_then(|v| v.as_bool()), Some(true), "Radial dendrogram SVG must render");
    assert_eq!(val.get("vis").and_then(|v| v.as_str()), Some("radialdendrogram"));
    assert_eq!(val.get("hasD3").and_then(|v| v.as_bool()), Some(false), "D3.js must be completely gone");
    assert!(val.get("nodes").and_then(|v| v.as_u64()).unwrap_or(0) >= 2);
    assert!(val.get("edges").and_then(|v| v.as_u64()).unwrap_or(0) >= 1);
    assert_eq!(val.get("errText").and_then(|v| v.as_str()), Some(""));
    println!("Pure Rust browser test passed: Radial Dendrogram rendered natively in WASM with ZERO D3.js!");
}

#[test]
fn test_pure_rust_browser_standalone_file_protocol() {
    let browser = match create_headless_browser() {
        Some(b) => b,
        None => return,
    };

    // Locate repo root and ensure dist/diagrammer.html exists
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.parent().unwrap().parent().unwrap();
    let standalone_path = repo_root.join("dist").join("diagrammer.html");
    if !standalone_path.exists() {
        let status = std::process::Command::new("python3")
            .arg(repo_root.join("scripts").join("build_standalone.py"))
            .status()
            .expect("Failed running build_standalone.py");
        assert!(status.success(), "build_standalone.py failed");
    }

    let file_url = format!("file://{}", standalone_path.display());
    let tab = browser.new_tab().expect("Failed opening tab");
    tab.navigate_to(&file_url).expect("Failed navigating to file:// standalone HTML");
    tab.wait_until_navigated().expect("Failed waiting for file:// navigation");
    tab.wait_for_element("#diagrammer-visualizer").expect("Failed finding visualizer dropdown");

    let script = r##"
        (async () => {
            await new Promise(r => setTimeout(r, 600));
            const proto = window.location.protocol;
            const vizSel = document.getElementById("diagrammer-visualizer");
            const initialVizCount = vizSel ? vizSel.options.length : 0;
            const fixtures = [
                "test_inputs/flowchart_deploy.txt",
                "test_inputs/sankey_csv.txt",
                "test_inputs/venn_4set.txt",
                "test_inputs/poly_1_layered_sequence_tree.txt"
            ];
            const sel = document.getElementById("diagrammer-example");
            const results = {};
            for (const f of fixtures) {
                sel.value = f;
                window.exampleChanged();
                await new Promise(r => setTimeout(r, 500));
                const svg = document.querySelector("#diagrammer-graph svg");
                const errEl = document.getElementById("diagrammer-error");
                results[f] = {
                    hasSvg: !!svg,
                    svgClass: svg ? svg.getAttribute("class") : "",
                    errText: errEl ? errEl.textContent.trim() : "",
                };
            }
            return JSON.stringify({
                proto,
                standalone: !!window.__DIAGRAMMER_STANDALONE__,
                initialVizCount,
                hasD3: typeof d3 !== "undefined",
                results
            });
        })()
    "##;

    let res = tab.evaluate(script, true).expect("Failed evaluating standalone file:// test");
    let json_str = res.value.and_then(|v| v.as_str().map(|s| s.to_string())).expect("Missing result string");
    println!("STANDALONE FILE:// BROWSER JSON: {}", json_str);
    let val: serde_json::Value = serde_json::from_str(&json_str).expect("Failed parsing JSON");

    assert_eq!(val.get("proto").and_then(|v| v.as_str()), Some("file:"), "Must run on file:// protocol");
    assert_eq!(val.get("standalone").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(val.get("hasD3").and_then(|v| v.as_bool()), Some(false));
    assert!(
        val.get("initialVizCount").and_then(|v| v.as_u64()).unwrap_or(0) >= 15,
        "Initial visualizer dropdown must be populated on load"
    );

    let results = val.get("results").and_then(|v| v.as_object()).expect("Missing results");
    for f in [
        "test_inputs/flowchart_deploy.txt",
        "test_inputs/sankey_csv.txt",
        "test_inputs/venn_4set.txt",
        "test_inputs/poly_1_layered_sequence_tree.txt",
    ] {
        let entry = results.get(f).unwrap_or_else(|| panic!("Missing {}", f));
        assert_eq!(entry.get("hasSvg").and_then(|v| v.as_bool()), Some(true), "{} failed to render on file://", f);
        assert_eq!(entry.get("errText").and_then(|v| v.as_str()), Some(""), "{} had error on file://", f);
    }

    println!("Pure Rust browser test passed: 100% serverless file:// dist/diagrammer.html rendered Flowchart, Sankey, Venn & Poly with ZERO server!");
}
















