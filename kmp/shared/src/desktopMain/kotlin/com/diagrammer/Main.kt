package com.diagrammer

import androidx.compose.runtime.SideEffect
import androidx.compose.ui.graphics.painter.BitmapPainter
import androidx.compose.ui.graphics.toComposeImageBitmap
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import com.diagrammer.ui.DiagrammerApp
import java.awt.BasicStroke
import java.awt.Color
import java.awt.GradientPaint
import java.awt.RenderingHints
import java.awt.Taskbar
import java.awt.geom.CubicCurve2D
import java.awt.geom.RoundRectangle2D
import java.awt.image.BufferedImage

internal val diagrammerDesktopDockImage: BufferedImage by lazy {
    val size = 256
    val image = BufferedImage(size, size, BufferedImage.TYPE_INT_ARGB)
    val g = image.createGraphics()
    g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
    g.setRenderingHint(RenderingHints.KEY_STROKE_CONTROL, RenderingHints.VALUE_STROKE_PURE)

    // Deep slate gradient squircle background
    val bgRect = RoundRectangle2D.Float(8f, 8f, size - 16f, size - 16f, 56f, 56f)
    g.paint = GradientPaint(0f, 0f, Color(0x1E, 0x29, 0x3B), size.toFloat(), size.toFloat(), Color(0x0B, 0x11, 0x20))
    g.fill(bgRect)

    // Subtle sky-blue outer rim
    g.stroke = BasicStroke(5f)
    g.color = Color(0x38, 0xBD, 0xF8, 120)
    g.draw(bgRect)

    // Connecting curves from top node to bottom-left and bottom-right nodes
    g.stroke = BasicStroke(9f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND)
    g.color = Color(0x94, 0xA3, 0xB8)
    g.draw(CubicCurve2D.Float(128f, 94f, 128f, 134f, 76f, 124f, 76f, 162f))
    g.draw(CubicCurve2D.Float(128f, 94f, 128f, 134f, 180f, 124f, 180f, 162f))

    // Top primary node (Sky Blue)
    val topNode = RoundRectangle2D.Float(74f, 44f, 108f, 52f, 18f, 18f)
    g.color = Color(0x38, 0xBD, 0xF8)
    g.fill(topNode)

    // Bottom-left node (Violet)
    val leftNode = RoundRectangle2D.Float(36f, 160f, 80f, 48f, 16f, 16f)
    g.color = Color(0x8B, 0x5C, 0xF6)
    g.fill(leftNode)

    // Bottom-right node (Emerald)
    val rightNode = RoundRectangle2D.Float(140f, 160f, 80f, 48f, 16f, 16f)
    g.color = Color(0x10, 0xB9, 0x81)
    g.fill(rightNode)

    // Crisp white highlight bars inside nodes
    g.color = Color(0xFF, 0xFF, 0xFF, 220)
    g.fill(RoundRectangle2D.Float(96f, 65f, 64f, 10f, 5f, 5f))
    g.fill(RoundRectangle2D.Float(54f, 179f, 44f, 9f, 4.5f, 4.5f))
    g.fill(RoundRectangle2D.Float(158f, 179f, 44f, 9f, 4.5f, 4.5f))

    g.dispose()
    image
}

private val diagrammerWindowIcon by lazy {
    BitmapPainter(diagrammerDesktopDockImage.toComposeImageBitmap())
}

private var dockIconInstalled = false

private fun installDesktopDockIcon() {
    if (dockIconInstalled) return
    dockIconInstalled = true
    runCatching {
        if (Taskbar.isTaskbarSupported()) {
            val taskbar = Taskbar.getTaskbar()
            if (taskbar.isSupported(Taskbar.Feature.ICON_IMAGE)) {
                taskbar.setIconImage(diagrammerDesktopDockImage)
            }
        }
    }
}

fun main() {
    System.setProperty("apple.awt.application.name", "Diagrammer")
    installDesktopDockIcon()
    application {
        Window(
            onCloseRequest = ::exitApplication,
            title = "Diagrammer — Pure Rust Core + Compose Multiplatform",
            icon = diagrammerWindowIcon,
            state = rememberWindowState(width = 1280.dp, height = 820.dp),
        ) {
            // Also install from inside Window composition so Hot Reload updates the Dock icon live.
            SideEffect { installDesktopDockIcon() }
            DiagrammerApp()
        }
    }
}
