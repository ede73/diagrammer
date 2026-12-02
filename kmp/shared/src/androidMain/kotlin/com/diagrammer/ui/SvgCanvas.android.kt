package com.diagrammer.ui

import android.graphics.Color
import android.webkit.WebView
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView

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
    val html = """
        <!DOCTYPE html>
        <html>
        <head><meta name="viewport" content="width=device-width, initial-scale=1.0, user-scalable=yes">
        <style>html,body{margin:0;padding:8px;background:transparent;display:flex;justify-content:center;align-items:center;min-height:100vh;}svg{max-width:100%;height:auto;}</style>
        </head>
        <body>$svg</body>
        </html>
    """.trimIndent()

    AndroidView(
        modifier = modifier,
        factory = { ctx ->
            WebView(ctx).apply {
                setBackgroundColor(Color.TRANSPARENT)
                settings.builtInZoomControls = true
                settings.displayZoomControls = false
                settings.loadWithOverviewMode = true
                settings.useWideViewPort = true
            }
        },
        update = { webView ->
            webView.loadDataWithBaseURL(null, html, "text/html", "UTF-8", null)
        },
    )
}

