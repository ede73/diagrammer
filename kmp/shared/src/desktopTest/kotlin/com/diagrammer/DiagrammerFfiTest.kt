package com.diagrammer

import com.diagrammer.ffi.BuiltinExamples
import com.diagrammer.ffi.DiagrammerEngine
import com.diagrammer.ffi.RenderResult
import com.diagrammer.ui.parseSvgForSkiko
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
    fun testRenderAllBuiltinExamplesOverRustFfi() {
        for (ex in BuiltinExamples) {
            val result = DiagrammerEngine.render(ex.source, ex.visualizer)
            val ok = assertIs<RenderResult.Success>(result, "Failed rendering '${ex.title}' (${ex.visualizer}): $result")
            assertTrue(ok.svg.trimStart().startsWith("<svg "), "Expected SVG output for '${ex.title}'")
            assertTrue(ok.svg.contains("</svg>"), "Expected closing </svg> for '${ex.title}'")

            val bundle = parseSvgForSkiko(ok.svg)
            assertNotNull(bundle.dom.root, "Skiko SVGDOM root was null for '${ex.title}'")
            assertTrue(bundle.texts.isNotEmpty(), "Expected extracted SVG text labels for '${ex.title}'")
        }
    }
}

