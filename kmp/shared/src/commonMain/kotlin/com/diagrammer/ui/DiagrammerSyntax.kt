package com.diagrammer.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation

internal data class PaletteItem(
    val label: String,
    val glyph: String,
    val description: String,
    val snippet: String,
)

internal val ShapePaletteItems: List<PaletteItem> = listOf(
    PaletteItem("default", "▭", "Standard rectangle box", "default nodeName[Label]"),
    PaletteItem("roundedbox", "▢", "Rounded rectangle", "roundedbox nodeName[Label]"),
    PaletteItem("rect", "▯", "Sharp rectangle", "rect nodeName[Label]"),
    PaletteItem("square", "□", "Equal-sided square", "square nodeName[Label]"),
    PaletteItem("diamond", "◇", "Symmetric diamond", "diamond nodeName[Decision]"),
    PaletteItem("condition", "◈", "Conditional branch diamond", "condition check[Valid?]"),
    PaletteItem("circle", "○", "Circular node", "circle nodeName[Node]"),
    PaletteItem("doublecircle", "◎", "Accepting final state", "doublecircle done[Done]"),
    PaletteItem("ellipse", "⬭", "Smooth oval ellipse", "ellipse nodeName[Process]"),
    PaletteItem("beginpoint", "●", "Start lifecycle circle", "beginpoint start"),
    PaletteItem("endpoint", "◉", "End bullseye circle", "endpoint end"),
    PaletteItem("database", "⛁", "3D Database cylinder", "database db[PostgreSQL]"),
    PaletteItem("cloud", "☁", "Network cloud boundary", "cloud internet[Cloud]"),
    PaletteItem("actor", "웃", "Human user / persona", "actor user[User]"),
    PaletteItem("folder", "📁", "File system folder", "folder dir[Folder]"),
    PaletteItem("document", "📄", "Printed document", "document report[Report]"),
    PaletteItem("note", "🗒", "Sticky note", "note memo[Note]"),
    PaletteItem("mail", "✉", "Message envelope", "mail msg[Email]"),
    PaletteItem("display", "🖥", "Display terminal", "display ui[Monitor]"),
    PaletteItem("input", "▱", "Parallelogram I/O", "input inp[Input]"),
    PaletteItem("preparation", "⬡", "Hexagon setup step", "preparation init[Init]"),
    PaletteItem("subroutine", "⊞", "Predefined procedure", "subroutine fn[Subroutine]"),
    PaletteItem("record", "▤", "Multi-field port table", "record rec;<f0> left | { <f1> top | <f2> bottom } | <f3> right"),
    PaletteItem("loop", "⏢", "Loop control block", "loop iter[Loop]"),
    PaletteItem("loopin", "⌂", "Loop entry terminal", "loopin startLoop"),
    PaletteItem("loopout", "⌅", "Loop exit terminal", "loopout endLoop"),
    PaletteItem("left", "⏴", "Left pentagon", "left prev[Back]"),
    PaletteItem("right", "⏵", "Right pentagon", "right next[Next]"),
    PaletteItem("dots", "⋯", "Junction hub", "dots hub"),
)

internal val ConnectorPaletteItems: List<PaletteItem> = listOf(
    PaletteItem(">", "→", "Solid forward arrow", "a > b"),
    PaletteItem("->", "⇢", "Dashed async arrow", "a -> b"),
    PaletteItem(".>", "⤑", "Dotted event arrow", "a .> b"),
    PaletteItem("<>", "↔", "Solid bidirectional", "a <> b"),
    PaletteItem("<->", "⇠⇢", "Dashed bidirectional", "a <-> b"),
    PaletteItem("<.>", "⋯", "Dotted bidirectional", "a <.> b"),
    PaletteItem("-", "—", "Dashed separator / line", "a - b"),
    PaletteItem(".", "·", "Dotted relation", "a . b"),
    PaletteItem(">>", "⇒", "Double stream arrow", "a >> b"),
    PaletteItem("<<>>", "⇔", "Double bidirectional", "a <<>> b"),
    PaletteItem("-|", "⊣", "T-stop inhibitor", "a -| b"),
    PaletteItem("||", "‖", "Parallel barrier", "a || b"),
    PaletteItem("/>", "↛", "Dropped / timeout", "a /> b"),
    PaletteItem("</", "↚", "Lost reverse msg", "a </ b"),
)

internal val SnippetPaletteItems: List<PaletteItem> = listOf(
    PaletteItem(
        label = "Colored Vertex",
        glyph = "●",
        description = "Node with hex color & label",
        snippet = "nodeA[Service Name] #2563eb",
    ),
    PaletteItem(
        label = "Group Block",
        glyph = "⬚",
        description = "Nested group container",
        snippet = "group Cluster[Backend Cluster] {\n    api[API] > db[Database]\n}",
    ),
    PaletteItem(
        label = "Connected Pair",
        glyph = "→",
        description = "Two colored nodes with labeled edge",
        snippet = "src[Client] #2563eb > \"HTTPS\" dst[Server] #059669",
    ),
    PaletteItem(
        label = "If / Else Branch",
        glyph = "◇",
        description = "Flowchart conditional block",
        snippet = "if ready then\n    go[Proceed] #059669\nelse\n    wait[Retry] #d97706\nend if",
    ),
    PaletteItem(
        label = "Do / Until Loop",
        glyph = "↻",
        description = "Flowchart polling loop",
        snippet = "do\n    poll[Check Status] #0ea5e9\nuntil complete",
    ),
    PaletteItem(
        label = "Theme Block",
        glyph = "◐",
        description = "Custom background & palette",
        snippet = "theme {\n    background: transparent\n}",
    ),
    PaletteItem(
        label = "Fan-Out List",
        glyph = "⑂",
        description = "One node connecting to many",
        snippet = "gateway > (auth, billing, notifications)",
    ),
    PaletteItem(
        label = "Polymorphic Sub-Engine",
        glyph = "❖",
        description = "Embed a sequence inside a layered group",
        snippet = "group Auth[Auth Flow] {\n    visualizer sequence\n    Client > Server: \"Login\"\n    Server -> Client: \"JWT\"\n}",
    ),
)

internal val QuickSymbolChips = listOf(
    ">", "->", ".>", "<>", "[", "]", "{", "}", "(", ")", "#", "\"\"", "if ", "else", "end if",
)

private val visualizerHintRegex = Regex("(?m)^\\s*visualizer\\s+([a-zA-Z0-9_-]+)")

internal fun extractVisualizerHint(code: String): String? =
    visualizerHintRegex.find(code)?.groupValues?.getOrNull(1)?.lowercase()

internal val NodeColorSwatches: List<Pair<String, Color>> = listOf(
    "#2563eb" to Color(0xFF2563EB),
    "#7c3aed" to Color(0xFF7C3AED),
    "#059669" to Color(0xFF059669),
    "#0ea5e9" to Color(0xFF0EA5E9),
    "#dc2626" to Color(0xFFDC2626),
    "#d97706" to Color(0xFFD97706),
    "#ec4899" to Color(0xFFEC4899),
    "#334155" to Color(0xFF334155),
)

internal fun updateNodeInSource(
    code: String,
    nodeId: String,
    newLabel: String?,
    newColorHex: String?,
): String {
    val escaped = Regex.escape(nodeId)
    // Match `nodeId[Existing Label] #hex` or `nodeId[Existing Label]` or `nodeId #hex` or bare `nodeId`
    val declRegex = Regex("(\\b$escaped)(\\[[^\\]\\n]*\\])?(\\s*#[0-9a-fA-F]{3,8})?")
    val match = declRegex.find(code)
    if (match != null) {
        val labelPart = when {
            newLabel != null && newLabel.isNotBlank() -> "[${newLabel.trim()}]"
            match.groupValues[2].isNotEmpty() -> match.groupValues[2]
            else -> ""
        }
        val colorPart = when {
            newColorHex != null -> " $newColorHex"
            match.groupValues[3].isNotEmpty() -> match.groupValues[3]
            else -> ""
        }
        return code.replaceRange(match.range, "$nodeId$labelPart$colorPart")
    }
    val sep = if (code.isEmpty() || code.endsWith("\n")) "" else "\n"
    val labelPart = if (!newLabel.isNullOrBlank()) "[${newLabel.trim()}]" else ""
    val colorPart = if (newColorHex != null) " $newColorHex" else ""
    return "$code$sep$nodeId$labelPart$colorPart\n"
}

private val keywords = setOf(
    "visualizer", "generator", "theme", "group", "end", "if", "then", "else", "elseif",
    "do", "until", "while", "repeat", "data", "include", "import", "style", "layout",
    "direction", "true", "false",
)

private val shapeKeywords = ShapePaletteItems.map { it.label }.toSet()

internal class DiagrammerSyntaxTransformation(private val darkTheme: Boolean) : VisualTransformation {
    override fun filter(text: AnnotatedString): TransformedText {
        val src = text.text
        val kwColor = if (darkTheme) Color(0xFF38BDF8) else Color(0xFF0284C7)
        val shapeColor = if (darkTheme) Color(0xFFC084FC) else Color(0xFF7C3AED)
        val labelColor = if (darkTheme) Color(0xFF34D399) else Color(0xFF059669)
        val stringColor = if (darkTheme) Color(0xFFFBBF24) else Color(0xFFB45309)
        val hexColor = if (darkTheme) Color(0xFFFB7185) else Color(0xFFE11D48)
        val opColor = if (darkTheme) Color(0xFF22D3EE) else Color(0xFF0891B2)
        val commentColor = if (darkTheme) Color(0xFF64748B) else Color(0xFF94A3B8)

        val annotated = buildAnnotatedString {
            append(src)
            // Comments: // ...
            Regex("//[^\n]*").findAll(src).forEach { m ->
                addStyle(SpanStyle(color = commentColor), m.range.first, m.range.last + 1)
            }
            // Strings: "..."
            Regex("\"[^\"\\n]*\"").findAll(src).forEach { m ->
                addStyle(SpanStyle(color = stringColor), m.range.first, m.range.last + 1)
            }
            // Brackets [Label]
            Regex("\\[[^\\]\\n]*\\]").findAll(src).forEach { m ->
                addStyle(SpanStyle(color = labelColor), m.range.first, m.range.last + 1)
            }
            // Hex colors #rrggbb
            Regex("#[0-9a-fA-F]{3,8}\\b").findAll(src).forEach { m ->
                addStyle(SpanStyle(color = hexColor, fontWeight = FontWeight.Medium), m.range.first, m.range.last + 1)
            }
            // Connectors
            Regex("(<<>>|<->|<\\.>|<>|>>|->|\\.>|-\\||\\|\\||/>|</|>)").findAll(src).forEach { m ->
                addStyle(SpanStyle(color = opColor, fontWeight = FontWeight.Bold), m.range.first, m.range.last + 1)
            }
            // Keywords & shape types
            Regex("\\b[a-zA-Z_][a-zA-Z0-9_]*\\b").findAll(src).forEach { m ->
                val word = m.value.lowercase()
                when {
                    word in keywords -> addStyle(
                        SpanStyle(color = kwColor, fontWeight = FontWeight.SemiBold),
                        m.range.first,
                        m.range.last + 1,
                    )
                    word in shapeKeywords -> addStyle(
                        SpanStyle(color = shapeColor, fontWeight = FontWeight.Medium),
                        m.range.first,
                        m.range.last + 1,
                    )
                }
            }
        }
        return TransformedText(annotated, OffsetMapping.Identity)
    }
}
