package com.diagrammer.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.skiaCanvas
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.IntSize
import org.jetbrains.skia.Data
import org.jetbrains.skia.Font
import org.jetbrains.skia.FontMgr
import org.jetbrains.skia.FontStyle
import org.jetbrains.skia.Paint
import org.jetbrains.skia.PaintMode
import org.jetbrains.skia.PathBuilder
import org.jetbrains.skia.PathEffect
import org.jetbrains.skia.Point
import org.jetbrains.skia.RRect
import org.jetbrains.skia.Rect
import org.jetbrains.skia.Typeface
import org.jetbrains.skia.svg.SVGDOM
import org.w3c.dom.Element
import org.w3c.dom.Node
import java.io.ByteArrayInputStream
import javax.xml.parsers.DocumentBuilderFactory
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.sin

internal data class SvgTextItem(
    val text: String,
    val x: Float,
    val y: Float,
    val fillArgb: Int,
    val fontSize: Float,
    val bold: Boolean,
    val italic: Boolean,
    val monospace: Boolean,
    val anchor: String,
    val baseline: String,
    val opacity: Float,
    val tx: Float,
    val ty: Float,
    val rotateDeg: Float,
    val rotateCx: Float,
    val rotateCy: Float,
)

internal data class SvgNodeHitBox(
    val id: String,
    val label: String,
    val fillHex: String?,
    val x: Float,
    val y: Float,
    val w: Float,
    val h: Float,
) {
    val cx: Float get() = x + w / 2f
    val cy: Float get() = y + h / 2f
    fun contains(px: Float, py: Float): Boolean =
        px >= x - 4f && px <= x + w + 4f && py >= y - 4f && py <= y + h + 4f
}

internal data class SvgArrowHead(
    val tipX: Float,
    val tipY: Float,
    val angleRad: Float,
    val colorArgb: Int,
    val hollow: Boolean,
    val size: Float = 9f,
)

internal data class ParsedSvgBundle(
    val dom: SVGDOM,
    val texts: List<SvgTextItem>,
    val nodes: List<SvgNodeHitBox>,
    val arrows: List<SvgArrowHead>,
)

private val regularTypeface: Typeface? by lazy {
    FontMgr.default.matchFamilyStyle("Helvetica Neue", FontStyle.NORMAL)
        ?: FontMgr.default.matchFamilyStyle("Helvetica", FontStyle.NORMAL)
        ?: FontMgr.default.matchFamilyStyle("Arial", FontStyle.NORMAL)
        ?: FontMgr.default.matchFamilyStyle(null, FontStyle.NORMAL)
}

private val boldTypeface: Typeface? by lazy {
    FontMgr.default.matchFamilyStyle("Helvetica Neue", FontStyle.BOLD)
        ?: FontMgr.default.matchFamilyStyle("Helvetica", FontStyle.BOLD)
        ?: FontMgr.default.matchFamilyStyle("Arial", FontStyle.BOLD)
        ?: FontMgr.default.matchFamilyStyle(null, FontStyle.BOLD)
}

private val monoTypeface: Typeface? by lazy {
    FontMgr.default.matchFamilyStyle("Menlo", FontStyle.NORMAL)
        ?: FontMgr.default.matchFamilyStyle("Courier New", FontStyle.NORMAL)
        ?: regularTypeface
}

@Composable
actual fun SvgCanvas(
    svg: String,
    zoom: Float,
    resetKey: Int,
    darkTheme: Boolean,
    selectedNodeId: String?,
    onZoomChange: ((Float) -> Unit)?,
    onNodeClick: ((CanvasNodeInfo) -> Unit)?,
    onNodeConnect: ((sourceId: String, targetId: String) -> Unit)?,
    modifier: Modifier,
) {
    var pan by remember(svg, resetKey) { mutableStateOf(Offset.Zero) }
    var canvasSize by remember { mutableStateOf(IntSize.Zero) }
    var dragSourceNode by remember(svg, resetKey) { mutableStateOf<SvgNodeHitBox?>(null) }
    var dragCursorSvg by remember(svg, resetKey) { mutableStateOf<Offset?>(null) }
    var dragHoverTarget by remember(svg, resetKey) { mutableStateOf<SvgNodeHitBox?>(null) }

    val effectiveUserScale = zoom.coerceIn(0.25f, 5f)

    val bundle = remember(svg) {
        runCatching { parseSvgForSkiko(svg) }.getOrNull()
    }

    if (bundle == null) {
        Box(modifier = modifier, contentAlignment = Alignment.Center) {
            Text("Unable to parse SVG output")
        }
        return
    }

    fun screenToSvg(screenPos: Offset): Offset {
        val cw = canvasSize.width.toFloat().coerceAtLeast(1f)
        val ch = canvasSize.height.toFloat().coerceAtLeast(1f)
        val vb = bundle.dom.root?.viewBox
        val iw = vb?.width?.takeIf { it > 0f } ?: cw
        val ih = vb?.height?.takeIf { it > 0f } ?: ch
        val fitScale = minOf(cw / iw, ch / ih) * 0.94f
        val eff = fitScale * effectiveUserScale
        val dx = (cw - iw * eff) / 2f + pan.x
        val dy = (ch - ih * eff) / 2f + pan.y
        return Offset((screenPos.x - dx) / eff, (screenPos.y - dy) / eff)
    }

    Box(
        modifier = modifier
            .onSizeChanged { canvasSize = it }
            .pointerInput(svg, resetKey, effectiveUserScale, pan) {
                detectTapGestures { tapOffset ->
                    val svgPt = screenToSvg(tapOffset)
                    val hit = bundle.nodes.lastOrNull { it.contains(svgPt.x, svgPt.y) }
                    if (hit != null) {
                        onNodeClick?.invoke(CanvasNodeInfo(hit.id, hit.label, hit.fillHex))
                    }
                }
            }
            .pointerInput(svg, resetKey, effectiveUserScale) {
                detectDragGestures(
                    onDragStart = { startOffset ->
                        val svgPt = screenToSvg(startOffset)
                        val hit = bundle.nodes.lastOrNull { it.contains(svgPt.x, svgPt.y) }
                        if (hit != null && onNodeConnect != null) {
                            dragSourceNode = hit
                            dragCursorSvg = svgPt
                            dragHoverTarget = null
                        } else {
                            dragSourceNode = null
                            dragCursorSvg = null
                            dragHoverTarget = null
                        }
                    },
                    onDrag = { change, dragAmount ->
                        change.consume()
                        val src = dragSourceNode
                        if (src != null) {
                            val svgPt = screenToSvg(change.position)
                            dragCursorSvg = svgPt
                            dragHoverTarget = bundle.nodes.lastOrNull {
                                it.id != src.id && it.contains(svgPt.x, svgPt.y)
                            }
                        } else {
                            pan += dragAmount
                        }
                    },
                    onDragEnd = {
                        val src = dragSourceNode
                        val dst = dragHoverTarget
                        if (src != null && dst != null && src.id != dst.id) {
                            onNodeConnect?.invoke(src.id, dst.id)
                        }
                        dragSourceNode = null
                        dragCursorSvg = null
                        dragHoverTarget = null
                    },
                    onDragCancel = {
                        dragSourceNode = null
                        dragCursorSvg = null
                        dragHoverTarget = null
                    },
                )
            },
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            drawIntoCanvas { canvas ->
                renderSvgBundleToSkiaCanvas(
                    skiaCanvas = canvas.skiaCanvas,
                    bundle = bundle,
                    containerW = size.width.coerceAtLeast(1f),
                    containerH = size.height.coerceAtLeast(1f),
                    scale = effectiveUserScale,
                    panX = pan.x,
                    panY = pan.y,
                    selectedNodeId = selectedNodeId,
                    darkTheme = darkTheme,
                    dragSource = dragSourceNode,
                    dragCursorSvg = dragCursorSvg,
                    dragHoverTarget = dragHoverTarget,
                )
            }
        }
    }
}

internal fun renderSvgBundleToSkiaCanvas(
    skiaCanvas: org.jetbrains.skia.Canvas,
    bundle: ParsedSvgBundle,
    containerW: Float,
    containerH: Float,
    scale: Float = 1f,
    panX: Float = 0f,
    panY: Float = 0f,
    selectedNodeId: String? = null,
    darkTheme: Boolean = true,
    dragSource: SvgNodeHitBox? = null,
    dragCursorSvg: Offset? = null,
    dragHoverTarget: SvgNodeHitBox? = null,
) {
    val svgDom = bundle.dom
    val root = svgDom.root ?: return
    val vb = root.viewBox
    val intrinsicW = vb?.width?.takeIf { it > 0f } ?: containerW
    val intrinsicH = vb?.height?.takeIf { it > 0f } ?: containerH
    svgDom.setContainerSize(Point(intrinsicW, intrinsicH))

    val fitScale = minOf(containerW / intrinsicW, containerH / intrinsicH) * 0.94f
    val effectiveScale = fitScale * scale
    val dx = (containerW - intrinsicW * effectiveScale) / 2f + panX
    val dy = (containerH - intrinsicH * effectiveScale) / 2f + panY

    skiaCanvas.save()
    skiaCanvas.translate(dx, dy)
    skiaCanvas.scale(effectiveScale, effectiveScale)
    svgDom.render(skiaCanvas)
    renderSvgArrows(skiaCanvas, bundle.arrows)
    renderSvgTexts(skiaCanvas, bundle.texts, darkTheme, bundle.nodes)

    // Selection highlight ring
    if (selectedNodeId != null) {
        bundle.nodes.firstOrNull { it.id == selectedNodeId }?.let { node ->
            val selPaint = Paint().apply {
                color = 0xFF38BDF8.toInt()
                mode = PaintMode.STROKE
                strokeWidth = 2.5f
                isAntiAlias = true
            }
            try {
                skiaCanvas.drawRRect(
                    RRect.makeXYWH(node.x - 4f, node.y - 4f, node.w + 8f, node.h + 8f, 10f),
                    selPaint,
                )
            } finally {
                selPaint.close()
            }
        }
    }

    // Live drag-to-connect rubber-band arrow
    if (dragSource != null && dragCursorSvg != null) {
        val targetPt = dragHoverTarget?.let { Offset(it.cx, it.cy) } ?: dragCursorSvg
        if (dragHoverTarget != null) {
            val targetPaint = Paint().apply {
                color = 0xFF10B981.toInt()
                mode = PaintMode.STROKE
                strokeWidth = 3f
                isAntiAlias = true
            }
            try {
                skiaCanvas.drawRRect(
                    RRect.makeXYWH(
                        dragHoverTarget.x - 5f,
                        dragHoverTarget.y - 5f,
                        dragHoverTarget.w + 10f,
                        dragHoverTarget.h + 10f,
                        10f,
                    ),
                    targetPaint,
                )
            } finally {
                targetPaint.close()
            }
        }
        val linePaint = Paint().apply {
            color = if (dragHoverTarget != null) 0xFF10B981.toInt() else 0xFF38BDF8.toInt()
            mode = PaintMode.STROKE
            strokeWidth = 2.5f
            isAntiAlias = true
            pathEffect = PathEffect.makeDash(floatArrayOf(8f, 5f), 0f)
        }
        val headPaint = Paint().apply {
            color = linePaint.color
            mode = PaintMode.STROKE
            strokeWidth = 2.5f
            isAntiAlias = true
        }
        try {
            skiaCanvas.drawLine(dragSource.cx, dragSource.cy, targetPt.x, targetPt.y, linePaint)
            val angle = atan2((targetPt.y - dragSource.cy).toDouble(), (targetPt.x - dragSource.cx).toDouble())
            val headLen = 11.0
            val a1 = angle - Math.PI / 6.0
            val a2 = angle + Math.PI / 6.0
            skiaCanvas.drawLine(
                targetPt.x,
                targetPt.y,
                (targetPt.x - headLen * cos(a1)).toFloat(),
                (targetPt.y - headLen * sin(a1)).toFloat(),
                headPaint,
            )
            skiaCanvas.drawLine(
                targetPt.x,
                targetPt.y,
                (targetPt.x - headLen * cos(a2)).toFloat(),
                (targetPt.y - headLen * sin(a2)).toFloat(),
                headPaint,
            )
        } finally {
            linePaint.close()
            headPaint.close()
        }
    }

    skiaCanvas.restore()
}

private fun renderSvgArrows(skiaCanvas: org.jetbrains.skia.Canvas, arrows: List<SvgArrowHead>) {
    if (arrows.isEmpty()) return
    val fillPaint = Paint().apply {
        mode = PaintMode.FILL
        isAntiAlias = true
    }
    val strokePaint = Paint().apply {
        mode = PaintMode.STROKE
        strokeWidth = 1.6f
        isAntiAlias = true
    }
    try {
        for (a in arrows) {
            val len = a.size
            val halfW = a.size * 0.45f
            val cosA = cos(a.angleRad.toDouble()).toFloat()
            val sinA = sin(a.angleRad.toDouble()).toFloat()
            val baseX = a.tipX - len * cosA
            val baseY = a.tipY - len * sinA
            val lx = baseX - halfW * sinA
            val ly = baseY + halfW * cosA
            val rx = baseX + halfW * sinA
            val ry = baseY - halfW * cosA

            val pb = PathBuilder()
            val path = try {
                pb.moveTo(a.tipX, a.tipY)
                pb.lineTo(lx, ly)
                pb.lineTo(rx, ry)
                pb.closePath()
                pb.detach()
            } finally {
                pb.close()
            }
            try {
                if (a.hollow) {
                    fillPaint.color = 0xFF0F172A.toInt()
                    skiaCanvas.drawPath(path, fillPaint)
                    strokePaint.color = a.colorArgb
                    skiaCanvas.drawPath(path, strokePaint)
                } else {
                    fillPaint.color = a.colorArgb
                    skiaCanvas.drawPath(path, fillPaint)
                }
            } finally {
                path.close()
            }
        }
    } finally {
        fillPaint.close()
        strokePaint.close()
    }
}

private fun renderSvgTexts(
    skiaCanvas: org.jetbrains.skia.Canvas,
    texts: List<SvgTextItem>,
    darkTheme: Boolean = true,
    nodes: List<SvgNodeHitBox> = emptyList(),
) {
    if (texts.isEmpty()) return
    val paint = Paint().apply { isAntiAlias = true }
    try {
        for (item in texts) {
            if (item.text.isEmpty()) continue
            val typeface = when {
                item.monospace -> monoTypeface
                item.bold -> boldTypeface
                else -> regularTypeface
            }
            val font = Font(typeface, item.fontSize)
            try {
                val baseRgb = item.fillArgb and 0x00FFFFFF
                val r = (baseRgb shr 16) and 0xFF
                val g = (baseRgb shr 8) and 0xFF
                val b = baseRgb and 0xFF
                val isVeryLight = (r + g + b) > 640
                val insideNode = nodes.any { it.contains(item.x + item.tx, item.y + item.ty) }
                val effectiveArgb = if (!darkTheme && isVeryLight && !insideNode) {
                    (item.fillArgb and 0xFF000000.toInt()) or 0x0F172A
                } else {
                    item.fillArgb
                }
                val alpha = (((effectiveArgb ushr 24) and 0xFF) * item.opacity).toInt().coerceIn(0, 255)
                paint.color = (alpha shl 24) or (effectiveArgb and 0x00FFFFFF)

                val textWidth = font.measureTextWidth(item.text, paint)
                val drawX = when (item.anchor) {
                    "middle" -> item.x - textWidth / 2f
                    "end" -> item.x - textWidth
                    else -> item.x
                }

                val metrics = font.metrics
                val drawY = when (item.baseline) {
                    "central", "middle" -> item.y - (metrics.ascent + metrics.descent) / 2f
                    "hanging", "text-before-edge" -> item.y - metrics.ascent
                    "text-after-edge" -> item.y - metrics.descent
                    else -> item.y
                }

                val needsTransform = item.tx != 0f || item.ty != 0f || item.rotateDeg != 0f
                if (needsTransform) {
                    skiaCanvas.save()
                    if (item.tx != 0f || item.ty != 0f) {
                        skiaCanvas.translate(item.tx, item.ty)
                    }
                    if (item.rotateDeg != 0f) {
                        skiaCanvas.rotate(item.rotateDeg, item.rotateCx, item.rotateCy)
                    }
                }
                skiaCanvas.drawString(item.text, drawX, drawY, font, paint)
                if (needsTransform) {
                    skiaCanvas.restore()
                }
            } finally {
                font.close()
            }
        }
    } finally {
        paint.close()
    }
}

internal fun parseSvgForSkiko(svg: String): ParsedSvgBundle {
    val cssRules = extractCssClassRules(svg)
    val inlinedSvg = inlineCssClassesForSkiko(svg, cssRules)
    val dom = SVGDOM(Data.makeFromBytes(inlinedSvg.encodeToByteArray()))
    val (texts, nodes, arrows) = extractSvgTextsNodesAndArrows(svg, cssRules)
    return ParsedSvgBundle(dom = dom, texts = texts, nodes = nodes, arrows = arrows)
}

private val styleBlockRegex = Regex("<style[^>]*>(.*?)</style>", setOf(RegexOption.DOT_MATCHES_ALL, RegexOption.IGNORE_CASE))
private val cssRuleRegex = Regex("([^{}]+)\\{([^{}]+)\\}")

private fun extractCssClassRules(svg: String): Map<String, Map<String, String>> {
    val result = mutableMapOf<String, MutableMap<String, String>>()
    for (styleMatch in styleBlockRegex.findAll(svg)) {
        val css = styleMatch.groupValues[1]
            .replace(Regex("/\\*.*?\\*/", RegexOption.DOT_MATCHES_ALL), "")
        for (rule in cssRuleRegex.findAll(css)) {
            val selectors = rule.groupValues[1].split(",")
            val decls = parseStyleDeclarations(rule.groupValues[2])
            if (decls.isEmpty()) continue
            for (rawSel in selectors) {
                val sel = rawSel.trim()
                if (sel.startsWith(".") && !sel.contains(" ") && !sel.contains(":")) {
                    val cls = sel.substring(1)
                    result.getOrPut(cls) { mutableMapOf() }.putAll(decls)
                }
            }
        }
    }
    return result
}

private fun parseStyleDeclarations(styleStr: String): Map<String, String> {
    val map = mutableMapOf<String, String>()
    for (part in styleStr.split(";")) {
        val idx = part.indexOf(':')
        if (idx <= 0) continue
        val key = part.substring(0, idx).trim().lowercase()
        val value = part.substring(idx + 1).trim()
        if (key.isNotEmpty() && value.isNotEmpty()) {
            map[key] = value
        }
    }
    return map
}

private val skikoInlineProps = setOf(
    "fill", "fill-opacity", "stroke", "stroke-width", "stroke-opacity",
    "stroke-dasharray", "stroke-linecap", "stroke-linejoin", "opacity",
)

private val classTagRegex = Regex("<([a-zA-Z0-9:_-]+)([^>]*\\bclass=\"([^\"]+)\"[^>]*)>")

private fun inlineCssClassesForSkiko(svg: String, cssRules: Map<String, Map<String, String>>): String {
    if (cssRules.isEmpty()) return svg
    return classTagRegex.replace(svg) { m ->
        val tag = m.groupValues[1]
        val rawAttrs = m.groupValues[2]
        val isSelfClosing = rawAttrs.trimEnd().endsWith("/")
        val cleanAttrs = if (isSelfClosing) rawAttrs.trimEnd().dropLast(1) else rawAttrs
        val classes = m.groupValues[3].split(Regex("\\s+")).filter { it.isNotEmpty() }
        val extra = StringBuilder()
        for (cls in classes) {
            val props = cssRules[cls] ?: continue
            for ((k, v) in props) {
                if (k in skikoInlineProps && !v.contains("var(") && !cleanAttrs.contains(Regex("\\b$k\\s*="))) {
                    val normalizedVal = if ((k == "fill" || k == "stroke") && v.equals("transparent", ignoreCase = true)) {
                        "none"
                    } else {
                        v.replace("\"", "'")
                    }
                    extra.append(" ").append(k).append("=\"").append(normalizedVal).append("\"")
                }
            }
        }
        if (extra.isEmpty()) m.value else {
            val close = if (isSelfClosing) " />" else ">"
            "<$tag$cleanAttrs$extra$close"
        }
    }
}

private fun extractSvgTextsNodesAndArrows(
    svg: String,
    cssRules: Map<String, Map<String, String>>,
): Triple<List<SvgTextItem>, List<SvgNodeHitBox>, List<SvgArrowHead>> {
    val factory = DocumentBuilderFactory.newInstance().apply {
        isNamespaceAware = false
        try { setFeature("http://apache.org/xml/features/disallow-doctype-decl", true) } catch (_: Exception) {}
        try { setFeature("http://xml.org/sax/features/external-general-entities", false) } catch (_: Exception) {}
        try { setFeature("http://xml.org/sax/features/external-parameter-entities", false) } catch (_: Exception) {}
    }
    val doc = runCatching {
        factory.newDocumentBuilder().parse(ByteArrayInputStream(svg.encodeToByteArray()))
    }.getOrNull() ?: return Triple(emptyList(), emptyList(), emptyList())

    val texts = mutableListOf<SvgTextItem>()
    val nodes = mutableListOf<SvgNodeHitBox>()
    val arrows = mutableListOf<SvgArrowHead>()
    walkNode(
        node = doc.documentElement,
        isRoot = true,
        cssRules = cssRules,
        inheritedFill = 0xFFE2E8F0.toInt(),
        inheritedFontSize = 13f,
        inheritedBold = false,
        inheritedItalic = false,
        inheritedMono = false,
        inheritedAnchor = "start",
        inheritedBaseline = "alphabetic",
        inheritedOpacity = 1f,
        tx = 0f,
        ty = 0f,
        rotateDeg = 0f,
        rotateCx = 0f,
        rotateCy = 0f,
        out = texts,
        nodesOut = nodes,
        arrowsOut = arrows,
    )
    return Triple(texts, nodes, arrows)
}

private fun extractElementEndpoints(el: Element, tag: String, tx: Float, ty: Float): Pair<Pair<Float, Float>, Pair<Float, Float>>? {
    return when (tag) {
        "line" -> {
            val x1 = (el.getAttribute("x1").toFloatOrNull() ?: return null) + tx
            val y1 = (el.getAttribute("y1").toFloatOrNull() ?: return null) + ty
            val x2 = (el.getAttribute("x2").toFloatOrNull() ?: return null) + tx
            val y2 = (el.getAttribute("y2").toFloatOrNull() ?: return null) + ty
            Pair(x1 to y1, x2 to y2)
        }
        "polyline" -> {
            val nums = Regex("[-0-9.]+").findAll(el.getAttribute("points"))
                .mapNotNull { it.value.toFloatOrNull() }.toList()
            if (nums.size < 4) return null
            val n = nums.size
            Pair((nums[n - 4] + tx) to (nums[n - 3] + ty), (nums[n - 2] + tx) to (nums[n - 1] + ty))
        }
        "path" -> {
            val d = el.getAttribute("d")
            if (d.isBlank()) return null
            val tokens = Regex("[MmLlHhVvCcQqSsTtAaZz]|-?[0-9]+(?:\\.[0-9]+)?").findAll(d).map { it.value }.toList()
            var i = 0
            var cx = 0f
            var cy = 0f
            var prevX = 0f
            var prevY = 0f
            var cmd = ' '
            var hasSeg = false
            fun nextF(): Float? = tokens.getOrNull(i++)?.toFloatOrNull()
            while (i < tokens.size) {
                val tok = tokens[i]
                if (tok.length == 1 && tok[0].isLetter()) {
                    cmd = tok[0]
                    i++
                    if (cmd == 'Z' || cmd == 'z') continue
                }
                when (cmd) {
                    'M' -> { cx = nextF() ?: break; cy = nextF() ?: break; cmd = 'L' }
                    'm' -> { cx += nextF() ?: break; cy += nextF() ?: break; cmd = 'l' }
                    'L' -> { prevX = cx; prevY = cy; cx = nextF() ?: break; cy = nextF() ?: break; hasSeg = true }
                    'l' -> { prevX = cx; prevY = cy; cx += nextF() ?: break; cy += nextF() ?: break; hasSeg = true }
                    'H' -> { prevX = cx; prevY = cy; cx = nextF() ?: break; hasSeg = true }
                    'h' -> { prevX = cx; prevY = cy; cx += nextF() ?: break; hasSeg = true }
                    'V' -> { prevX = cx; prevY = cy; cy = nextF() ?: break; hasSeg = true }
                    'v' -> { prevX = cx; prevY = cy; cy += nextF() ?: break; hasSeg = true }
                    'C' -> {
                        nextF() ?: break; nextF() ?: break
                        val x2 = nextF() ?: break; val y2 = nextF() ?: break
                        val x = nextF() ?: break; val y = nextF() ?: break
                        prevX = x2; prevY = y2; cx = x; cy = y; hasSeg = true
                    }
                    'c' -> {
                        nextF() ?: break; nextF() ?: break
                        val dx2 = nextF() ?: break; val dy2 = nextF() ?: break
                        val dx = nextF() ?: break; val dy = nextF() ?: break
                        prevX = cx + dx2; prevY = cy + dy2; cx += dx; cy += dy; hasSeg = true
                    }
                    'Q', 'S' -> {
                        val x1 = nextF() ?: break; val y1 = nextF() ?: break
                        val x = nextF() ?: break; val y = nextF() ?: break
                        prevX = x1; prevY = y1; cx = x; cy = y; hasSeg = true
                    }
                    'q', 's' -> {
                        val dx1 = nextF() ?: break; val dy1 = nextF() ?: break
                        val dx = nextF() ?: break; val dy = nextF() ?: break
                        prevX = cx + dx1; prevY = cy + dy1; cx += dx; cy += dy; hasSeg = true
                    }
                    'A' -> {
                        var skipOk = true
                        for (k in 0 until 5) { if (nextF() == null) skipOk = false }
                        if (!skipOk) break
                        prevX = cx; prevY = cy; cx = nextF() ?: break; cy = nextF() ?: break; hasSeg = true
                    }
                    'a' -> {
                        var skipOk = true
                        for (k in 0 until 5) { if (nextF() == null) skipOk = false }
                        if (!skipOk) break
                        prevX = cx; prevY = cy; cx += nextF() ?: break; cy += nextF() ?: break; hasSeg = true
                    }
                    else -> i++
                }
            }
            if (!hasSeg) return null
            Pair((prevX + tx) to (prevY + ty), (cx + tx) to (cy + ty))
        }
        else -> null
    }
}

private fun extractGroupHitBox(el: Element, tx: Float, ty: Float): SvgNodeHitBox? {
    val dataNodeId = el.getAttribute("data-node-id").takeIf { it.isNotBlank() }
    val idAttr = el.getAttribute("id").takeIf { it.startsWith("node-") }?.removePrefix("node-")
    val nodeId = dataNodeId ?: idAttr ?: return null

    var minX = Float.POSITIVE_INFINITY
    var minY = Float.POSITIVE_INFINITY
    var maxX = Float.NEGATIVE_INFINITY
    var maxY = Float.NEGATIVE_INFINITY
    var fillHex: String? = null
    val labelParts = mutableListOf<String>()

    fun expand(x0: Float, y0: Float, x1: Float, y1: Float) {
        if (x0 < minX) minX = x0
        if (y0 < minY) minY = y0
        if (x1 > maxX) maxX = x1
        if (y1 > maxY) maxY = y1
    }

    val children = el.childNodes
    for (i in 0 until children.length) {
        val c = children.item(i)
        if (c.nodeType != Node.ELEMENT_NODE) continue
        val child = c as Element
        val tag = child.tagName.lowercase()
        val f = child.getAttribute("fill")
        if (fillHex == null && f.startsWith("#")) fillHex = f
        when (tag) {
            "rect" -> {
                val x = child.getAttribute("x").toFloatOrNull() ?: continue
                val y = child.getAttribute("y").toFloatOrNull() ?: continue
                val w = child.getAttribute("width").toFloatOrNull() ?: continue
                val h = child.getAttribute("height").toFloatOrNull() ?: continue
                expand(x + tx, y + ty, x + w + tx, y + h + ty)
            }
            "circle" -> {
                val cx = child.getAttribute("cx").toFloatOrNull() ?: continue
                val cy = child.getAttribute("cy").toFloatOrNull() ?: continue
                val r = child.getAttribute("r").toFloatOrNull() ?: continue
                expand(cx - r + tx, cy - r + ty, cx + r + tx, cy + r + ty)
            }
            "ellipse" -> {
                val cx = child.getAttribute("cx").toFloatOrNull() ?: continue
                val cy = child.getAttribute("cy").toFloatOrNull() ?: continue
                val rx = child.getAttribute("rx").toFloatOrNull() ?: continue
                val ry = child.getAttribute("ry").toFloatOrNull() ?: continue
                expand(cx - rx + tx, cy - ry + ty, cx + rx + tx, cy + ry + ty)
            }
            "polygon" -> {
                val pts = Regex("[-0-9.]+").findAll(child.getAttribute("points"))
                    .mapNotNull { it.value.toFloatOrNull() }.toList()
                var idx = 0
                while (idx + 1 < pts.size) {
                    expand(pts[idx] + tx, pts[idx + 1] + ty, pts[idx] + tx, pts[idx + 1] + ty)
                    idx += 2
                }
            }
            "path" -> {
                val nums = Regex("[-0-9.]+").findAll(child.getAttribute("d"))
                    .mapNotNull { it.value.toFloatOrNull() }.toList()
                var idx = 0
                while (idx + 1 < nums.size) {
                    val px = nums[idx]
                    val py = nums[idx + 1]
                    if (px in -2000f..10000f && py in -2000f..10000f) {
                        expand(px + tx, py + ty, px + tx, py + ty)
                    }
                    idx += 2
                }
            }
            "text" -> {
                val t = child.textContent.orEmpty().trim()
                if (t.isNotEmpty()) labelParts.add(t)
            }
        }
    }

    if (!minX.isFinite() || !minY.isFinite() || maxX <= minX || maxY <= minY) return null
    val label = labelParts.joinToString(" ").ifBlank { nodeId }
    return SvgNodeHitBox(
        id = nodeId,
        label = label,
        fillHex = fillHex,
        x = minX,
        y = minY,
        w = maxX - minX,
        h = maxY - minY,
    )
}

private fun walkNode(
    node: Node,
    isRoot: Boolean,
    cssRules: Map<String, Map<String, String>>,
    inheritedFill: Int,
    inheritedFontSize: Float,
    inheritedBold: Boolean,
    inheritedItalic: Boolean,
    inheritedMono: Boolean,
    inheritedAnchor: String,
    inheritedBaseline: String,
    inheritedOpacity: Float,
    tx: Float,
    ty: Float,
    rotateDeg: Float,
    rotateCx: Float,
    rotateCy: Float,
    out: MutableList<SvgTextItem>,
    nodesOut: MutableList<SvgNodeHitBox>,
    arrowsOut: MutableList<SvgArrowHead>,
) {
    if (node.nodeType != Node.ELEMENT_NODE) return
    val el = node as Element
    val tag = el.tagName.lowercase()
    if (tag == "defs" || tag == "style" || tag == "title" || tag == "desc") return

    val resolved = resolveElementProps(el, cssRules)
    if (resolved["display"]?.equals("none", ignoreCase = true) == true ||
        resolved["visibility"]?.equals("hidden", ignoreCase = true) == true
    ) {
        return
    }

    val fill = resolved["fill"]?.let { parseSvgColor(it) } ?: inheritedFill
    val fontSize = resolved["font-size"]?.let { parsePx(it) } ?: inheritedFontSize
    val bold = resolved["font-weight"]?.let { isBoldWeight(it) } ?: inheritedBold
    val italic = resolved["font-style"]?.let { it.equals("italic", ignoreCase = true) } ?: inheritedItalic
    val mono = resolved["font-family"]?.let { it.contains("mono", ignoreCase = true) || it.contains("courier", ignoreCase = true) } ?: inheritedMono
    val anchor = resolved["text-anchor"]?.lowercase() ?: inheritedAnchor
    val baseline = resolved["dominant-baseline"]?.lowercase() ?: inheritedBaseline
    val opacity = (resolved["opacity"]?.toFloatOrNull() ?: 1f) * inheritedOpacity

    var curTx = tx
    var curTy = ty
    var curRot = rotateDeg
    var curRcx = rotateCx
    var curRcy = rotateCy
    if (tag == "svg" && !isRoot) {
        curTx += el.getAttribute("x").toFloatOrNull() ?: 0f
        curTy += el.getAttribute("y").toFloatOrNull() ?: 0f
    }
    val transformAttr = el.getAttribute("transform")
    if (transformAttr.isNotBlank()) {
        Regex("translate\\(([^)]+)\\)").find(transformAttr)?.let { m ->
            val nums = m.groupValues[1].trim().split(Regex("[\\s,]+")).mapNotNull { it.toFloatOrNull() }
            if (nums.isNotEmpty()) curTx += nums[0]
            if (nums.size >= 2) curTy += nums[1]
        }
        Regex("rotate\\(([^)]+)\\)").find(transformAttr)?.let { m ->
            val nums = m.groupValues[1].trim().split(Regex("[\\s,]+")).mapNotNull { it.toFloatOrNull() }
            if (nums.isNotEmpty()) curRot += nums[0]
            if (nums.size >= 3) {
                curRcx = nums[1]
                curRcy = nums[2]
            }
        }
    }

    if (tag == "g") {
        extractGroupHitBox(el, curTx, curTy)?.let { nodesOut.add(it) }
    }

    if (tag == "path" || tag == "line" || tag == "polyline") {
        val markerEnd = el.getAttribute("marker-end").ifBlank { resolved["marker-end"].orEmpty() }
        if (markerEnd.contains("url(")) {
            extractElementEndpoints(el, tag, curTx, curTy)?.let { (p0, p1) ->
                val dx = p1.first - p0.first
                val dy = p1.second - p0.second
                if (dx * dx + dy * dy > 0.25f) {
                    val strokeColor = resolved["stroke"]?.let { parseSvgColor(it) } ?: 0xFF94A3B8.toInt()
                    val hollow = markerEnd.contains("inheritance", ignoreCase = true) ||
                        markerEnd.contains("open", ignoreCase = true)
                    arrowsOut.add(
                        SvgArrowHead(
                            tipX = p1.first,
                            tipY = p1.second,
                            angleRad = atan2(dy.toDouble(), dx.toDouble()).toFloat(),
                            colorArgb = strokeColor,
                            hollow = hollow,
                        ),
                    )
                }
            }
        }
    }

    if (tag == "text") {
        val baseX = el.getAttribute("x").toFloatOrNull() ?: 0f
        val baseY = el.getAttribute("y").toFloatOrNull() ?: 0f
        val baseDy = parseDy(el.getAttribute("dy"), fontSize)

        val children = el.childNodes
        var hasTspan = false
        for (i in 0 until children.length) {
            val c = children.item(i)
            if (c.nodeType == Node.ELEMENT_NODE && (c as Element).tagName.equals("tspan", ignoreCase = true)) {
                hasTspan = true
                break
            }
        }

        if (!hasTspan) {
            val content = el.textContent.orEmpty().trim()
            if (content.isNotEmpty()) {
                out.add(
                    SvgTextItem(
                        text = content,
                        x = baseX,
                        y = baseY + baseDy,
                        fillArgb = fill,
                        fontSize = fontSize,
                        bold = bold,
                        italic = italic,
                        monospace = mono,
                        anchor = anchor,
                        baseline = baseline,
                        opacity = opacity,
                        tx = curTx,
                        ty = curTy,
                        rotateDeg = curRot,
                        rotateCx = curRcx,
                        rotateCy = curRcy,
                    ),
                )
            }
        } else {
            var curY = baseY + baseDy
            for (i in 0 until children.length) {
                val c = children.item(i)
                if (c.nodeType == Node.ELEMENT_NODE && c is Element && c.tagName.equals("tspan", ignoreCase = true)) {
                    val tspan = c
                    val tProps = resolveElementProps(tspan, cssRules)
                    val tFontSize = tProps["font-size"]?.let { parsePx(it) } ?: fontSize
                    val tFill = tProps["fill"]?.let { parseSvgColor(it) } ?: fill
                    val tBold = tProps["font-weight"]?.let { isBoldWeight(it) } ?: bold
                    val tX = tspan.getAttribute("x").toFloatOrNull() ?: baseX
                    val yAttr = tspan.getAttribute("y").toFloatOrNull()
                    val dy = parseDy(tspan.getAttribute("dy"), tFontSize)
                    curY = if (yAttr != null) yAttr + dy else curY + dy
                    val content = tspan.textContent.orEmpty().trim()
                    if (content.isNotEmpty()) {
                        out.add(
                            SvgTextItem(
                                text = content,
                                x = tX,
                                y = curY,
                                fillArgb = tFill,
                                fontSize = tFontSize,
                                bold = tBold,
                                italic = italic,
                                monospace = mono,
                                anchor = tProps["text-anchor"]?.lowercase() ?: anchor,
                                baseline = tProps["dominant-baseline"]?.lowercase() ?: baseline,
                                opacity = opacity,
                                tx = curTx,
                                ty = curTy,
                                rotateDeg = curRot,
                                rotateCx = curRcx,
                                rotateCy = curRcy,
                            ),
                        )
                    }
                }
            }
        }
        return
    }

    val children = el.childNodes
    for (i in 0 until children.length) {
        walkNode(
            node = children.item(i),
            isRoot = false,
            cssRules = cssRules,
            inheritedFill = fill,
            inheritedFontSize = fontSize,
            inheritedBold = bold,
            inheritedItalic = italic,
            inheritedMono = mono,
            inheritedAnchor = anchor,
            inheritedBaseline = baseline,
            inheritedOpacity = opacity,
            tx = curTx,
            ty = curTy,
            rotateDeg = curRot,
            rotateCx = curRcx,
            rotateCy = curRcy,
            out = out,
            nodesOut = nodesOut,
            arrowsOut = arrowsOut,
        )
    }
}

private fun resolveElementProps(el: Element, cssRules: Map<String, Map<String, String>>): Map<String, String> {
    val map = mutableMapOf<String, String>()
    val classAttr = el.getAttribute("class")
    if (classAttr.isNotBlank()) {
        for (cls in classAttr.split(Regex("\\s+"))) {
            cssRules[cls]?.let { map.putAll(it) }
        }
    }
    val styleAttr = el.getAttribute("style")
    if (styleAttr.isNotBlank()) {
        map.putAll(parseStyleDeclarations(styleAttr))
    }
    for (attr in listOf("display", "visibility", "fill", "stroke", "marker-end", "marker-start", "font-size", "font-weight", "font-style", "font-family", "text-anchor", "dominant-baseline", "opacity")) {
        val v = el.getAttribute(attr)
        if (v.isNotBlank()) map[attr] = v
    }
    return map
}

private fun parsePx(raw: String): Float? =
    raw.trim().removeSuffix("px").removeSuffix("pt").toFloatOrNull()

private fun parseDy(raw: String, fontSize: Float): Float {
    val s = raw.trim()
    if (s.isEmpty()) return 0f
    return when {
        s.endsWith("em") -> (s.removeSuffix("em").toFloatOrNull() ?: 0f) * fontSize
        s.endsWith("px") -> s.removeSuffix("px").toFloatOrNull() ?: 0f
        else -> s.toFloatOrNull() ?: 0f
    }
}

private fun isBoldWeight(raw: String): Boolean {
    val s = raw.trim().lowercase()
    if (s == "bold" || s == "bolder") return true
    val num = s.toIntOrNull() ?: return false
    return num >= 600
}

private fun parseSvgColor(raw: String): Int? {
    val s = raw.trim().lowercase()
    if (s == "none" || s == "transparent") return 0x00000000
    if (s == "white") return 0xFFFFFFFF.toInt()
    if (s == "black") return 0xFF000000.toInt()
    if (s.startsWith("#")) {
        val hex = s.substring(1)
        return when (hex.length) {
            3 -> {
                val r = hex[0].digitToIntOrNull(16)?.let { it * 17 } ?: return null
                val g = hex[1].digitToIntOrNull(16)?.let { it * 17 } ?: return null
                val b = hex[2].digitToIntOrNull(16)?.let { it * 17 } ?: return null
                (0xFF shl 24) or (r shl 16) or (g shl 8) or b
            }
            6 -> {
                val rgb = hex.toIntOrNull(16) ?: return null
                (0xFF shl 24) or rgb
            }
            8 -> {
                val rgba = hex.toLongOrNull(16) ?: return null
                val r = ((rgba shr 24) and 0xFF).toInt()
                val g = ((rgba shr 16) and 0xFF).toInt()
                val b = ((rgba shr 8) and 0xFF).toInt()
                val a = (rgba and 0xFF).toInt()
                (a shl 24) or (r shl 16) or (g shl 8) or b
            }
            else -> null
        }
    }
    if (s.startsWith("rgb")) {
        val nums = Regex("[0-9.]+").findAll(s).mapNotNull { it.value.toFloatOrNull() }.toList()
        if (nums.size >= 3) {
            val r = nums[0].toInt().coerceIn(0, 255)
            val g = nums[1].toInt().coerceIn(0, 255)
            val b = nums[2].toInt().coerceIn(0, 255)
            val a = if (nums.size >= 4) (nums[3] * 255f).toInt().coerceIn(0, 255) else 255
            return (a shl 24) or (r shl 16) or (g shl 8) or b
        }
    }
    return null
}
