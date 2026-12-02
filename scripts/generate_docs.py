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

import os
import re
import subprocess
import sys
from collections import OrderedDict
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

