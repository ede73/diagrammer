package com.diagrammer.platform

import com.diagrammer.ffi.DiagramExample

actual object PlatformStorage {
    private val memoryStore = mutableMapOf<String, SavedDiagram>()

    actual fun loadRepoExamples(): List<DiagramExample> = emptyList()

    actual fun listSavedDiagrams(): List<SavedDiagram> =
        memoryStore.values.sortedBy { it.name.lowercase() }

    actual fun saveDiagram(diagram: SavedDiagram): Result<Unit> = runCatching {
        memoryStore[diagram.name] = diagram
    }

    actual fun deleteSavedDiagram(name: String): Result<Unit> = runCatching {
        memoryStore.remove(name)
    }

    actual fun exportSvg(defaultFileName: String, svgContent: String): Result<String> =
        Result.success("SVG ready (${svgContent.length} bytes)")

    actual fun exportSource(defaultFileName: String, sourceContent: String): Result<String> =
        Result.success("Source ready (${sourceContent.length} chars)")

    actual fun importSource(): Result<Pair<String, String>?> = Result.success(null)
}

