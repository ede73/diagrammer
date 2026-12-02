#!/usr/bin/env python3
"""
Diagrammer AutoDocs & Visual Gallery Generator (Amiga AutoDocs style).

1. Extracts `///` AutoDoc comments + rules directly from `crates/diagrammer-core/src/diagrammer.pest`,
   converts Pest PEG productions into clean human-readable ISO EBNF, and writes `docs/LANGUAGE_REFERENCE.md`.
2. Processes `docs/GALLERY.template.md`, invokes `./diagrammer <vis>` on every
   `<!-- @diagrammer ... -->` directive (either referencing a fixture via `src=...`
   or an inline ```diagrammer code block), saves crisp SVGs to `docs/images/generated/`,
   and writes `docs/GALLERY.md`.

Zero external Python dependencies (stdlib only).
"""

import html
import json
import os
import re
import subprocess
import sys
from collections import OrderedDict, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PEST_FILE = ROOT / "crates" / "diagrammer-core" / "src" / "diagrammer.pest"
LANG_REF_OUT = ROOT / "docs" / "LANGUAGE_REFERENCE.md"
GALLERY_TEMPLATE = ROOT / "docs" / "GALLERY.template.md"
GALLERY_OUT = ROOT / "docs" / "GALLERY.md"
GEN_IMG_DIR = ROOT / "docs" / "images" / "generated"
DIAGRAMMER_BIN = ROOT / "diagrammer"

SECTION_ORDER = [
    "Nodes & Labels",
    "Edges & Chains",
    "Weights & Data",
    "Groups & Scoping",
    "Theme & Layout",
    "Custom Definitions",
    "Directives",
    "Lexical Tokens",
]


def pest_to_ebnf(rule_name: str, body: str) -> str:
    """Translates a Pest PEG rule body into clean, human-readable ISO EBNF."""
    s = body.strip()
    # Strip internal boundary/whitespace plumbing so EBNF reads like a textbook
    s = re.sub(r"\s*~\s*!\(ASCII_ALPHANUMERIC\s*\|\s*\"_\"(?:\s*\|\s*\"-\")?\)", "", s)
    s = re.sub(r"\s*~\s*!ASCII_HEX_DIGIT", "", s)
    s = re.sub(r"\s*~\s*SAME_LINE_SPACE[+*]?", "", s)
    s = re.sub(r"SAME_LINE_SPACE[+*]?\s*~\s*", "", s)
    s = re.sub(r"\s*\|\s*custom_shape", "", s)
    s = s.replace("edge_color_or_variable", "color_or_variable")
    # Convert case-insensitive ^"kw" -> "kw"
    s = re.sub(r'\^"([^"]+)"', r'"\1"', s)
    # Convert Pest sequence `~` -> `,`
    s = re.sub(r"\s*~\s*", " , ", s)
    # Collapse excessive whitespace per line
    lines = []
    for raw_line in s.splitlines():
        line = re.sub(r"\s+", " ", raw_line).strip()
        if line:
            lines.append(line)
    if len(lines) == 1:
        return f"{rule_name} ::= {lines[0]} ;"
    joined = "\n    ".join(lines)
    return f"{rule_name} ::=\n    {joined} ;"


def parse_pest_autodocs(pest_text: str):
    """Parses `///` AutoDoc blocks immediately preceding Pest rules."""
    entries = []
    lines = pest_text.splitlines()
    i = 0
    while i < len(lines):
        if lines[i].lstrip().startswith("///"):
            doc_lines = []
            while i < len(lines) and lines[i].lstrip().startswith("///"):
                doc_lines.append(lines[i].lstrip()[3:].strip())
                i += 1
            # Capture the Pest rule immediately following the doc block
            if i >= len(lines):
                break
            m = re.match(r"^\s*([A-Za-z_][A-Za-z0-9_]*)\s*=\s*([@$_]?)\s*\{(.*)$", lines[i])
            if not m:
                continue
            rule_name = m.group(1)
            rest = m.group(3)
            depth = 1 + rest.count("{") - rest.count("}")
            body_parts = [rest]
            i += 1
            while depth > 0 and i < len(lines):
                body_parts.append(lines[i])
                depth += lines[i].count("{") - lines[i].count("}")
                i += 1
            full_body = "\n".join(body_parts)
            # Strip trailing closing `}`
            last_brace = full_body.rfind("}")
            if last_brace != -1:
                full_body = full_body[:last_brace]

            meta = {"section": "General", "title": rule_name, "examples": [], "prose": []}
            for dl in doc_lines:
                if dl.startswith("@section "):
                    meta["section"] = dl[len("@section "):].strip()
                elif dl.startswith("@title "):
                    meta["title"] = dl[len("@title "):].strip()
                elif dl.startswith("@example "):
                    ex = dl[len("@example "):].strip().replace("\\n", "\n")
                    meta["examples"].append(ex)
                elif dl:
                    meta["prose"].append(dl)

            entries.append(
                {
                    "rule": rule_name,
                    "section": meta["section"],
                    "title": meta["title"],
                    "prose": " ".join(meta["prose"]),
                    "examples": meta["examples"],
                    "ebnf": pest_to_ebnf(rule_name, full_body),
                }
            )
        else:
            i += 1
    return entries


def generate_language_reference():
    pest_text = PEST_FILE.read_text(encoding="utf-8")
    entries = parse_pest_autodocs(pest_text)

    grouped = OrderedDict()
    for sec in SECTION_ORDER:
        grouped[sec] = []
    for e in entries:
        grouped.setdefault(e["section"], []).append(e)

    out = []
    out.append("<!-- AUTO-GENERATED by docs/make_docs.sh from crates/diagrammer-core/src/diagrammer.pest — DO NOT EDIT BY HAND -->")
    out.append("")
    out.append("# Diagrammer Language Reference")
    out.append("")
    out.append("## Core Design Principles")
    out.append("")
    out.append("- **Concise** — Express complete graphs, fan-outs, and weighted flows in a single line (`a > (b 60%, c)`), with zero boilerplate.")
    out.append("- **Flexible & Engine-Agnostic** — Write the topology once and project it onto any visualizer: Layered DAG, State Machine, Sequence, Swimlane, Tree, Network Grid, Pie/Donut, Multi-level Pie, Matrix/Heatmap, Venn, Chord, Sankey, Graphviz DOT, Mermaid, or PlantUML.")
    out.append("- **Self-Extensible** — A language that can extend itself at runtime: define new vector shapes (`define`), custom edge operators (`define operator`), reusable themes (`theme {}`), spatial constraints (`layout {}`), external CSV/JSON/XML data bindings (`data {}`), variables (`$(...)`), and composable modules (`include`).")
    out.append("")
    out.append("Diagrammer separates every diagram into **four orthogonal pillars**:")
    out.append("")
    out.append("| Pillar | Syntax | Role |")
    out.append("|---|---|---|")
    out.append("| **Topology** | `a > (b, c)`, `{Group ...}` | Nodes, chains, fan-out/fan-in, groups, control flow |")
    out.append("| **Theme** | `theme { background: transparent }` | Colors (`#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA`, `transparent`) |")
    out.append("| **Layout** | `layout { direction left-right; first a }` | Declarative spatial hints & compass constraints |")
    out.append("| **Data** | `a 10 > (b 60%, c)` or `data { csv {} }` | Numeric weights & declarative CSV / JSON / XML projection |")
    out.append("")
    out.append("> Looking for rendered visual examples of every diagram type? See the **[Visual Gallery](GALLERY.md)**.")
    out.append("")
    out.append("## Contents")
    out.append("")
    for sec, items in grouped.items():
        if not items:
            continue
        anchor = re.sub(r"[^a-z0-9 -]", "", sec.lower()).replace(" ", "-")
        out.append(f"- [{sec}](#{anchor})")
    out.append("")

    for sec, items in grouped.items():
        if not items:
            continue
        out.append(f"## {sec}")
        out.append("")
        for item in items:
            out.append(f"### {item['title']} (`{item['rule']}`)")
            out.append("")
            if item["prose"]:
                out.append(item["prose"])
                out.append("")
            out.append("```ebnf")
            out.append(item["ebnf"])
            out.append("```")
            out.append("")
            for ex in item["examples"]:
                out.append("```diagrammer")
                out.append(ex)
                out.append("```")
                out.append("")

    LANG_REF_OUT.write_text("\n".join(out), encoding="utf-8")
    print(f"[make_docs] Generated {LANG_REF_OUT.relative_to(ROOT)} ({len(entries)} grammar productions)")


def render_diagrammer_svg(code: str, visualizer: str) -> str:
    if not DIAGRAMMER_BIN.exists():
        raise RuntimeError(f"Native CLI binary not found at {DIAGRAMMER_BIN}. Run `make all` first.")
    proc = subprocess.run(
        [str(DIAGRAMMER_BIN), visualizer],
        input=code,
        text=True,
        capture_output=True,
        check=False,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"`./diagrammer {visualizer}` failed: {proc.stderr.strip()}")
    svg = proc.stdout.strip()
    if not svg.startswith("<svg"):
        raise RuntimeError(f"`./diagrammer {visualizer}` did not output SVG (got: {svg[:80]!r})")
    return svg + "\n"


def render_sankey_svg(code: str) -> str:
    if not DIAGRAMMER_BIN.exists():
        raise RuntimeError(f"Native CLI binary not found at {DIAGRAMMER_BIN}. Run `make all` first.")
    proc = subprocess.run(
        [str(DIAGRAMMER_BIN), "sankey"],
        input=code,
        text=True,
        capture_output=True,
        check=False,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"`./diagrammer sankey` failed: {proc.stderr.strip()}")
    data = json.loads(proc.stdout)
    nodes = data.get("nodes", [])
    links = data.get("links", [])
    n = len(nodes)
    if n == 0:
        raise RuntimeError("Sankey JSON has 0 nodes")

    # Compute topological column for each node
    depth = [0] * n
    for _ in range(n):
        changed = False
        for lk in links:
            s, t = lk["source"], lk["target"]
            if depth[t] < depth[s] + 1:
                depth[t] = depth[s] + 1
                changed = True
        if not changed:
            break

    max_col = max(depth) if depth else 0
    cols = defaultdict(list)
    for idx, d in enumerate(depth):
        cols[d].append(idx)

    in_sum = [0.0] * n
    out_sum = [0.0] * n
    for lk in links:
        val = float(lk.get("value", 1.0))
        out_sum[lk["source"]] += val
        in_sum[lk["target"]] += val
    node_val = [max(in_sum[i], out_sum[i], 1.0) for i in range(n)]

    W, H = 920.0, 380.0
    pad_x, pad_y = 24.0, 26.0
    node_w = 16.0
    gap_y = 12.0
    usable_h = H - 2 * pad_y

    # Uniform scale across all columns so flow widths match
    scale = min(
        (usable_h - gap_y * max(0, len(c_nodes) - 1)) / max(sum(node_val[i] for i in c_nodes), 1.0)
        for c_nodes in cols.values()
    )

    col_step = (W - 2 * pad_x - node_w) / max(max_col, 1)
    nx = [0.0] * n
    ny = [0.0] * n
    nh = [0.0] * n

    for c, c_nodes in cols.items():
        # Sort largest first for clean visual balance
        c_nodes.sort(key=lambda i: -node_val[i])
        total_h = sum(max(node_val[i] * scale, 6.0) for i in c_nodes) + gap_y * max(0, len(c_nodes) - 1)
        y = pad_y + max(0.0, (usable_h - total_h) / 2.0)
        x = pad_x + c * col_step
        for i in c_nodes:
            h = max(node_val[i] * scale, 6.0)
            nx[i], ny[i], nh[i] = x, y, h
            y += h + gap_y

    palette = [
        "#3b82f6", "#8b5cf6", "#10b981", "#f59e0b", "#ec4899",
        "#06b6d4", "#f97316", "#6366f1", "#14b8a6", "#e11d48",
    ]
    node_col = [palette[i % len(palette)] for i in range(n)]

    # Sort links by target y to minimize crossings
    sorted_links = sorted(links, key=lambda lk: (ny[lk["source"]], ny[lk["target"]]))
    src_off = [0.0] * n
    dst_off = [0.0] * n

    lines = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W:.0f} {H:.0f}" width="{W:.0f}" height="{H:.0f}" class="diagrammer-sankey-svg" style="font-family: -apple-system, BlinkMacSystemFont, \'Segoe UI\', Roboto, sans-serif; background: transparent;">',
    ]

    # Ribbons
    for lk in sorted_links:
        s, t = lk["source"], lk["target"]
        val = float(lk.get("value", 1.0))
        lw = max(val * scale, 1.5)
        x0 = nx[s] + node_w
        y0 = ny[s] + src_off[s] + lw / 2.0
        x1 = nx[t]
        y1 = ny[t] + dst_off[t] + lw / 2.0
        src_off[s] += lw
        dst_off[t] += lw
        cx = (x0 + x1) / 2.0
        col = node_col[s]
        lines.append(
            f'  <path d="M {x0:.1f} {y0:.1f} C {cx:.1f} {y0:.1f}, {cx:.1f} {y1:.1f}, {x1:.1f} {y1:.1f}" '
            f'fill="none" stroke="{col}" stroke-width="{lw:.1f}" stroke-opacity="0.42" />'
        )

    # Nodes & Labels
    for i in range(n):
        col = node_col[i]
        raw_name = nodes[i].get("name", str(i)).replace("\n", " ")
        esc_name = html.escape(raw_name)
        lines.append(
            f'  <rect x="{nx[i]:.1f}" y="{ny[i]:.1f}" width="{node_w:.1f}" height="{nh[i]:.1f}" rx="3" fill="{col}" stroke="#0f172a" stroke-width="1" />'
        )
        ly = ny[i] + nh[i] / 2.0
        if depth[i] == max_col:
            lx = nx[i] - 7.0
            anchor = "end"
        else:
            lx = nx[i] + node_w + 7.0
            anchor = "start"
        lines.append(
            f'  <text x="{lx:.1f}" y="{ly:.1f}" fill="#e2e8f0" stroke="#0f172a" stroke-width="3" paint-order="stroke" '
            f'font-size="11.5" font-weight="600" text-anchor="{anchor}" dominant-baseline="central">{esc_name}</text>'
        )

    lines.append("</svg>")
    return "\n".join(lines) + "\n"


def parse_directive_attrs(attr_str: str) -> dict:
    attrs = {}
    for m in re.finditer(r'([a-zA-Z_][a-zA-Z0-9_-]*)=("([^"]*)"|(\S+))', attr_str):
        attrs[m.group(1)] = m.group(3) if m.group(3) is not None else m.group(4)
    return attrs


def generate_gallery():
    if not GALLERY_TEMPLATE.exists():
        print(f"[make_docs] Skipping gallery (no {GALLERY_TEMPLATE.relative_to(ROOT)})")
        return

    GEN_IMG_DIR.mkdir(parents=True, exist_ok=True)
    tmpl = GALLERY_TEMPLATE.read_text(encoding="utf-8")

    # Supports both:
    # 1. Self-closing fixture reference: `<!-- @diagrammer id=pie_donut src=tests/test_inputs/pie_donut.txt vis=donut width=540 -->`
    # 2. Inline code block: `<!-- @diagrammer id=custom vis=layered width=500 -->\n```diagrammer\n...\n```\n<!-- @end -->`
    pattern = re.compile(
        r"<!--\s*@diagrammer\s+([^>]+?)\s*-->"
        r"(?:\s*```diagrammer\s*\n(.*?)\n```\s*<!--\s*@end\s*-->)?",
        re.DOTALL,
    )

    rendered_count = 0

    def repl(match: re.Match) -> str:
        nonlocal rendered_count
        attrs = parse_directive_attrs(match.group(1))
        inline_code = match.group(2)
        diag_id = attrs.get("id")
        if not diag_id:
            raise ValueError(f"Missing `id=...` in @diagrammer directive: {match.group(0)}")
        vis = attrs.get("vis", "layered")
        width = attrs.get("width", "620")
        src_rel = attrs.get("src")

        if src_rel:
            src_path = ROOT / src_rel
            code = src_path.read_text(encoding="utf-8").strip()
        elif inline_code is not None:
            code = inline_code.strip()
        else:
            raise ValueError(f"Directive `id={diag_id}` must have `src=...` or an inline ```diagrammer block")

        svg = render_diagrammer_svg(code, vis)
        svg_file = GEN_IMG_DIR / f"{diag_id}.svg"
        svg_file.write_text(svg, encoding="utf-8")
        rendered_count += 1

        rel_img = f"images/generated/{diag_id}.svg"
        src_note = f" (`{src_rel}`)" if src_rel else ""
        return (
            f'<p align="center">\n'
            f'  <img src="{rel_img}" alt="{diag_id}" width="{width}" />\n'
            f'</p>\n\n'
            f'<details>\n'
            f'<summary>Diagrammer Source{src_note}</summary>\n\n'
            f'```diagrammer\n{code}\n```\n\n'
            f'</details>'
        )

    header = "<!-- AUTO-GENERATED by docs/make_docs.sh from docs/GALLERY.template.md — DO NOT EDIT BY HAND -->\n\n"

    # Support side-by-side rows: `<!-- @row --> ... <!-- @end-row -->`
    row_pat = re.compile(r"<!--\s*@row\s*-->(.*?)<!--\s*@end-row\s*-->", re.DOTALL)

    def repl_row(row_match: re.Match) -> str:
        inner = row_match.group(1)
        cells = []
        for m in pattern.finditer(inner):
            cells.append(f'<td align="center" valign="top">\n\n{repl(m)}\n\n</td>')
        if not cells:
            return inner
        return "<table>\n<tr>\n" + "\n".join(cells) + "\n</tr>\n</table>"

    rendered_md = row_pat.sub(repl_row, tmpl)
    rendered_md = pattern.sub(repl, rendered_md)

    # Also support `<!-- @diagrammer-sankey id=... srcs=path1:Label1,path2:Label2,... width=740 -->`
    sankey_pat = re.compile(r"<!--\s*@diagrammer-sankey\s+([^>]+?)\s*-->")

    def repl_sankey(match: re.Match) -> str:
        nonlocal rendered_count
        attrs = parse_directive_attrs(match.group(1))
        diag_id = attrs.get("id", "sankey_flow")
        width = attrs.get("width", "740")
        srcs_raw = attrs.get("srcs", "")
        entries = []
        for item in srcs_raw.split(","):
            item = item.strip()
            if not item:
                continue
            if ":" in item:
                p, lbl = item.split(":", 1)
            else:
                p, lbl = item, item
            entries.append((p.strip(), lbl.strip()))
        if not entries:
            raise ValueError(f"Missing `srcs=...` in @diagrammer-sankey directive: {match.group(0)}")

        first_code = (ROOT / entries[0][0]).read_text(encoding="utf-8").strip()
        svg = render_diagrammer_svg(first_code, "sankey")
        svg_file = GEN_IMG_DIR / f"{diag_id}.svg"
        svg_file.write_text(svg, encoding="utf-8")
        rendered_count += 1

        rel_img = f"images/generated/{diag_id}.svg"
        blocks = [
            f'<p align="center">\n  <img src="{rel_img}" alt="{diag_id}" width="{width}" />\n</p>\n'
        ]
        for p, lbl in entries:
            code = (ROOT / p).read_text(encoding="utf-8").strip()
            blocks.append(
                f'<details>\n'
                f'<summary>{lbl} (<code>{p}</code>)</summary>\n\n'
                f'```diagrammer\n{code}\n```\n\n'
                f'</details>'
            )
        return "\n".join(blocks)

    rendered_md = header + sankey_pat.sub(repl_sankey, rendered_md)
    GALLERY_OUT.write_text(rendered_md, encoding="utf-8")
    print(f"[make_docs] Generated {GALLERY_OUT.relative_to(ROOT)} ({rendered_count} live SVGs in docs/images/generated/)")


def main():
    generate_language_reference()
    generate_gallery()


if __name__ == "__main__":
    main()

