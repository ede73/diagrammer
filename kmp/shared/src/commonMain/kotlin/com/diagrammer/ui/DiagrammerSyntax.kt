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
        label = "Auto Defaults Block",
        glyph = "⚙",
        description = "Location-onwards shape, color & auto-edge",
        snippet = "auto {\n    shape roundedbox\n    color #2563eb\n    edge on\n}",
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

internal val InspectorShapeOptions: List<String> = listOf(
    "", "box", "roundedbox", "circle", "diamond", "database", "cloud", "actor", "condition", "dots", "document",
)

internal val EdgeTypeOptions: List<Pair<String, String>> = listOf(
    ">" to "> (directed)",
    "->" to "-> (dashed)",
    ".>" to ".> (dotted)",
    "<>" to "<> (dual)",
)

internal val LayoutHintTypes: List<String> = listOf("adjacent", "wall", "order")

internal data class ConnectedEdgeInfo(
    val lineIndex: Int,
    val rawLine: String,
    val source: String,
    val arrow: String,
    val target: String,
)

internal data class LayoutHintInfo(
    val lineIndex: Int,
    val rawLine: String,
    val kind: String,
    val nodes: List<String>,
)

internal fun renameNodeInSource(code: String, oldId: String, newId: String): String {
    val cleanNew = newId.trim()
    if (cleanNew.isEmpty() || cleanNew == oldId || !Regex("^[a-zA-Z_][a-zA-Z0-9_]*$").matches(cleanNew)) {
        return code
    }
    return Regex("\\b${Regex.escape(oldId)}\\b").replace(code, cleanNew)
}

internal fun updateNodeInSource(
    code: String,
    nodeId: String,
    newLabel: String?,
    newColorHex: String?,
    newShape: String? = null,
): String {
    val escaped = Regex.escape(nodeId)
    val shapePrefix = if (!newShape.isNullOrBlank()) "$newShape " else ""
    // Match optional existing shape keyword before nodeId
    val existingShapePattern = InspectorShapeOptions.filter { it.isNotEmpty() }.joinToString("|")
    val declRegex = Regex("(?:\\b($existingShapePattern)\\s+)?(\\b$escaped)(\\[[^\\]\\n]*\\])?(\\s*#[0-9a-fA-F]{3,8})?")
    val match = declRegex.find(code)
    if (match != null) {
        val finalShape = when {
            newShape == null -> if (match.groupValues[1].isNotEmpty()) "${match.groupValues[1]} " else ""
            newShape.isBlank() -> ""
            else -> "$newShape "
        }
        val labelPart = when {
            newLabel != null && newLabel.isNotBlank() -> "[${newLabel.trim()}]"
            newLabel != null && newLabel.isBlank() -> ""
            match.groupValues[3].isNotEmpty() -> match.groupValues[3]
            else -> ""
        }
        val colorPart = when {
            newColorHex != null && newColorHex.isNotBlank() -> " ${newColorHex.trim()}"
            newColorHex != null && newColorHex.isBlank() -> ""
            match.groupValues[4].isNotEmpty() -> match.groupValues[4]
            else -> ""
        }
        return code.replaceRange(match.range, "$finalShape$nodeId$labelPart$colorPart")
    }
    val sep = if (code.isEmpty() || code.endsWith("\n")) "" else "\n"
    val labelPart = if (!newLabel.isNullOrBlank()) "[${newLabel.trim()}]" else ""
    val colorPart = if (!newColorHex.isNullOrBlank()) " ${newColorHex.trim()}" else ""
    return "$code$sep$shapePrefix$nodeId$labelPart$colorPart\n"
}

internal fun addNewNodeInSource(
    code: String,
    nodeId: String,
    label: String,
    shape: String,
    colorHex: String,
): String {
    val id = nodeId.trim().replace(Regex("[^a-zA-Z0-9_]"), "_").ifBlank { "node_${code.lines().size + 1}" }
    val shapePart = if (shape.isNotBlank()) "${shape.trim()} " else ""
    val labelPart = if (label.isNotBlank()) "[${label.trim()}]" else ""
    val colorPart = if (colorHex.isNotBlank()) " ${colorHex.trim()}" else ""
    val sep = if (code.isEmpty() || code.endsWith("\n")) "" else "\n"
    return "$code$sep$shapePart$id$labelPart$colorPart\n"
}

internal fun deleteNodeInSource(code: String, nodeId: String): String {
    val idRegex = Regex("\\b${Regex.escape(nodeId)}\\b")
    val lines = code.lines()
    val kept = lines.filter { line -> !idRegex.containsMatchIn(line) }
    return kept.joinToString("\n")
}

internal fun extractNodeShapeFromSource(code: String, nodeId: String): String {
    val existingShapePattern = InspectorShapeOptions.filter { it.isNotEmpty() }.joinToString("|")
    val r = Regex("\\b($existingShapePattern)\\s+${Regex.escape(nodeId)}\\b")
    return r.find(code)?.groupValues?.getOrNull(1) ?: ""
}

internal fun extractConnectedEdges(code: String, nodeId: String): List<ConnectedEdgeInfo> {
    val edgeRegex = Regex("([a-zA-Z_][a-zA-Z0-9_]*)\\s*(?:\\[[^\\]]*\\])?\\s*(?:#[0-9a-fA-F]{3,8})?\\s*(<<>>|<->|<\\.>|<>|>>|->|\\.>|-\\||\\|\\||/>|</|>)\\s*(?:\"[^\"]*\"\\s*)?([a-zA-Z_][a-zA-Z0-9_]*)")
    val out = mutableListOf<ConnectedEdgeInfo>()
    code.lines().forEachIndexed { idx, line ->
        for (m in edgeRegex.findAll(line)) {
            val src = m.groupValues[1]
            val arrow = m.groupValues[2]
            val dst = m.groupValues[3]
            if (src == nodeId || dst == nodeId) {
                out.add(ConnectedEdgeInfo(idx, line.trim(), src, arrow, dst))
            }
        }
    }
    return out
}

internal fun deleteEdgeInSource(code: String, lineIndex: Int): String {
    val lines = code.lines().toMutableList()
    if (lineIndex in lines.indices) {
        lines.removeAt(lineIndex)
    }
    return lines.joinToString("\n")
}

internal fun extractLayoutHints(code: String, nodeId: String): List<LayoutHintInfo> {
    val hintRegex = Regex("^\\s*(adjacent|wall|order)\\s*\\(([^)]+)\\)")
    val out = mutableListOf<LayoutHintInfo>()
    code.lines().forEachIndexed { idx, line ->
        val m = hintRegex.find(line) ?: return@forEachIndexed
        val kind = m.groupValues[1].lowercase()
        val nodes = m.groupValues[2].split(",").map { it.trim() }.filter { it.isNotEmpty() }
        if (nodeId in nodes) {
            out.add(LayoutHintInfo(idx, line.trim(), kind, nodes))
        }
    }
    return out
}

internal fun addLayoutHintInSource(code: String, kind: String, nodeA: String, nodeB: String): String {
    val sep = if (code.isEmpty() || code.endsWith("\n")) "" else "\n"
    return "$code$sep$kind($nodeA, $nodeB)\n"
}

internal fun removeLayoutHintInSource(code: String, lineIndex: Int): String {
    val lines = code.lines().toMutableList()
    if (lineIndex in lines.indices) {
        lines.removeAt(lineIndex)
    }
    return lines.joinToString("\n")
}

internal fun extractAllNodeIdsFromSvg(svg: String): List<String> {
    val ids = linkedSetOf<String>()
    Regex("data-node-id=\"([^\"]+)\"").findAll(svg).forEach { ids.add(it.groupValues[1]) }
    Regex("id=\"node-([^\"]+)\"").findAll(svg).forEach { ids.add(it.groupValues[1]) }
    return ids.toList()
}

private val keywords = setOf(
    "visualizer", "generator", "theme", "auto", "group", "end", "if", "then", "else", "elseif",
    "do", "until", "while", "repeat", "data", "include", "import", "style", "layout",
    "direction", "true", "false", "on", "off",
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
