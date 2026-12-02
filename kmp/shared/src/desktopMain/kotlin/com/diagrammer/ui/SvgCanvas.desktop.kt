package com.diagrammer.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTransformGestures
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
import org.jetbrains.skia.Data
import org.jetbrains.skia.Font
import org.jetbrains.skia.FontMgr
import org.jetbrains.skia.FontStyle
import org.jetbrains.skia.Paint
import org.jetbrains.skia.Point
import org.jetbrains.skia.Typeface
import org.jetbrains.skia.svg.SVGDOM
import org.w3c.dom.Element
import org.w3c.dom.Node
import java.io.ByteArrayInputStream
import javax.xml.parsers.DocumentBuilderFactory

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

internal data class ParsedSvgBundle(
    val dom: SVGDOM,
    val texts: List<SvgTextItem>,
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
    onZoomChange: ((Float) -> Unit)?,
    modifier: Modifier,
) {
    var localScale by remember(svg, resetKey) { mutableStateOf(1f) }
    var pan by remember(svg, resetKey) { mutableStateOf(Offset.Zero) }
    val effectiveUserScale = (zoom * localScale).coerceIn(0.2f, 6f)

    val bundle = remember(svg) {
        runCatching { parseSvgForSkiko(svg) }.getOrNull()
    }

    if (bundle == null) {
        Box(modifier = modifier, contentAlignment = Alignment.Center) {
            Text("Unable to parse SVG output")
        }
        return
    }

    Box(
        modifier = modifier.pointerInput(svg, resetKey) {
            detectTransformGestures { _, panChange, zoomChange, _ ->
                if (zoomChange != 1f) {
                    if (onZoomChange != null) {
                        onZoomChange((zoom * zoomChange).coerceIn(0.25f, 5f))
                    } else {
                        localScale = (localScale * zoomChange).coerceIn(0.25f, 5f)
                    }
                }
                pan += panChange
            }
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
    renderSvgTexts(skiaCanvas, bundle.texts)
    skiaCanvas.restore()
}

private fun renderSvgTexts(skiaCanvas: org.jetbrains.skia.Canvas, texts: List<SvgTextItem>) {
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
                val alpha = (((item.fillArgb ushr 24) and 0xFF) * item.opacity).toInt().coerceIn(0, 255)
                paint.color = (alpha shl 24) or (item.fillArgb and 0x00FFFFFF)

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
    val texts = extractSvgTexts(svg, cssRules)
    return ParsedSvgBundle(dom = dom, texts = texts)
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

private fun extractSvgTexts(svg: String, cssRules: Map<String, Map<String, String>>): List<SvgTextItem> {
    val factory = DocumentBuilderFactory.newInstance().apply {
        isNamespaceAware = false
        try { setFeature("http://apache.org/xml/features/disallow-doctype-decl", true) } catch (_: Exception) {}
        try { setFeature("http://xml.org/sax/features/external-general-entities", false) } catch (_: Exception) {}
        try { setFeature("http://xml.org/sax/features/external-parameter-entities", false) } catch (_: Exception) {}
    }
    val doc = runCatching {
        factory.newDocumentBuilder().parse(ByteArrayInputStream(svg.encodeToByteArray()))
    }.getOrNull() ?: return emptyList()

    val out = mutableListOf<SvgTextItem>()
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
        out = out,
    )
    return out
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
    for (attr in listOf("display", "visibility", "fill", "font-size", "font-weight", "font-style", "font-family", "text-anchor", "dominant-baseline", "opacity")) {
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
