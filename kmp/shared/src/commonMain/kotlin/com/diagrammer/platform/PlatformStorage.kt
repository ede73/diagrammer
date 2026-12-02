package com.diagrammer.platform

import com.diagrammer.ffi.DiagramExample

data class SavedDiagram(
    val name: String,
    val visualizer: String,
    val source: String,
)

expect object PlatformStorage {
    // Load all extra repo test_inputs .txt examples (Desktop) or empty list (Android).
    fun loadRepoExamples(): List<DiagramExample>

    /** Saved user diagrams persisted locally. */
    fun listSavedDiagrams(): List<SavedDiagram>
    fun saveDiagram(diagram: SavedDiagram): Result<Unit>
    fun deleteSavedDiagram(name: String): Result<Unit>

    /** Native file Export SVG / Import & Export Diagrammer source. Returns status message. */
    fun exportSvg(defaultFileName: String, svgContent: String): Result<String>
    fun exportSource(defaultFileName: String, sourceContent: String): Result<String>
    fun importSource(): Result<Pair<String, String>?>
}
