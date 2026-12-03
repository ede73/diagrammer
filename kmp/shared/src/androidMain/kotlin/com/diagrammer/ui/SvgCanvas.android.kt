package com.diagrammer.ui

import android.graphics.Color as AndroidColor
import android.graphics.DashPathEffect
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.sp
import org.w3c.dom.Element
import org.w3c.dom.Node
import java.io.ByteArrayInputStream
import javax.xml.parsers.DocumentBuilderFactory
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.sin

private data class AndroidNodeHitbox(
    val info: CanvasNodeInfo,
    val left: Float,
    val top: Float,
    val right: Float,
    val bottom: Float,
)

private data class AndroidSvgDoc(
    val root: Element,
    val vbX: Float,
    val vbY: Float,
    val vbW: Float,
    val vbH: Float,
    val cssRules: Map<String, Map<String, String>>,
    val hitboxes: List<AndroidNodeHitbox>,
)

private data class AndroidSvgStyle(
    val fill: Int? = AndroidColor.BLACK,
    val stroke: Int? = null,
    val strokeWidth: Float = 1.5f,
    val opacity: Float = 1f,
    val dashArray: FloatArray? = null,
    val fontSize: Float = 13f,
    val fontWeight: Int = Typeface.NORMAL,
    val textAnchor: Paint.Align = Paint.Align.LEFT,
)

private fun parseSvgColor(raw: String?, darkTheme: Boolean): Int? {
    val s = raw?.trim()?.lowercase() ?: return null
    if (s.isEmpty() || s == "none" || s == "transparent" || s.startsWith("url(")) return null
    val mapped = if (!darkTheme && (s == "#e2e8f0" || s == "#f8fafc")) "#0f172a" else s
    return runCatching {
        when {
            mapped.startsWith("#") && mapped.length == 4 -> {
                val r = mapped[1]
                val g = mapped[2]
                val b = mapped[3]
                AndroidColor.parseColor("#$r$r$g$g$b$b")
            }
            mapped.startsWith("#") -> AndroidColor.parseColor(mapped)
            mapped.startsWith("rgb(") -> {
                val nums = mapped.removePrefix("rgb(").removeSuffix(")").split(",").mapNotNull { it.trim().toIntOrNull() }
                if (nums.size >= 3) AndroidColor.rgb(nums[0], nums[1], nums[2]) else null
            }
            mapped.startsWith("rgba(") -> {
                val parts = mapped.removePrefix("rgba(").removeSuffix(")").split(",").map { it.trim() }
                if (parts.size >= 4) {
                    val r = parts[0].toIntOrNull() ?: 0
                    val g = parts[1].toIntOrNull() ?: 0
                    val b = parts[2].toIntOrNull() ?: 0
                    val a = ((parts[3].toFloatOrNull() ?: 1f) * 255f).toInt().coerceIn(0, 255)
                    AndroidColor.argb(a, r, g, b)
                } else null
            }
            else -> AndroidColor.parseColor(mapped)
        }
    }.getOrNull()
}

private fun parseCssBlocks(root: Element): Map<String, Map<String, String>> {
    val rules = mutableMapOf<String, MutableMap<String, String>>()
    val styles = root.getElementsByTagName("style")
    val ruleRegex = Regex("""([^{}]+)\{([^{}]+)\}""")
    for (i in 0 until styles.length) {
        val text = styles.item(i).textContent ?: continue
        for (m in ruleRegex.findAll(text)) {
            val selectors = m.groupValues[1].split(",")
            val decls = m.groupValues[2].split(";")
                .mapNotNull { d ->
                    val idx = d.indexOf(':')
                    if (idx > 0) d.substring(0, idx).trim().lowercase() to d.substring(idx + 1).trim() else null
                }
            for (sel in selectors) {
                val key = sel.trim()
                if (key.isNotEmpty()) {
                    val map = rules.getOrPut(key) { mutableMapOf() }
                    for ((k, v) in decls) map[k] = v
                }
            }
        }
    }
    return rules
}

private fun extractNodeHitboxes(root: Element): List<AndroidNodeHitbox> {
    val result = mutableListOf<AndroidNodeHitbox>()
    fun walk(el: Element) {
        val nodeId = el.getAttribute("data-node-id").trim().ifEmpty {
            val idAttr = el.getAttribute("id").trim()
            if (idAttr.startsWith("node-")) idAttr.removePrefix("node-") else ""
        }
        if (nodeId.isNotEmpty() && !nodeId.startsWith("group-")) {
            var minX = Float.POSITIVE_INFINITY
            var minY = Float.POSITIVE_INFINITY
            var maxX = Float.NEGATIVE_INFINITY
            var maxY = Float.NEGATIVE_INFINITY
            var labelText = ""
            var fillHex: String? = null
            fun scanShape(node: Element) {
                val f = node.getAttribute("fill").trim()
                if (fillHex == null && f.startsWith("#")) fillHex = f
                when (node.tagName.lowercase()) {
                    "rect", "svg" -> {
                        val x = node.getAttribute("x").toFloatOrNull()
                        val y = node.getAttribute("y").toFloatOrNull()
                        val w = node.getAttribute("width").replace("px", "").toFloatOrNull()
                        val h = node.getAttribute("height").replace("px", "").toFloatOrNull()
                        if (x != null && y != null && w != null && h != null) {
                            minX = minOf(minX, x); minY = minOf(minY, y)
                            maxX = maxOf(maxX, x + w); maxY = maxOf(maxY, y + h)
                        }
                    }
                    "circle" -> {
                        val cx = node.getAttribute("cx").toFloatOrNull()
                        val cy = node.getAttribute("cy").toFloatOrNull()
                        val r = node.getAttribute("r").toFloatOrNull()
                        if (cx != null && cy != null && r != null) {
                            minX = minOf(minX, cx - r); minY = minOf(minY, cy - r)
                            maxX = maxOf(maxX, cx + r); maxY = maxOf(maxY, cy + r)
                        }
                    }
                    "ellipse" -> {
                        val cx = node.getAttribute("cx").toFloatOrNull()
                        val cy = node.getAttribute("cy").toFloatOrNull()
                        val rx = node.getAttribute("rx").toFloatOrNull()
                        val ry = node.getAttribute("ry").toFloatOrNull()
                        if (cx != null && cy != null && rx != null && ry != null) {
                            minX = minOf(minX, cx - rx); minY = minOf(minY, cy - ry)
                            maxX = maxOf(maxX, cx + rx); maxY = maxOf(maxY, cy + ry)
                        }
                    }
                    "polygon" -> {
                        val nums = node.getAttribute("points").trim().split(Regex("""[\s,]+""")).mapNotNull { it.toFloatOrNull() }
                        var k = 0
                        while (k + 1 < nums.size) {
                            minX = minOf(minX, nums[k]); maxX = maxOf(maxX, nums[k])
                            minY = minOf(minY, nums[k + 1]); maxY = maxOf(maxY, nums[k + 1])
                            k += 2
                        }
                    }
                    "text" -> {
                        val t = node.textContent?.trim().orEmpty()
                        if (t.isNotEmpty() && labelText.isEmpty()) labelText = t
                    }
                }
                val ch = node.childNodes
                for (i in 0 until ch.length) {
                    val c = ch.item(i)
                    if (c is Element) scanShape(c)
                }
            }
            scanShape(el)
            if (minX.isFinite() && maxX > minX && maxY > minY) {
                result.add(
                    AndroidNodeHitbox(
                        info = CanvasNodeInfo(id = nodeId, label = labelText.ifEmpty { nodeId }, fillHex = fillHex),
                        left = minX,
                        top = minY,
                        right = maxX,
                        bottom = maxY,
                    )
                )
            }
        }
        val ch = el.childNodes
        for (i in 0 until ch.length) {
            val c = ch.item(i)
            if (c is Element) walk(c)
        }
    }
    walk(root)
    return result
}

private fun parseAndroidSvgDoc(rawSvg: String): AndroidSvgDoc? {
    return runCatching {
        val cleaned = rawSvg.trim().let { s ->
            val idx = s.indexOf("<svg")
            if (idx >= 0) s.substring(idx) else s
        }
        val dbf = DocumentBuilderFactory.newInstance().apply {
            isNamespaceAware = false
        }
        val doc = dbf.newDocumentBuilder().parse(ByteArrayInputStream(cleaned.toByteArray(Charsets.UTF_8)))
        val root = doc.documentElement ?: return null
        val vbAttr = root.getAttribute("viewBox").trim()
        val vbNums = vbAttr.split(Regex("""[\s,]+""")).mapNotNull { it.toFloatOrNull() }
        val wAttr = root.getAttribute("width").replace("px", "").trim().toFloatOrNull()
        val hAttr = root.getAttribute("height").replace("px", "").trim().toFloatOrNull()
        val (vx, vy, vw, vh) = if (vbNums.size == 4 && vbNums[2] > 0f && vbNums[3] > 0f) {
            listOf(vbNums[0], vbNums[1], vbNums[2], vbNums[3])
        } else {
            listOf(0f, 0f, wAttr ?: 600f, hAttr ?: 400f)
        }
        AndroidSvgDoc(root, vx, vy, vw, vh, parseCssBlocks(root), extractNodeHitboxes(root))
    }.getOrNull()
}

private fun resolveStyle(
    el: Element,
    parent: AndroidSvgStyle,
    css: Map<String, Map<String, String>>,
    darkTheme: Boolean,
): AndroidSvgStyle? {
    val merged = mutableMapOf<String, String>()
    // 1. Tag CSS
    css[el.tagName.lowercase()]?.let { merged.putAll(it) }
    // 2. Class CSS
    val clsAttr = el.getAttribute("class").trim()
    if (clsAttr.isNotEmpty()) {
        for (c in clsAttr.split(Regex("""\s+"""))) {
            css[".$c"]?.let { merged.putAll(it) }
        }
    }
    // 3. Inline style attribute
    val inlineStyle = el.getAttribute("style").trim()
    if (inlineStyle.isNotEmpty()) {
        for (part in inlineStyle.split(";")) {
            val idx = part.indexOf(':')
            if (idx > 0) merged[part.substring(0, idx).trim().lowercase()] = part.substring(idx + 1).trim()
        }
    }
    // 4. Direct XML presentation attributes
    for (attr in listOf("display", "visibility", "fill", "stroke", "stroke-width", "stroke-dasharray", "opacity", "font-size", "font-weight", "text-anchor")) {
        val v = el.getAttribute(attr).trim()
        if (v.isNotEmpty()) merged[attr] = v
    }

    if (merged["display"]?.equals("none", ignoreCase = true) == true ||
        merged["visibility"]?.equals("hidden", ignoreCase = true) == true
    ) {
        return null
    }

    val fill = if ("fill" in merged) {
        val f = merged["fill"]!!
        if (f.equals("none", true) || f.equals("transparent", true)) null else parseSvgColor(f, darkTheme)
    } else {
        parent.fill
    }
    val stroke = if ("stroke" in merged) {
        val s = merged["stroke"]!!
        if (s.equals("none", true) || s.equals("transparent", true)) null else parseSvgColor(s, darkTheme)
    } else {
        parent.stroke
    }
    val strokeWidth = merged["stroke-width"]?.replace("px", "")?.trim()?.toFloatOrNull() ?: parent.strokeWidth
    val opacity = (merged["opacity"]?.toFloatOrNull() ?: 1f) * parent.opacity
    val dashArray = merged["stroke-dasharray"]?.let { d ->
        if (d.equals("none", true)) null
        else d.split(Regex("""[\s,]+""")).mapNotNull { it.toFloatOrNull() }.takeIf { it.size >= 2 }?.toFloatArray()
    } ?: parent.dashArray
    val fontSize = merged["font-size"]?.replace("px", "")?.trim()?.toFloatOrNull() ?: parent.fontSize
    val fontWeight = merged["font-weight"]?.let { fw ->
        if (fw.equals("bold", true) || (fw.toIntOrNull() ?: 400) >= 600) Typeface.BOLD else Typeface.NORMAL
    } ?: parent.fontWeight
    val textAnchor = when (merged["text-anchor"]?.lowercase()) {
        "middle" -> Paint.Align.CENTER
        "end" -> Paint.Align.RIGHT
        "start" -> Paint.Align.LEFT
        else -> parent.textAnchor
    }

    return AndroidSvgStyle(fill, stroke, strokeWidth, opacity, dashArray, fontSize, fontWeight, textAnchor)
}

private fun applyTransform(canvas: android.graphics.Canvas, transformAttr: String) {
    val t = transformAttr.trim()
    if (t.isEmpty()) return
    val regex = Regex("""(translate|rotate|scale|matrix)\s*\(([^)]*)\)""")
    for (m in regex.findAll(t)) {
        val fn = m.groupValues[1].lowercase()
        val nums = m.groupValues[2].split(Regex("""[\s,]+""")).mapNotNull { it.toFloatOrNull() }
        when (fn) {
            "translate" -> if (nums.isNotEmpty()) canvas.translate(nums[0], nums.getOrElse(1) { 0f })
            "rotate" -> when {
                nums.size >= 3 -> canvas.rotate(nums[0], nums[1], nums[2])
                nums.size >= 1 -> canvas.rotate(nums[0])
            }
            "scale" -> if (nums.isNotEmpty()) canvas.scale(nums[0], nums.getOrElse(1) { nums[0] })
            "matrix" -> if (nums.size >= 6) {
                val mat = Matrix().apply {
                    setValues(floatArrayOf(nums[0], nums[2], nums[4], nums[1], nums[3], nums[5], 0f, 0f, 1f))
                }
                canvas.concat(mat)
            }
        }
    }
}

private data class ParsedPathResult(
    val path: Path,
    val lastPrevX: Float,
    val lastPrevY: Float,
    val lastX: Float,
    val lastY: Float,
    val hasSegment: Boolean,
)

private fun parseSvgPathData(d: String): ParsedPathResult {
    val path = Path()
    val tokens = Regex("""[MmLlHhVvCcSsQqTtAaZz]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?""")
        .findAll(d).map { it.value }.toList()
    var i = 0
    var cmd = ' '
    var cx = 0f
    var cy = 0f
    var sx = 0f
    var sy = 0f
    var prevX = 0f
    var prevY = 0f
    var hasSeg = false

    fun nextF(): Float = if (i < tokens.size) tokens[i++].toFloatOrNull() ?: 0f else 0f
    fun hasNum(): Boolean = i < tokens.size && !tokens[i][0].isLetter()

    while (i < tokens.size) {
        val tk = tokens[i]
        if (tk.length == 1 && tk[0].isLetter()) {
            cmd = tk[0]
            i++
        }
        when (cmd) {
            'M', 'm' -> {
                val x = nextF() + if (cmd == 'm') cx else 0f
                val y = nextF() + if (cmd == 'm') cy else 0f
                path.moveTo(x, y)
                cx = x; cy = y; sx = x; sy = y
                cmd = if (cmd == 'M') 'L' else 'l'
            }
            'L', 'l' -> {
                val x = nextF() + if (cmd == 'l') cx else 0f
                val y = nextF() + if (cmd == 'l') cy else 0f
                prevX = cx; prevY = cy
                path.lineTo(x, y)
                cx = x; cy = y; hasSeg = true
            }
            'H', 'h' -> {
                val x = nextF() + if (cmd == 'h') cx else 0f
                prevX = cx; prevY = cy
                path.lineTo(x, cy)
                cx = x; hasSeg = true
            }
            'V', 'v' -> {
                val y = nextF() + if (cmd == 'v') cy else 0f
                prevX = cx; prevY = cy
                path.lineTo(cx, y)
                cy = y; hasSeg = true
            }
            'C', 'c' -> {
                val rel = cmd == 'c'
                val x1 = nextF() + if (rel) cx else 0f
                val y1 = nextF() + if (rel) cy else 0f
                val x2 = nextF() + if (rel) cx else 0f
                val y2 = nextF() + if (rel) cy else 0f
                val x = nextF() + if (rel) cx else 0f
                val y = nextF() + if (rel) cy else 0f
                prevX = x2; prevY = y2
                path.cubicTo(x1, y1, x2, y2, x, y)
                cx = x; cy = y; hasSeg = true
            }
            'Q', 'q' -> {
                val rel = cmd == 'q'
                val x1 = nextF() + if (rel) cx else 0f
                val y1 = nextF() + if (rel) cy else 0f
                val x = nextF() + if (rel) cx else 0f
                val y = nextF() + if (rel) cy else 0f
                prevX = x1; prevY = y1
                path.quadTo(x1, y1, x, y)
                cx = x; cy = y; hasSeg = true
            }
            'A', 'a' -> {
                val rel = cmd == 'a'
                val rx = abs(nextF())
                val ry = abs(nextF())
                nextF() // x-axis-rotation
                nextF() // large-arc
                nextF() // sweep
                val x = nextF() + if (rel) cx else 0f
                val y = nextF() + if (rel) cy else 0f
                prevX = cx; prevY = cy
                if (rx > 0.1f && ry > 0.1f) {
                    val mx = (cx + x) / 2f
                    val my = (cy + y) / 2f
                    path.quadTo(mx, my, x, y)
                } else {
                    path.lineTo(x, y)
                }
                cx = x; cy = y; hasSeg = true
            }
            'Z', 'z' -> {
                path.close()
                cx = sx; cy = sy
            }
            else -> {
                if (hasNum()) i++ else break
            }
        }
    }
    return ParsedPathResult(path, prevX, prevY, cx, cy, hasSeg)
}

private fun drawArrowHead(
    canvas: android.graphics.Canvas,
    fromX: Float,
    fromY: Float,
    toX: Float,
    toY: Float,
    color: Int,
) {
    val angle = atan2((toY - fromY).toDouble(), (toX - fromX).toDouble())
    val len = 9f
    val spread = 0.42
    val p = Path().apply {
        moveTo(toX, toY)
        lineTo((toX - len * cos(angle - spread)).toFloat(), (toY - len * sin(angle - spread)).toFloat())
        lineTo((toX - len * cos(angle + spread)).toFloat(), (toY - len * sin(angle + spread)).toFloat())
        close()
    }
    val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
        this.color = color
    }
    canvas.drawPath(p, paint)
}

private fun renderSvgElement(
    canvas: android.graphics.Canvas,
    el: Element,
    parentStyle: AndroidSvgStyle,
    css: Map<String, Map<String, String>>,
    darkTheme: Boolean,
) {
    val tag = el.tagName.lowercase()
    if (tag == "defs" || tag == "style" || tag == "title" || tag == "desc" || tag == "metadata") return

    val style = resolveStyle(el, parentStyle, css, darkTheme) ?: return
    val transform = el.getAttribute("transform")
    val hasTransform = transform.isNotBlank()
    if (hasTransform) {
        canvas.save()
        applyTransform(canvas, transform)
    }

    fun makeFillPaint(): Paint? = style.fill?.let { c ->
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            this.style = Paint.Style.FILL
            color = c
            alpha = (AndroidColor.alpha(c) * style.opacity).toInt().coerceIn(0, 255)
        }
    }

    fun makeStrokePaint(): Paint? = style.stroke?.let { c ->
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            this.style = Paint.Style.STROKE
            color = c
            strokeWidth = style.strokeWidth
            strokeJoin = Paint.Join.ROUND
            strokeCap = Paint.Cap.ROUND
            alpha = (AndroidColor.alpha(c) * style.opacity).toInt().coerceIn(0, 255)
            style.dashArray?.let { pathEffect = DashPathEffect(it, 0f) }
        }
    }

    when (tag) {
        "svg" -> {
            val sx = el.getAttribute("x").toFloatOrNull() ?: 0f
            val sy = el.getAttribute("y").toFloatOrNull() ?: 0f
            val sw = el.getAttribute("width").replace("px", "").toFloatOrNull()
            val sh = el.getAttribute("height").replace("px", "").toFloatOrNull()
            val vbNums = el.getAttribute("viewBox").trim().split(Regex("""[\s,]+""")).mapNotNull { it.toFloatOrNull() }
            val nested = el.parentNode is Element
            if (nested && sw != null && sh != null && vbNums.size == 4 && vbNums[2] > 0f && vbNums[3] > 0f) {
                canvas.save()
                canvas.translate(sx, sy)
                val keepAspect = el.getAttribute("preserveAspectRatio").trim().lowercase() != "none"
                if (keepAspect) {
                    val sc = minOf(sw / vbNums[2], sh / vbNums[3])
                    val ox = (sw - vbNums[2] * sc) / 2f
                    val oy = (sh - vbNums[3] * sc) / 2f
                    canvas.translate(ox, oy)
                    canvas.scale(sc, sc)
                    canvas.translate(-vbNums[0], -vbNums[1])
                } else {
                    canvas.scale(sw / vbNums[2], sh / vbNums[3])
                    canvas.translate(-vbNums[0], -vbNums[1])
                }
                val children = el.childNodes
                for (i in 0 until children.length) {
                    val child = children.item(i)
                    if (child is Element) renderSvgElement(canvas, child, style, css, darkTheme)
                }
                canvas.restore()
            } else {
                val children = el.childNodes
                for (i in 0 until children.length) {
                    val child = children.item(i)
                    if (child is Element) renderSvgElement(canvas, child, style, css, darkTheme)
                }
            }
        }
        "g", "a" -> {
            val children = el.childNodes
            for (i in 0 until children.length) {
                val child = children.item(i)
                if (child is Element) renderSvgElement(canvas, child, style, css, darkTheme)
            }
        }
        "rect" -> {
            val x = el.getAttribute("x").toFloatOrNull() ?: 0f
            val y = el.getAttribute("y").toFloatOrNull() ?: 0f
            val w = el.getAttribute("width").toFloatOrNull() ?: 0f
            val h = el.getAttribute("height").toFloatOrNull() ?: 0f
            val rx = el.getAttribute("rx").toFloatOrNull() ?: 0f
            val ry = el.getAttribute("ry").toFloatOrNull() ?: rx
            if (w > 0f && h > 0f) {
                val r = RectF(x, y, x + w, y + h)
                makeFillPaint()?.let { canvas.drawRoundRect(r, rx, ry, it) }
                makeStrokePaint()?.let { canvas.drawRoundRect(r, rx, ry, it) }
            }
        }
        "circle" -> {
            val cx = el.getAttribute("cx").toFloatOrNull() ?: 0f
            val cy = el.getAttribute("cy").toFloatOrNull() ?: 0f
            val r = el.getAttribute("r").toFloatOrNull() ?: 0f
            if (r > 0f) {
                makeFillPaint()?.let { canvas.drawCircle(cx, cy, r, it) }
                makeStrokePaint()?.let { canvas.drawCircle(cx, cy, r, it) }
            }
        }
        "ellipse" -> {
            val cx = el.getAttribute("cx").toFloatOrNull() ?: 0f
            val cy = el.getAttribute("cy").toFloatOrNull() ?: 0f
            val rx = el.getAttribute("rx").toFloatOrNull() ?: 0f
            val ry = el.getAttribute("ry").toFloatOrNull() ?: 0f
            if (rx > 0f && ry > 0f) {
                val r = RectF(cx - rx, cy - ry, cx + rx, cy + ry)
                makeFillPaint()?.let { canvas.drawOval(r, it) }
                makeStrokePaint()?.let { canvas.drawOval(r, it) }
            }
        }
        "line" -> {
            val x1 = el.getAttribute("x1").toFloatOrNull() ?: 0f
            val y1 = el.getAttribute("y1").toFloatOrNull() ?: 0f
            val x2 = el.getAttribute("x2").toFloatOrNull() ?: 0f
            val y2 = el.getAttribute("y2").toFloatOrNull() ?: 0f
            makeStrokePaint()?.let { canvas.drawLine(x1, y1, x2, y2, it) }
            if (el.getAttribute("marker-end").isNotBlank()) {
                drawArrowHead(canvas, x1, y1, x2, y2, style.stroke ?: AndroidColor.LTGRAY)
            }
        }
        "polygon", "polyline" -> {
            val nums = el.getAttribute("points").trim().split(Regex("""[\s,]+""")).mapNotNull { it.toFloatOrNull() }
            if (nums.size >= 4) {
                val p = Path().apply {
                    moveTo(nums[0], nums[1])
                    var k = 2
                    while (k + 1 < nums.size) {
                        lineTo(nums[k], nums[k + 1])
                        k += 2
                    }
                    if (tag == "polygon") close()
                }
                if (tag == "polygon") makeFillPaint()?.let { canvas.drawPath(p, it) }
                makeStrokePaint()?.let { canvas.drawPath(p, it) }
                if (tag == "polyline" && el.getAttribute("marker-end").isNotBlank() && nums.size >= 4) {
                    val n = nums.size
                    drawArrowHead(canvas, nums[n - 4], nums[n - 3], nums[n - 2], nums[n - 1], style.stroke ?: AndroidColor.LTGRAY)
                }
            }
        }
        "path" -> {
            val d = el.getAttribute("d")
            if (d.isNotBlank()) {
                val parsed = parseSvgPathData(d)
                makeFillPaint()?.let { canvas.drawPath(parsed.path, it) }
                makeStrokePaint()?.let { canvas.drawPath(parsed.path, it) }
                if (parsed.hasSegment && el.getAttribute("marker-end").isNotBlank()) {
                    drawArrowHead(
                        canvas,
                        parsed.lastPrevX,
                        parsed.lastPrevY,
                        parsed.lastX,
                        parsed.lastY,
                        style.stroke ?: AndroidColor.LTGRAY,
                    )
                }
            }
        }
        "text" -> {
            val baseX = el.getAttribute("x").toFloatOrNull() ?: 0f
            val baseY = el.getAttribute("y").toFloatOrNull() ?: 0f
            val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = style.fill ?: if (darkTheme) AndroidColor.WHITE else AndroidColor.BLACK
                textSize = style.fontSize
                textAlign = style.textAnchor
                typeface = Typeface.create(Typeface.SANS_SERIF, style.fontWeight)
            }
            val fm = paint.fontMetrics
            val baselineOffset = -(fm.ascent + fm.descent) / 2f

            val tspans = mutableListOf<Element>()
            val children = el.childNodes
            for (i in 0 until children.length) {
                val c = children.item(i)
                if (c is Element && c.tagName.equals("tspan", ignoreCase = true)) tspans.add(c)
            }
            if (tspans.isEmpty()) {
                val txt = el.textContent?.trim() ?: ""
                if (txt.isNotEmpty()) {
                    canvas.drawText(txt, baseX, baseY + baselineOffset, paint)
                }
            } else {
                var curY = baseY
                for (ts in tspans) {
                    val tx = ts.getAttribute("x").toFloatOrNull() ?: baseX
                    val tyAttr = ts.getAttribute("y").toFloatOrNull()
                    val dyAttr = ts.getAttribute("dy").toFloatOrNull() ?: 0f
                    curY = (tyAttr ?: curY) + dyAttr
                    val txt = ts.textContent?.trim() ?: ""
                    if (txt.isNotEmpty()) {
                        canvas.drawText(txt, tx, curY + baselineOffset, paint)
                    }
                }
            }
        }
    }

    if (hasTransform) {
        canvas.restore()
    }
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
    var pan by remember { mutableStateOf(Offset.Zero) }
    var canvasSize by remember { mutableStateOf(IntSize.Zero) }
    LaunchedEffect(resetKey) {
        pan = Offset.Zero
    }

    val parsedDoc = remember(svg) { parseAndroidSvgDoc(svg) }
    val currentZoom by rememberUpdatedState(zoom)
    val currentOnZoomChange by rememberUpdatedState(onZoomChange)
    val currentOnNodeClick by rememberUpdatedState(onNodeClick)

    fun screenToSvg(pt: Offset, doc: AndroidSvgDoc): Offset {
        val pad = 24f
        val availW = (canvasSize.width - pad * 2f).coerceAtLeast(1f)
        val availH = (canvasSize.height - pad * 2f).coerceAtLeast(1f)
        val scale = minOf(availW / doc.vbW, availH / doc.vbH) * currentZoom
        val drawW = doc.vbW * scale
        val drawH = doc.vbH * scale
        val left = (canvasSize.width - drawW) / 2f + pan.x
        val top = (canvasSize.height - drawH) / 2f + pan.y
        return Offset(
            x = (pt.x - left) / scale + doc.vbX,
            y = (pt.y - top) / scale + doc.vbY,
        )
    }

    Box(
        modifier = modifier
            .fillMaxSize()
            .onSizeChanged { canvasSize = it }
            .pointerInput(Unit) {
                detectTransformGestures { _, gesturePan, gestureZoom, _ ->
                    pan += gesturePan
                    if (gestureZoom != 1f) {
                        currentOnZoomChange?.invoke((currentZoom * gestureZoom).coerceIn(0.25f, 4f))
                    }
                }
            }
            .pointerInput(parsedDoc) {
                detectTapGestures { tapOffset ->
                    val doc = parsedDoc ?: return@detectTapGestures
                    val svgPt = screenToSvg(tapOffset, doc)
                    val hit = doc.hitboxes.lastOrNull { hb ->
                        svgPt.x in hb.left..hb.right && svgPt.y in hb.top..hb.bottom
                    }
                    if (hit != null) {
                        currentOnNodeClick?.invoke(hit.info)
                    }
                }
            },
        contentAlignment = Alignment.Center,
    ) {
        if (parsedDoc == null) {
            Text(
                text = "SVG preview unavailable",
                color = if (darkTheme) Color(0xFF94A3B8) else Color(0xFF475569),
                fontSize = 13.sp,
            )
        } else {
            Canvas(modifier = Modifier.fillMaxSize()) {
                val pad = 24f
                val availW = (size.width - pad * 2f).coerceAtLeast(1f)
                val availH = (size.height - pad * 2f).coerceAtLeast(1f)
                val baseScale = minOf(availW / parsedDoc.vbW, availH / parsedDoc.vbH)
                val scale = baseScale * zoom
                val drawW = parsedDoc.vbW * scale
                val drawH = parsedDoc.vbH * scale
                val left = (size.width - drawW) / 2f + pan.x
                val top = (size.height - drawH) / 2f + pan.y

                drawIntoCanvas { canvas ->
                    val nc = canvas.nativeCanvas
                    nc.save()
                    nc.translate(left, top)
                    nc.scale(scale, scale)
                    nc.translate(-parsedDoc.vbX, -parsedDoc.vbY)
                    renderSvgElement(
                        canvas = nc,
                        el = parsedDoc.root,
                        parentStyle = AndroidSvgStyle(
                            fill = if (darkTheme) AndroidColor.WHITE else AndroidColor.BLACK,
                        ),
                        css = parsedDoc.cssRules,
                        darkTheme = darkTheme,
                    )
                    nc.restore()
                }
            }
        }
    }
}
