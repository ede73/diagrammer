package com.diagrammer.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

@Composable
expect fun SvgCanvas(
    svg: String,
    zoom: Float = 1f,
    resetKey: Int = 0,
    onZoomChange: ((Float) -> Unit)? = null,
    modifier: Modifier = Modifier,
)
