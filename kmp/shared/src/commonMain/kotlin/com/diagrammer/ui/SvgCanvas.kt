package com.diagrammer.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

@Composable
expect fun SvgCanvas(
    svg: String,
    modifier: Modifier = Modifier,
)

