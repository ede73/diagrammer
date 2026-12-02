package com.diagrammer.ffi

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

@Serializable
data class VisualizerInfo(
    val id: String,
    val name: String,
)

@Serializable
data class FfiEnvelope(
    val ok: Boolean,
    val output: String? = null,
    val error: String? = null,
)

sealed class RenderResult {
    data class Success(val svg: String) : RenderResult()
    data class Failure(val error: String) : RenderResult()
}

internal val ffiJson = Json { ignoreUnknownKeys = true }

expect object DiagrammerEngine {
    fun render(input: String, visualizer: String): RenderResult
    fun renderWithFiles(input: String, visualizer: String, filesJson: String? = null): RenderResult
    fun listVisualizers(): List<VisualizerInfo>
}

data class DiagramExample(
    val title: String,
    val visualizer: String,
    val source: String,
)

val BuiltinExamples: List<DiagramExample> = listOf(
    DiagramExample(
        title = "ISO 5807 Flowchart",
        visualizer = "flowchart",
        source = """
visualizer flowchart

build[Build & Package] #2563eb

if unit tests pass then
    stage[Deploy to Staging] #7c3aed
    do
        probe[Health Check] #0ea5e9
    until healthy
    prod[Promote to Prod] #059669
else
    notify[Alert Team] #dc2626
    rollback[Keep Previous Build] #334155
end if
""".trimIndent(),
    ),
    DiagramExample(
        title = "Polymorphic Multi-Engine",
        visualizer = "layered",
        source = """
visualizer layered

StartNode > AuthSequence > DataProcessingTree > FinishNode

{AuthSequence; Authentication Handshake
    visualizer native_sequence
    Client > "1. SYN" Server
    Server > "2. SYN-ACK" Client
    Client > "3. ACK" Server
}

{DataProcessingTree; Decision & Routing Hierarchy
    visualizer tree
    Router > (FastPath, DeepInspection)
    DeepInspection > (PayloadScanner, Quarantine)
}
""".trimIndent(),
    ),
    DiagramExample(
        title = "Native Sankey Flow",
        visualizer = "sankey",
        source = """
visualizer sankey

enter[Customer\nenter] > (ad 700, search 200, ext 100)
(ad 399, search 50, ext 75) > mobile
(ad 301, search 150, ext 25) > desktop
(mobile 393, desktop 357) > browse
(mobile 131, desktop 119) > exit
""".trimIndent(),
    ),
    DiagramExample(
        title = "4-Set Venn Diagram",
        visualizer = "venn",
        source = """
visualizer venn

info[information\n(data)] #facc15
story[story\n(concept)] #38bdf8
goal[goal\n(function)] #ec4899
visual[visual form\n(metaphor)] #cbd5e1

(info, story) > [research doc]
(story, goal) > [prototype]
(goal, visual) > [template]
(info, visual) > [data art]
(info, story, goal, visual) > [successful\nvisualization]
""".trimIndent(),
    ),
    DiagramExample(
        title = "Layered Architecture",
        visualizer = "layered",
        source = """
visualizer layered
theme { background: transparent }

gw[API Gateway] #2563eb > "HTTPS" (
    auth[Auth Service] #7c3aed,
    orders[Order Service] #059669
)
database db[PostgreSQL] #4f46e5
(auth, orders) > db
""".trimIndent(),
    ),
)

