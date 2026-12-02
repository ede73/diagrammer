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
import org.jetbrains.skia.Point
import org.jetbrains.skia.svg.SVGDOM

@Composable
actual fun SvgCanvas(
    svg: String,
    modifier: Modifier,
) {
    var scale by remember(svg) { mutableStateOf(1f) }
    var pan by remember(svg) { mutableStateOf(Offset.Zero) }

    val svgDom = remember(svg) {
        runCatching {
            SVGDOM(Data.makeFromBytes(svg.encodeToByteArray()))
        }.getOrNull()
    }

    if (svgDom == null) {
        Box(modifier = modifier, contentAlignment = Alignment.Center) {
            Text("Unable to parse SVG output")
        }
        return
    }

    Box(
        modifier = modifier.pointerInput(svg) {
            detectTransformGestures { _, panChange, zoomChange, _ ->
                scale = (scale * zoomChange).coerceIn(0.2f, 6f)
                pan += panChange
            }
        },
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            val root = svgDom.root
            val containerW = size.width.coerceAtLeast(1f)
            val containerH = size.height.coerceAtLeast(1f)
            if (root != null) {
                val vb = root.viewBox
                val intrinsicW = vb?.width?.takeIf { it > 0f } ?: containerW
                val intrinsicH = vb?.height?.takeIf { it > 0f } ?: containerH
                svgDom.setContainerSize(Point(intrinsicW, intrinsicH))

                val fitScale = minOf(containerW / intrinsicW, containerH / intrinsicH) * 0.94f
                val effectiveScale = fitScale * scale
                val dx = (containerW - intrinsicW * effectiveScale) / 2f + pan.x
                val dy = (containerH - intrinsicH * effectiveScale) / 2f + pan.y

                drawIntoCanvas { canvas ->
                    val skiaCanvas = canvas.skiaCanvas
                    skiaCanvas.save()
                    skiaCanvas.translate(dx, dy)
                    skiaCanvas.scale(effectiveScale, effectiveScale)
                    svgDom.render(skiaCanvas)
                    skiaCanvas.restore()
                }
            }
        }
    }
}

