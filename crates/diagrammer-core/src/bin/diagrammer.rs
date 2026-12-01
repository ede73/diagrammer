use diagrammer_core::builder::AstBuilder;
use diagrammer_core::generators::make_generator;
use std::env;
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{self, Command, Stdio};

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() > 1 && args[1] == "serve" {
        let port: u16 = if args.len() > 2 {
            args[2].parse().unwrap_or(8000)
        } else {
            8000
        };
        let host: &str = if args.len() > 3 {
            &args[3]
        } else {
            "0.0.0.0"
        };
        run_server(port, host);
        return;
    }

    let mut input_file: Option<String> = None;
    let mut requested_generator: Option<String> = None;
    let mut output_file: Option<String> = None;
    let mut output_format: Option<String> = None;
    let mut visualize: bool = false;

    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];
        if arg == "-" {
            // explicit stdin marker
        } else if arg == "-o" || arg == "--output" {
            i += 1;
            if i < args.len() {
                output_file = Some(args[i].clone());
                visualize = true;
            }
        } else if arg.starts_with("-o") {
            output_file = Some(arg[2..].to_string());
            visualize = true;
        } else if arg == "-T" || arg == "--format" {
            i += 1;
            if i < args.len() {
                output_format = Some(args[i].clone());
                visualize = true;
            }
        } else if arg.starts_with("-T") {
            output_format = Some(arg[2..].to_string());
            visualize = true;
        } else if arg == "-V" || arg == "--visualize" {
            visualize = true;
        } else if requested_generator.is_none() && (make_generator(arg).is_some() || arg.eq_ignore_ascii_case("ast")) {
            requested_generator = Some(arg.clone());
        } else if Path::new(arg).exists() && input_file.is_none() {
            input_file = Some(arg.clone());
        } else if requested_generator.is_none() {
            requested_generator = Some(arg.clone());
        }
        i += 1;
    }

    let input = if let Some(ref path) = input_file {
        match fs::read_to_string(path) {
            Ok(content) => content,
            Err(e) => {
                eprintln!("Failed to read input file '{}': {}", path, e);
                process::exit(1);
            }
        }
    } else {
        let mut buf = String::new();
        if let Err(e) = io::stdin().read_to_string(&mut buf) {
            eprintln!("Failed to read from stdin: {}", e);
            process::exit(1);
        }
        buf
    };

    let trimmed = input.trim_start();
    let is_cst_json = trimmed.starts_with('{')
        && trimmed.contains("\"__PSEUDOTYPE\"")
        && trimmed.contains("\"CstDocument\"");
    let is_desugared_json = trimmed.starts_with('{')
        && trimmed.contains("\"__PSEUDOTYPE\"")
        && trimmed.contains("\"GraphCanvas\"");

    if matches!(
        requested_generator.as_deref(),
        Some("cst") | Some("cst2code")
    ) {
        let doc_res = if is_cst_json {
            serde_json::from_str::<diagrammer_core::cst::CstDocument>(&input)
                .map_err(|e| format!("Failed to parse CST JSON: {}", e))
        } else {
            diagrammer_core::cst::CstDocument::parse(&input)
        };
        match doc_res {
            Ok(doc) => {
                if requested_generator.as_deref() == Some("cst") {
                    match serde_json::to_string_pretty(&doc) {
                        Ok(json) => println!("{}", json),
                        Err(e) => {
                            eprintln!("Serialization error: {}", e);
                            process::exit(2);
                        }
                    }
                } else {
                    print!("{}", doc.to_diagrammer());
                }
                return;
            }
            Err(e) => {
                eprintln!("Parse error: {}", e);
                process::exit(3);
            }
        }
    }

    let canvas_res = if is_desugared_json {
        serde_json::from_str::<diagrammer_core::ast::GraphCanvas>(&input)
            .map_err(|e| format!("Failed to parse Desugared CST JSON: {}", e))
    } else if is_cst_json {
        let base_dir = input_file
            .as_ref()
            .and_then(|p| Path::new(p).parent().map(|d| d.to_path_buf()));
        serde_json::from_str::<diagrammer_core::cst::CstDocument>(&input)
            .map_err(|e| format!("Failed to parse CST JSON: {}", e))
            .and_then(|doc| doc.desugar_to_canvas_with_files(base_dir, None))
    } else {
        let mut builder = AstBuilder::new();
        if let Some(ref path) = input_file {
            if let Some(parent) = Path::new(path).parent() {
                builder = builder.with_base_dir(parent);
            }
        }
        builder.build(&input)
    };

    match canvas_res {
        Ok(canvas) => {
            let effective_gen = requested_generator
                .as_deref()
                .or(canvas.visualizer.as_deref())
                .unwrap_or("dot");

            if effective_gen == "ast" || effective_gen == "desugared_cst" {
                match serde_json::to_string_pretty(&canvas) {
                    Ok(json) => println!("{}", json),
                    Err(e) => {
                        eprintln!("Serialization error: {}", e);
                        process::exit(2);
                    }
                }
                return;
            }

            let generator = match make_generator(effective_gen) {
                Some(g) => g,
                None => {
                    eprintln!("Unknown generator '{}'", effective_gen);
                    process::exit(4);
                }
            };

            let generated_text = generator.generate(&canvas);

            if visualize {
                let inferred_format = if let Some(ref f) = output_format {
                    f.clone()
                } else if let Some(ref path) = output_file {
                    if path.ends_with(".svg") {
                        "svg".to_string()
                    } else if path.ends_with(".pdf") {
                        "pdf".to_string()
                    } else {
                        "png".to_string()
                    }
                } else {
                    "png".to_string()
                };
                if let Err(e) = render_visualizer(effective_gen, &generated_text, &inferred_format, output_file.as_deref()) {
                    eprintln!("{}", e);
                    process::exit(1);
                }
            } else {
                print!("{}", generated_text);
            }
        }
        Err(e) => {
            eprintln!("Parse error: {}", e);
            process::exit(3);
        }
    }
}

fn render_visualizer(visualizer: &str, code: &str, format: &str, output_path: Option<&str>) -> Result<Vec<u8>, String> {
    if matches!(
        visualizer,
        "native_sequence"
            | "sequence"
            | "layered"
            | "dag"
            | "state"
            | "statechart"
            | "fsm"
            | "tree"
            | "radial"
            | "native_tree"
            | "fan"
            | "grid"
            | "block"
            | "network_bus"
            | "force"
            | "organic"
            | "physics"
    ) {
        let is_png = format.eq_ignore_ascii_case("png");

        if is_png {
            // Attempt conversion via rsvg-convert if available
            let rsvg_bin = if Path::new("/opt/homebrew/bin/rsvg-convert").exists() {
                "/opt/homebrew/bin/rsvg-convert"
            } else if Path::new("/usr/local/bin/rsvg-convert").exists() {
                "/usr/local/bin/rsvg-convert"
            } else {
                "rsvg-convert"
            };

            let child = Command::new(rsvg_bin)
                .arg("-f")
                .arg("png")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn();

            if let Ok(mut proc) = child {
                if let Some(mut stdin) = proc.stdin.take() {
                    let _ = stdin.write_all(code.as_bytes());
                }
                if let Ok(output) = proc.wait_with_output() {
                    if output.status.success() && !output.stdout.is_empty() {
                        if let Some(out) = output_path {
                            fs::write(out, &output.stdout)
                                .map_err(|e| format!("Failed to write PNG output to '{}': {}", out, e))?;
                        } else {
                            io::stdout()
                                .write_all(&output.stdout)
                                .map_err(|e| format!("Failed to write PNG to stdout: {}", e))?;
                        }
                        return Ok(output.stdout);
                    }
                }
            }
        }

        let bytes = code.as_bytes().to_vec();
        if let Some(out) = output_path {
            fs::write(out, &bytes).map_err(|e| format!("Failed to write SVG output to '{}': {}", out, e))?;
        } else {
            io::stdout().write_all(&bytes).map_err(|e| format!("Failed to write to stdout: {}", e))?;
        }
        return Ok(bytes);
    }

    let mut cmd = match visualizer {
        "dot" | "digraph" | "circo" | "fdp" | "neato" | "osage" | "patchwork" | "twopi" | "sfdp" | "ast_record" => {
            let bin = if visualizer == "digraph" || visualizer == "ast_record" { "dot" } else { visualizer };
            let mut c = Command::new(bin);
            c.arg("-q").arg(format!("-T{}", format));
            c
        }
        "mscgen" => {
            let mut c = Command::new("mscgen");
            c.arg("-i-").arg("-o-").arg(format!("-T{}", format));
            c
        }
        "mermaid_sequence" | "mermaid" | "mermaid_flowchart" | "mermaid_state" | "mermaid_class" | "mermaid_mindmap" | "mermaid_er" => {
            let mut c = Command::new("mmdc");
            c.arg("-e").arg(format).arg("-i-").arg("-o-");
            c
        }
        other => {
            return Err(format!("Direct CLI visualization not supported for '{}'", other));
        }
    };

    cmd.stdin(Stdio::piped());
    cmd.stdout(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| format!("Failed to spawn visualizer command: {}", e))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(code.as_bytes()).map_err(|e| format!("Failed to write to visualizer stdin: {}", e))?;
    }

    let output = child.wait_with_output().map_err(|e| format!("Failed waiting for visualizer process: {}", e))?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).to_string());
    }

    if let Some(out_path) = output_path {
        fs::write(out_path, &output.stdout).map_err(|e| format!("Failed to write output to '{}': {}", out_path, e))?;
    } else {
        io::stdout().write_all(&output.stdout).map_err(|e| format!("Failed to write to stdout: {}", e))?;
    }

    Ok(output.stdout)
}

fn base64_encode(data: &[u8]) -> String {
    const CHARSET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };
        out.push(CHARSET[(b0 >> 2) as usize] as char);
        out.push(CHARSET[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(CHARSET[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(CHARSET[(b2 & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn get_mime_type(filename: &str) -> &'static str {
    if filename.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if filename.ends_with(".wasm") {
        "application/wasm"
    } else if filename.ends_with(".js") {
        "text/javascript; charset=utf-8"
    } else if filename.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if filename.ends_with(".png") {
        "image/png"
    } else if filename.ends_with(".ico") {
        "image/x-icon"
    } else if filename.ends_with(".svg") {
        "image/svg+xml"
    } else if filename.ends_with(".json") {
        "application/json"
    } else if filename.ends_with(".txt") {
        "text/plain; charset=utf-8"
    } else {
        "application/octet-stream"
    }
}

fn run_server(port: u16, host: &str) {
    let addr = format!("{}:{}", host, port);
    let listener = match TcpListener::bind(&addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Failed to bind server to {}: {}", addr, e);
            process::exit(1);
        }
    };
    println!("Diagrammer native server running on http://0.0.0.0:{} (http://localhost:{})", port, port);

    for stream in listener.incoming() {
        if let Ok(mut stream) = stream {
            std::thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(15)));
                let _ = handle_connection(&mut stream);
            });
        }
    }
}

fn handle_connection(stream: &mut TcpStream) -> io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }

    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return Ok(());
    }
    let method = parts[0];
    let full_path = parts[1];

    let mut content_length = 0;
    let mut origin_header: Option<String> = None;
    loop {
        let mut line = String::new();
        let bytes_read = reader.read_line(&mut line)?;
        if bytes_read == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        let lower = line.to_lowercase();
        if lower.starts_with("content-length:") {
            if let Some(val) = line.split(':').nth(1) {
                content_length = val.trim().parse::<usize>().unwrap_or(0);
            }
        } else if lower.starts_with("origin:") {
            if let Some(val) = line.splitn(2, ':').nth(1) {
                origin_header = Some(val.trim().to_string());
            }
        }
    }

    let cors_headers = "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: access-control-allow-origin, content-type\r\nCache-Control: no-cache, no-store, must-revalidate\r\nConnection: close\r\n";

    const MAX_PAYLOAD_SIZE: usize = 10 * 1024 * 1024; // 10 MB maximum request payload
    if content_length > MAX_PAYLOAD_SIZE {
        let resp = format!(
            "HTTP/1.1 413 Payload Too Large\r\n{}Content-Type: text/plain\r\nContent-Length: 17\r\n\r\nPayload Too Large",
            cors_headers
        );
        stream.write_all(resp.as_bytes())?;
        return Ok(());
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body)?;
    }

    let path_and_query: Vec<&str> = full_path.splitn(2, '?').collect();
    let path = path_and_query[0];
    let query_str = path_and_query.get(1).copied().unwrap_or("");

    let mut visualizer = "dot".to_string();
    for param in query_str.split('&') {
        let kv: Vec<&str> = param.splitn(2, '=').collect();
        if kv.len() == 2 && kv[0] == "visualizer" {
            visualizer = kv[1].to_string();
        }
    }

    if method == "OPTIONS" {
        let resp = format!("HTTP/1.1 200 OK\r\n{}Content-Length: 0\r\n\r\n", cors_headers);
        stream.write_all(resp.as_bytes())?;
        return Ok(());
    }

    if path == "/clipboard" {
        let is_loopback = stream.peer_addr().map(|a| a.ip().is_loopback()).unwrap_or(false);
        let is_local_origin = match origin_header.as_deref() {
            None => true,
            Some(o) => {
                o.starts_with("http://localhost")
                    || o.starts_with("http://127.0.0.1")
                    || o.starts_with("https://localhost")
                    || o.starts_with("https://127.0.0.1")
            }
        };
        if !is_loopback || !is_local_origin {
            let resp = "HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain\r\nContent-Length: 9\r\nConnection: close\r\n\r\nForbidden";
            stream.write_all(resp.as_bytes())?;
            return Ok(());
        }
        let local_headers = "Cache-Control: no-cache, no-store, must-revalidate\r\nConnection: close\r\n";
        if method == "GET" {
            #[cfg(target_os = "macos")]
            let clip_res = Command::new("pbpaste").output();
            #[cfg(not(target_os = "macos"))]
            let clip_res: io::Result<std::process::Output> = Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "OS clipboard bridge only supported on macOS",
            ));
            match clip_res {
                Ok(out) if out.status.success() => {
                    let resp_head = format!(
                        "HTTP/1.1 200 OK\r\n{}Content-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n",
                        local_headers,
                        out.stdout.len()
                    );
                    stream.write_all(resp_head.as_bytes())?;
                    stream.write_all(&out.stdout)?;
                }
                _ => {
                    let resp = format!(
                        "HTTP/1.1 501 Not Implemented\r\n{}Content-Length: 0\r\n\r\n",
                        local_headers
                    );
                    stream.write_all(resp.as_bytes())?;
                }
            }
            return Ok(());
        } else if method == "POST" {
            #[cfg(target_os = "macos")]
            let write_ok = Command::new("pbcopy")
                .stdin(Stdio::piped())
                .spawn()
                .and_then(|mut child| {
                    if let Some(mut stdin) = child.stdin.take() {
                        stdin.write_all(&body)?;
                    }
                    child.wait()
                })
                .map(|s| s.success())
                .unwrap_or(false);
            #[cfg(not(target_os = "macos"))]
            let write_ok = false;

            if write_ok {
                let resp = format!("HTTP/1.1 200 OK\r\n{}Content-Length: 2\r\n\r\nOK", local_headers);
                stream.write_all(resp.as_bytes())?;
            } else {
                let resp = format!(
                    "HTTP/1.1 501 Not Implemented\r\n{}Content-Length: 0\r\n\r\n",
                    local_headers
                );
                stream.write_all(resp.as_bytes())?;
            }
            return Ok(());
        }
    }

    if method == "POST" && path == "/parse" {
        let body_str = String::from_utf8_lossy(&body);
        match diagrammer_core::parse_and_generate(&body_str, &visualizer) {
            Ok(out) => {
                let resp = format!(
                    "HTTP/1.1 200 OK\r\n{}Content-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}",
                    cors_headers,
                    out.len(),
                    out
                );
                stream.write_all(resp.as_bytes())?;
            }
            Err(e) => {
                let status = if e.starts_with("Unknown visualizer") {
                    "400 Bad Request"
                } else {
                    "500 Internal Server Error"
                };
                let resp = format!(
                    "HTTP/1.1 {}\r\n{}Content-Type: text/plain\r\nContent-Length: {}\r\n\r\n{}",
                    status,
                    cors_headers,
                    e.len(),
                    e
                );
                stream.write_all(resp.as_bytes())?;
            }
        }
        return Ok(());
    }

    if method == "POST" && path == "/visualize" {
        let body_str = String::from_utf8_lossy(&body);
        let canvas_res = AstBuilder::new().build(&body_str);
        match canvas_res {
            Ok(canvas) => {
                let tmp_png = format!(
                    "/tmp/diag_{}_{}.png",
                    process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_nanos()
                );
                let generator = make_generator(&visualizer);
                let code = if let Some(g) = generator {
                    g.generate(&canvas)
                } else {
                    body_str.to_string()
                };

                match render_visualizer(&visualizer, &code, "png", Some(&tmp_png)) {
                    Ok(_) => {
                        if let Ok(bytes) = fs::read(&tmp_png) {
                            let _ = fs::remove_file(&tmp_png);
                            let b64 = base64_encode(&bytes);
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\n{}Content-Type: image/png\r\nContent-Length: {}\r\n\r\n{}",
                                cors_headers,
                                b64.len(),
                                b64
                            );
                            stream.write_all(resp.as_bytes())?;
                        } else {
                            let err = "Failed to read generated PNG file";
                            let resp = format!(
                                "HTTP/1.1 500 Internal Server Error\r\n{}Content-Type: text/plain\r\nContent-Length: {}\r\n\r\n{}",
                                cors_headers,
                                err.len(),
                                err
                            );
                            stream.write_all(resp.as_bytes())?;
                        }
                    }
                    Err(e) => {
                        let err = format!("Visualization error: {}", e);
                        let resp = format!(
                            "HTTP/1.1 500 Internal Server Error\r\n{}Content-Type: text/plain\r\nContent-Length: {}\r\n\r\n{}",
                            cors_headers,
                            err.len(),
                            err
                        );
                        stream.write_all(resp.as_bytes())?;
                    }
                }
            }
            Err(e) => {
                let err = format!("Parse error: {}", e);
                let resp = format!(
                    "HTTP/1.1 500 Internal Server Error\r\n{}Content-Type: text/plain\r\nContent-Length: {}\r\n\r\n{}",
                    cors_headers,
                    err.len(),
                    err
                );
                stream.write_all(resp.as_bytes())?;
            }
        }
        return Ok(());
    }

    if method == "POST" && path == "/saveExport" {
        let _ = fs::create_dir_all("web/exported");
        let _ = fs::write("web/exported/localstorage_default.json", &body);
        let resp = format!("HTTP/1.1 200 OK\r\n{}Content-Length: 0\r\n\r\n", cors_headers);
        stream.write_all(resp.as_bytes())?;
        return Ok(());
    }

    if method == "GET" && path == "/loadExport" {
        let content = fs::read_to_string("web/exported/localstorage_default.json").unwrap_or_default();
        let resp = format!(
            "HTTP/1.1 200 OK\r\n{}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            cors_headers,
            content.len(),
            content
        );
        stream.write_all(resp.as_bytes())?;
        return Ok(());
    }

    if method == "GET" || method == "HEAD" {
        let file_path = if path == "/" || path == "/index.html" {
            if Path::new("web/index.html").exists() {
                "web/index.html".to_string()
            } else {
                "index.html".to_string()
            }
        } else {
            let p = path.trim_start_matches('/').to_string();
            if !Path::new(&p).exists() && Path::new(&format!("web/{}", p)).exists() {
                format!("web/{}", p)
            } else {
                p
            }
        };

        if file_path.contains("..") {
            let resp = "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n";
            stream.write_all(resp.as_bytes())?;
            return Ok(());
        }

        if let Ok(content) = fs::read(&file_path) {
            let content_type = get_mime_type(&file_path);
            let resp = format!(
                "HTTP/1.1 200 OK\r\n{}Content-Type: {}\r\nContent-Length: {}\r\n\r\n",
                cors_headers,
                content_type,
                content.len()
            );
            stream.write_all(resp.as_bytes())?;
            if method == "GET" {
                stream.write_all(&content)?;
            }
            return Ok(());
        } else {
            let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n";
            stream.write_all(resp.as_bytes())?;
            return Ok(());
        }
    }

    let resp = "HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\n\r\n";
    stream.write_all(resp.as_bytes())?;
    Ok(())
}
