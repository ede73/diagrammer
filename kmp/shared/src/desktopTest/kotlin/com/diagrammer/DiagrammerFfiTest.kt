package com.diagrammer

import androidx.compose.ui.ImageComposeScene
import com.diagrammer.ffi.BuiltinExamples
import com.diagrammer.ffi.DiagrammerEngine
import com.diagrammer.ffi.RenderResult
import com.diagrammer.platform.PlatformStorage
import com.diagrammer.platform.SavedDiagram
import com.diagrammer.ui.DiagrammerApp
import com.diagrammer.ui.addLayoutHintInSource
import com.diagrammer.ui.addNewNodeInSource
import com.diagrammer.ui.deleteEdgeInSource
import com.diagrammer.ui.deleteNodeInSource
import com.diagrammer.ui.extractConnectedEdges
import com.diagrammer.ui.extractLayoutHints
import com.diagrammer.ui.parseSvgForSkiko
import com.diagrammer.ui.removeLayoutHintInSource
import com.diagrammer.ui.renameNodeInSource
import com.diagrammer.ui.renderSvgBundleToSkiaCanvas
import com.diagrammer.ui.updateNodeInSource
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.Surface
import java.io.File
import kotlin.test.Test
import kotlin.test.assertIs
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

class DiagrammerFfiTest {
    @Test
    fun testListVisualizersOverRustFfi() {
        val list = DiagrammerEngine.listVisualizers()
        assertTrue(list.size >= 15, "Expected >= 15 native Rust visualizers, got ${list.size}")
        assertTrue(list.any { it.id == "flowchart" })
        assertTrue(list.any { it.id == "sankey" })
        assertTrue(list.any { it.id == "layered" })
        assertTrue(list.any { it.id == "venn" })
    }

    @Test
    fun testRenderAllBuiltinExamplesOverRustFfiAndSkiko() {
        val snapshotDir = (System.getenv("DIAGRAMMER_SNAPSHOT_DIR") ?: System.getProperty("diagrammer.snapshot.dir"))
            ?.let { File(it).apply { mkdirs() } }
        for ((idx, ex) in BuiltinExamples.withIndex()) {
            val result = DiagrammerEngine.render(ex.source, ex.visualizer)
            val ok = assertIs<RenderResult.Success>(result, "Failed rendering '${ex.title}' (${ex.visualizer}): $result")
            assertTrue(ok.svg.trimStart().startsWith("<svg "), "Expected SVG output for '${ex.title}'")
            assertTrue(ok.svg.contains("</svg>"), "Expected closing </svg> for '${ex.title}'")

            val bundle = parseSvgForSkiko(ok.svg)
            assertNotNull(bundle.dom.root, "Skiko SVGDOM root was null for '${ex.title}'")
            assertTrue(bundle.texts.isNotEmpty(), "Expected extracted SVG text labels for '${ex.title}'")
            if (ex.visualizer == "flowchart" || ex.visualizer == "layered") {
                assertTrue(bundle.nodes.isNotEmpty(), "Expected clickable node hit-boxes for '${ex.title}'")
                assertTrue(bundle.arrows.isNotEmpty(), "Expected extracted SVG arrowheads for '${ex.title}'")
            }

            val surface = Surface.makeRasterN32Premul(900, 620)
            try {
                val canvas = surface.canvas
                canvas.clear(0xFF0F172A.toInt())
                renderSvgBundleToSkiaCanvas(canvas, bundle, 900f, 620f)
                val img = surface.makeImageSnapshot()
                val png = img.encodeToData(EncodedImageFormat.PNG)?.bytes
                assertNotNull(png, "Failed to encode PNG snapshot for '${ex.title}'")
                assertTrue(png.size > 2_000, "PNG snapshot unexpectedly small (${png.size} bytes) for '${ex.title}'")
                if (snapshotDir != null) {
                    val slug = ex.title.lowercase().replace(Regex("[^a-z0-9]+"), "_").trim('_')
                    File(snapshotDir, "${idx}_${slug}.png").writeBytes(png)
                }
            } finally {
                surface.close()
            }
        }
    }

    @Test
    fun testRenderFullAppUiSnapshot() {
        val outDir = (System.getenv("DIAGRAMMER_SNAPSHOT_DIR")
            ?: System.getProperty("diagrammer.screenshots.dir")
            ?: System.getProperty("diagrammer.snapshot.dir"))
            ?.let { File(it) }
            ?: File(System.getProperty("user.dir")).parentFile.parentFile.resolve("screenshots/desktop")
        outDir.mkdirs()

        fun capture(fileName: String, w: Int, h: Int, content: @androidx.compose.runtime.Composable () -> Unit) {
            val scene = ImageComposeScene(width = w, height = h, content = content)
            try {
                val png = scene.render(nanoTime = 0L).encodeToData(EncodedImageFormat.PNG)?.bytes
                assertNotNull(png, "Failed to render PNG for $fileName")
                assertTrue(png.size > 5_000, "PNG unexpectedly small (${png.size} bytes) for $fileName")
                File(outDir, fileName).writeBytes(png)
            } finally {
                scene.close()
            }
        }

        // Desktop reference screenshots (dark, light, inspector open, pullouts open)
        capture("desktop_flowchart_dark.png", 1280, 800) { DiagrammerApp() }
        capture("desktop_layered_inspector.png", 1280, 800) {
            DiagrammerApp(initialExampleIndex = 4, initialSelectedNodeId = "gw")
        }
        capture("desktop_shapes_and_snippets.png", 1280, 800) {
            DiagrammerApp(initialExampleIndex = 4, initialShowShapes = true, initialShowSnippets = true)
        }
        capture("desktop_light_theme.png", 1280, 800) {
            DiagrammerApp(initialDarkTheme = false, initialExampleIndex = 2)
        }

        // Responsive form-factor screenshots (Phone & Tablet, Portrait & Landscape)
        capture("phone_portrait_diagram.png", 412, 915) { DiagrammerApp(initialMobileMode = 0) }
        capture("phone_portrait_code.png", 412, 915) { DiagrammerApp(initialMobileMode = 1) }
        capture("phone_landscape.png", 915, 412) { DiagrammerApp(initialExampleIndex = 4) }
        capture("tablet_portrait.png", 800, 1280) { DiagrammerApp(initialExampleIndex = 4) }
    }

    @Test
    fun testNodeSourceRewriteAndRerender() {
        val original = "visualizer layered\ngw[API Gateway] #2563eb > auth[Auth Service]\nauth > db[PostgreSQL]"
        val updated = updateNodeInSource(original, "gw", "Edge Proxy", "#059669", "cloud")
        assertTrue(updated.contains("cloud gw[Edge Proxy] #059669"), "Unexpected rewritten source: $updated")
        val rendered = assertIs<RenderResult.Success>(DiagrammerEngine.render(updated, "layered"))
        assertTrue(rendered.svg.contains("Edge Proxy"))

        // Rename node across all references
        val renamed = renameNodeInSource(updated, "auth", "identity")
        assertTrue(renamed.contains("identity[Auth Service]") && renamed.contains("identity > db"))

        // Add node, connect, inspect edges, delete edge
        val withCache = addNewNodeInSource(renamed, "cache", "Redis", "database", "#dc2626")
        assertTrue(withCache.contains("database cache[Redis] #dc2626"))
        val edges = extractConnectedEdges(withCache, "identity")
        assertTrue(edges.isNotEmpty(), "Expected connected edges for identity")
        val afterEdgeDel = deleteEdgeInSource(withCache, edges.first().lineIndex)
        assertTrue(afterEdgeDel.lines().size == withCache.lines().size - 1)

        // Layout hints add / extract / remove
        val withHint = addLayoutHintInSource(withCache, "adjacent", "identity", "cache")
        val hints = extractLayoutHints(withHint, "identity")
        assertTrue(hints.any { it.kind == "adjacent" && "cache" in it.nodes })
        val afterHintDel = removeLayoutHintInSource(withHint, hints.first().lineIndex)
        assertTrue(extractLayoutHints(afterHintDel, "identity").isEmpty())

        // Delete node
        val afterNodeDel = deleteNodeInSource(withCache, "cache")
        assertTrue(!afterNodeDel.contains("cache"))
    }

    @Test
    fun testDesktopAppIconGenerated() {
        val img = diagrammerDesktopDockImage
        assertTrue(img.width == 256 && img.height == 256)
        val snapshotDir = (System.getenv("DIAGRAMMER_SNAPSHOT_DIR") ?: System.getProperty("diagrammer.snapshot.dir"))
            ?.let { File(it).apply { mkdirs() } }
        if (snapshotDir != null) {
            javax.imageio.ImageIO.write(img, "png", File(snapshotDir, "diagrammer_dock_icon.png"))
        }
    }

    @Test
    fun testLoadAndRenderRepoTestInputs() {
        val repoExamples = PlatformStorage.loadRepoExamples()
        assertTrue(repoExamples.size >= 50, "Expected >= 50 repo test_inputs/*.txt examples, got ${repoExamples.size}")
        var renderedOk = 0
        for (ex in repoExamples) {
            val res = DiagrammerEngine.render(ex.source, ex.visualizer)
            if (res is RenderResult.Success && res.svg.trimStart().startsWith("<svg")) {
                val bundle = parseSvgForSkiko(res.svg)
                assertNotNull(bundle.dom.root, "Skiko SVGDOM root was null for repo example '${ex.title}'")
                renderedOk++
            }
        }
        assertTrue(renderedOk >= 45, "Expected >= 45 repo examples to render cleanly to Skiko SVG, got $renderedOk/${repoExamples.size}")
    }

    @Test
    fun testSaveLoadDeletePersistence() {
        val tmpDir = File(System.getProperty("java.io.tmpdir"), "diagrammer_kmp_test_${System.nanoTime()}").apply { mkdirs() }
        val prev = System.getProperty("diagrammer.saved.dir")
        System.setProperty("diagrammer.saved.dir", tmpDir.absolutePath)
        try {
            val item = SavedDiagram("My Test Graph", "flowchart", "visualizer flowchart\na[Step 1] > b[Step 2]")
            assertTrue(PlatformStorage.saveDiagram(item).isSuccess)
            val listed = PlatformStorage.listSavedDiagrams()
            assertTrue(listed.any { it.name == "My Test Graph" && it.visualizer == "flowchart" && it.source.contains("Step 2") })
            assertTrue(PlatformStorage.deleteSavedDiagram("My Test Graph").isSuccess)
            assertTrue(PlatformStorage.listSavedDiagrams().none { it.name == "My Test Graph" })
        } finally {
            if (prev == null) System.clearProperty("diagrammer.saved.dir") else System.setProperty("diagrammer.saved.dir", prev)
            tmpDir.deleteRecursively()
        }
    }
}

