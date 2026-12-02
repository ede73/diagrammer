package com.diagrammer

import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import com.diagrammer.ui.DiagrammerApp

fun main() = application {
    Window(
        onCloseRequest = ::exitApplication,
        title = "Diagrammer — Pure Rust Core + Compose Multiplatform",
        state = rememberWindowState(width = 1280.dp, height = 820.dp),
    ) {
        DiagrammerApp()
    }
}

