#!/usr/bin/env python3
"""
Builds a 100% self-contained, zero-server single-file HTML bundle:
    dist/diagrammer.html

Opens directly via `file:///.../dist/diagrammer.html` in Chrome, Safari,
Firefox, or Edge with ZERO server, ZERO CORS errors, and ZERO external CDNs:
- Embeds Rust WebAssembly (`build/wasm/diagrammer_core_bg.wasm`) as Base64
  initialized synchronously via `initSync({ module: wasmBytes })`
- Bundles all `web/*.js`, `web/visualizations/*.js`, and `diagrammer_core.js`
  into a classic synchronous module registry (no `<script type="module">`)
- Inlines `web/index.css`, `web/js/jsonTree/*`, Ace Editor (`ace.js`,
  `mode-state.js`, `theme-kr.js`), and all toolbar SVG icons as data URIs
- Embeds all `tests/test_inputs/*.txt` examples in memory for instant loading
- Uses native browser JSON file download/upload for Export/Import on `file://`

Zero external Python dependencies (stdlib only).
"""

import base64
import json
import os
import posixpath
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WEB_DIR = ROOT / "web"
WASM_JS = ROOT / "build" / "wasm" / "diagrammer_core.js"
WASM_BIN = ROOT / "build" / "wasm" / "diagrammer_core_bg.wasm"
EXAMPLES_DIR = ROOT / "tests" / "test_inputs"
INDEX_HTML = WEB_DIR / "index.html"
OUT_DIR = ROOT / "dist"
OUT_FILE = OUT_DIR / "diagrammer.html"


def resolve_mod_id(from_id: str, spec: str) -> str:
    base_dir = posixpath.dirname(from_id)
    joined = posixpath.normpath(posixpath.join(base_dir, spec))
    return joined.lstrip("/")


def transform_esm_to_cjs(code: str, mod_id: str) -> str:
    """
    Lightweight, deterministic ES-module -> CommonJS-style registry transform
    for our first-party `web/` and `wasm-bindgen` JS files.
    """
    # Strip `import.meta.url` (invalid in classic scripts)
    code = code.replace("import.meta.url", "'file:///diagrammer.html'")
    # Strip Node-only top-level `await import('fs'|'path'|'url')` in config.js
    code = re.sub(r"\(await\s+import\(['\"](?:fs|path|url)['\"]\)\)\.default", "null", code)

    # 1. Transform `import ... from '...'`
    #    a) `import * as ns from './foo.js';`
    def repl_star_import(m: re.Match) -> str:
        ns = m.group(1)
        target = resolve_mod_id(mod_id, m.group(2))
        return f"const {ns} = __req({json.dumps(target)});"

    code = re.sub(
        r"^[ \t]*import[ \t]+\*[ \t]+as[ \t]+(\w+)[ \t]+from[ \t]+['\"]([^'\"]+)['\"][ \t]*;?",
        repl_star_import,
        code,
        flags=re.MULTILINE,
    )

    #    b) `import { a, b as c } from './foo.js';`
    def repl_named_import(m: re.Match) -> str:
        specifiers = m.group(1).strip()
        target = resolve_mod_id(mod_id, m.group(2))
        parts = []
        for item in specifiers.split(","):
            item = item.strip()
            if not item:
                continue
            if " as " in item:
                orig, alias = [x.strip() for x in item.split(" as ", 1)]
                parts.append(f"{orig}: {alias}")
            else:
                parts.append(item)
        return f"const {{ {', '.join(parts)} }} = __req({json.dumps(target)});"

    code = re.sub(
        r"^[ \t]*import[ \t]*\{([^}]+)\}[ \t]*from[ \t]+['\"]([^'\"]+)['\"][ \t]*;?",
        repl_named_import,
        code,
        flags=re.MULTILINE | re.DOTALL,
    )

    #    c) `import DefaultName from './foo.js';`
    def repl_default_import(m: re.Match) -> str:
        name = m.group(1)
        target = resolve_mod_id(mod_id, m.group(2))
        return f"const {name} = __req({json.dumps(target)}).default;"

    code = re.sub(
        r"^[ \t]*import[ \t]+(\w+)[ \t]+from[ \t]+['\"]([^'\"]+)['\"][ \t]*;?",
        repl_default_import,
        code,
        flags=re.MULTILINE,
    )

    #    d) Bare side-effect `import './foo.js';`
    def repl_bare_import(m: re.Match) -> str:
        target = resolve_mod_id(mod_id, m.group(1))
        return f"__req({json.dumps(target)});"

    code = re.sub(
        r"^[ \t]*import[ \t]+['\"]([^'\"]+)['\"][ \t]*;?",
        repl_bare_import,
        code,
        flags=re.MULTILINE,
    )

    # 2. Track exports to attach cleanly at bottom (preserves live `let` bindings!)
    live_exports = []  # (export_name, local_name)

    #    a) `export async function foo(` or `export function foo(`
    def repl_export_fn(m: re.Match) -> str:
        async_kw = m.group(1) or ""
        name = m.group(2)
        live_exports.append((name, name))
        return f"{async_kw}function {name}("

    code = re.sub(
        r"^\s*export\s+(async\s+)?function\s+(\w+)\s*\(",
        repl_export_fn,
        code,
        flags=re.MULTILINE,
    )

    #    b) `export class Foo`
    def repl_export_class(m: re.Match) -> str:
        name = m.group(1)
        live_exports.append((name, name))
        return f"class {name}"

    code = re.sub(
        r"^\s*export\s+class\s+(\w+)",
        repl_export_class,
        code,
        flags=re.MULTILINE,
    )

    #    c) `export const/let/var foo =`
    def repl_export_var(m: re.Match) -> str:
        kind = m.group(1)
        name = m.group(2)
        live_exports.append((name, name))
        return f"{kind} {name} ="

    code = re.sub(
        r"^\s*export\s+(const|let|var)\s+(\w+)\s*=",
        repl_export_var,
        code,
        flags=re.MULTILINE,
    )

    #    d) `export { a, b as default };`
    def repl_export_list(m: re.Match) -> str:
        items = m.group(1).strip()
        for item in items.split(","):
            item = item.strip()
            if not item:
                continue
            if " as " in item:
                local_name, exp_name = [x.strip() for x in item.split(" as ", 1)]
                live_exports.append((exp_name, local_name))
            else:
                live_exports.append((item, item))
        return ""

    code = re.sub(
        r"^[ \t]*export[ \t]*\{([^}]*)\}[ \t]*;?",
        repl_export_list,
        code,
        flags=re.MULTILINE,
    )

    #    e) `export default ...`
    code = re.sub(
        r"^\s*export\s+default\s+",
        "__exp.default = ",
        code,
        flags=re.MULTILINE,
    )

    # Emit live getter bindings at the TOP of the module so circular imports
    # can immediately access hoisted `function` declarations (matching native ESM!)
    if live_exports:
        seen = set()
        bind_lines = []
        for exp_name, local_name in live_exports:
            if exp_name in seen:
                continue
            seen.add(exp_name)
            bind_lines.append(
                f"Object.defineProperty(__exp, {json.dumps(exp_name)}, "
                f"{{ enumerable: true, get: () => {local_name} }});"
            )
        code = "\n".join(bind_lines) + "\n" + code + "\n"

    return code


def inline_svg_images(html_text: str) -> str:
    """Replace `src="types/..."` and `src="arrows/..."` with inline base64 data URIs."""
    def repl(m: re.Match) -> str:
        rel = m.group(1)
        p = WEB_DIR / rel
        if not p.exists():
            return m.group(0)
        raw = p.read_bytes()
        mime = "image/svg+xml" if p.suffix.lower() == ".svg" else "image/png"
        b64 = base64.b64encode(raw).decode("ascii")
        return f'src="data:{mime};base64,{b64}"'

    return re.sub(r'src="((?:types|arrows)/[^"]+)"', repl, html_text)


def build_standalone():
    if not INDEX_HTML.exists():
        raise RuntimeError(f"Missing {INDEX_HTML}. Run `make all` first.")
    if not WASM_BIN.exists() or not WASM_JS.exists():
        raise RuntimeError(f"Missing WASM build at {WASM_BIN}. Run `make all` first.")

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    html_text = INDEX_HTML.read_text(encoding="utf-8")

    # 1. Inline CSS (`web/index.css` and `web/js/jsonTree/jsonTree.css`)
    index_css = (WEB_DIR / "index.css").read_text(encoding="utf-8")
    html_text = html_text.replace(
        '<link rel="stylesheet" type="text/css" href="web/index.css" />',
        f"<style>\n{index_css}\n</style>",
    )
    jsontree_css_path = WEB_DIR / "js" / "jsonTree" / "jsonTree.css"
    if jsontree_css_path.exists():
        jt_css = jsontree_css_path.read_text(encoding="utf-8")
        html_text = html_text.replace(
            '<link href="web/js/jsonTree/jsonTree.css" rel="stylesheet" />',
            f"<style>\n{jt_css}\n</style>",
        )

    # Remove favicon link that would 404 on file://
    html_text = html_text.replace(
        '<link rel="icon" type="image/x-icon" href="favicon.ico" />', ""
    )

    # 2. Inline SVG toolbar icons as data URIs
    html_text = inline_svg_images(html_text)

    # 3. Collect all module JS files (`web/*.js`, `web/visualizations/*.js`, `build/wasm/diagrammer_core.js`)
    module_files = []
    for js_path in sorted(WEB_DIR.glob("*.js")):
        if js_path.name == "index.js":
            continue
        module_files.append((f"web/{js_path.name}", js_path))
    for js_path in sorted((WEB_DIR / "visualizations").glob("*.js")):
        module_files.append((f"web/visualizations/{js_path.name}", js_path))
    module_files.append(("build/wasm/diagrammer_core.js", WASM_JS))

    # 4. Collect all embedded examples (`tests/test_inputs/*.txt`)
    examples_map = {}
    for txt_path in sorted(EXAMPLES_DIR.glob("*.txt")):
        key = f"test_inputs/{txt_path.name}"
        examples_map[key] = txt_path.read_text(encoding="utf-8", errors="replace")

    # 5. Base64-encode the compiled Rust WebAssembly binary
    wasm_b64 = base64.b64encode(WASM_BIN.read_bytes()).decode("ascii")

    # 6. Build the synchronous module registry + WASM bootstrap script
    bundle_parts = [
        "window.__DIAGRAMMER_STANDALONE__ = true;",
        f"window.__DIAGRAMMER_EMBEDDED_EXAMPLES__ = {json.dumps(examples_map)};",
        """
(function() {
  const __mods = Object.create(null);
  const __cache = Object.create(null);
  function __req(id) {
    if (__cache[id]) return __cache[id].exports;
    const factory = __mods[id];
    if (!factory) {
      throw new Error('Standalone bundle missing module: ' + id);
    }
    const mod = { exports: {} };
    __cache[id] = mod;
    factory(mod.exports, __req);
    return mod.exports;
  }
  window.__DIAGRAMMER_REQ__ = __req;
  window.__DIAGRAMMER_DEF__ = function(id, fn) { __mods[id] = fn; };
})();
""",
    ]

    for mod_id, path in module_files:
        raw_js = path.read_text(encoding="utf-8")
        transformed = transform_esm_to_cjs(raw_js, mod_id)
        # Escape closing script tags safely
        transformed = transformed.replace("</script>", "<\\/script>")
        bundle_parts.append(
            f"window.__DIAGRAMMER_DEF__({json.dumps(mod_id)}, function(__exp, __req) {{\n{transformed}\n}});"
        )

    # Decode Base64 WASM & initialize synchronously via `initSync`
    bundle_parts.append(
        f"""
(function() {{
  const b64 = {json.dumps(wasm_b64)};
  const binStr = atob(b64);
  const bytes = new Uint8Array(binStr.length);
  for (let i = 0; i < binStr.length; i++) bytes[i] = binStr.charCodeAt(i);
  const wasmMod = window.__DIAGRAMMER_REQ__('build/wasm/diagrammer_core.js');
  wasmMod.initSync({{ module: bytes }});
  window.__DIAGRAMMER_WASM_MODULE__ = wasmMod;
  console.debug('Diagrammer Standalone Rust WebAssembly initialized synchronously (zero server)!');
}})();
"""
    )

    # Eagerly evaluate entry modules that attach `window.*` handlers
    for entry in [
        "web/uiComponentAccess.js",
        "web/backendInteractions.js",
        "web/localStorage.js",
        "web/d3support.js",
        "web/config.js",
        "web/parserInteractions.js",
        "web/editorInteractions.js",
    ]:
        bundle_parts.append(f"window.__DIAGRAMMER_REQ__({json.dumps(entry)});")

    bundle_js = "\n".join(bundle_parts)

    # 7. Strip external `<script type="module" src="...">` tags from `<head>` and `<body>`
    html_text = re.sub(
        r'^[ \t]*<script\s+type="module"\s+src="web/[^"]+"></script>[ \t]*\r?\n?',
        "",
        html_text,
        flags=re.MULTILINE,
    )

    # 8. Inline `jsonTree.js`, `ace.js`, `mode-state.js`, `theme-kr.js`
    jsontree_js = (WEB_DIR / "js" / "jsonTree" / "jsonTree.js").read_text(encoding="utf-8").replace("</script>", "<\\/script>")
    ace_js = (WEB_DIR / "ace" / "src-noconflict" / "ace.js").read_text(encoding="utf-8").replace("</script>", "<\\/script>")
    ace_mode = (WEB_DIR / "ace" / "src-noconflict" / "mode-state.js").read_text(encoding="utf-8").replace("</script>", "<\\/script>")
    ace_theme = (WEB_DIR / "ace" / "src-noconflict" / "theme-kr.js").read_text(encoding="utf-8").replace("</script>", "<\\/script>")

    html_text = html_text.replace(
        '<script src="web/js/jsonTree/jsonTree.js"></script>',
        f"<script>\n{jsontree_js}\n</script>",
    )
    html_text = html_text.replace(
        '<script src="ace/src-noconflict/ace.js" type="text/javascript" charset="utf-8"></script>',
        f"<script>\n{ace_js}\n</script>\n<script>\n{ace_mode}\n</script>",
    )
    html_text = html_text.replace(
        '<script src="ace/src-noconflict/theme-kr.js" type="text/javascript" charset="utf-8"></script>',
        f"<script>\n{ace_theme}\n</script>",
    )

    # 9. Transform the final inline `<script type="module">...</script>` into a classic `<script>` using `__DIAGRAMMER_REQ__`
    inline_mod_re = re.compile(r"<script\s+type=\"module\">\s*(.*?)\s*</script>", re.DOTALL)
    m = inline_mod_re.search(html_text)
    if not m:
        raise RuntimeError("Could not find inline <script type=\"module\"> bootstrap in web/index.html")
    inline_code = transform_esm_to_cjs(m.group(1), "index.html")
    inline_code = inline_code.replace("__req(", "window.__DIAGRAMMER_REQ__(")
    inline_code = inline_code.replace("</script>", "<\\/script>")

    replacement = (
        f"<script>\n{bundle_js}\n</script>\n"
        f"<script>\n(function() {{\n{inline_code}\n}})();\n</script>"
    )
    html_text = html_text[: m.start()] + replacement + html_text[m.end() :]

    OUT_FILE.write_text(html_text, encoding="utf-8")
    size_mb = OUT_FILE.stat().st_size / (1024 * 1024)
    print(f"[standalone] Built {OUT_FILE.relative_to(ROOT)} ({size_mb:.2f} MB, {len(examples_map)} embedded examples, {len(module_files)} JS modules + Rust WASM)")


if __name__ == "__main__":
    build_standalone()
