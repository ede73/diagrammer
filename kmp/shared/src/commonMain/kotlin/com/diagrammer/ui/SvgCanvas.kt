package com.diagrammer.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

data class CanvasNodeInfo(
    val id: String,
    val label: String,
    val fillHex: String?,
)

@Composable
expect fun SvgCanvas(
    svg: String,
    zoom: Float = 1f,
    resetKey: Int = 0,
    darkTheme: Boolean = true,
    selectedNodeId: String? = null,
    onZoomChange: ((Float) -> Unit)? = null,
    onNodeClick: ((CanvasNodeInfo) -> Unit)? = null,
    onNodeConnect: ((sourceId: String, targetId: String) -> Unit)? = null,
    modifier: Modifier = Modifier,
)
