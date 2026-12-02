package com.diagrammer.platform

import com.diagrammer.ffi.DiagramExample
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.awt.FileDialog
import java.awt.Frame
import java.io.File

@Serializable
private data class SavedDiagramDto(
    val name: String,
    val visualizer: String,
    val source: String,
)

actual object PlatformStorage {
    private val json = Json { prettyPrint = true; ignoreUnknownKeys = true }

    private fun savedDir(): File {
        val override = System.getProperty("diagrammer.saved.dir")
        val dir = if (!override.isNullOrBlank()) File(override) else File(System.getProperty("user.home"), ".diagrammer/saved")
        if (!dir.exists()) dir.mkdirs()
        return dir
    }

    private fun testInputsDir(): File? {
        val candidates = listOf(
            System.getProperty("diagrammer.examples.dir")?.let { File(it) },
            File("../tests/test_inputs"),
            File("tests/test_inputs"),
        ).filterNotNull()
        return candidates.firstOrNull { it.isDirectory }
    }

    actual fun loadRepoExamples(): List<DiagramExample> {
        val dir = testInputsDir() ?: return emptyList()
        val visHint = Regex("(?m)^\\s*visualizer\\s+([a-zA-Z0-9_-]+)")
        return dir.listFiles { f -> f.isFile && f.extension.equals("txt", ignoreCase = true) }
            ?.sortedBy { it.name.lowercase() }
            ?.mapNotNull { file ->
                runCatching {
                    val src = file.readText()
                    val vis = visHint.find(src)?.groupValues?.getOrNull(1)?.lowercase() ?: "layered"
                    DiagramExample(
                        title = file.name,
                        visualizer = vis,
                        source = src,
                    )
                }.getOrNull()
            }
            ?: emptyList()
    }

    actual fun listSavedDiagrams(): List<SavedDiagram> {
        val dir = savedDir()
        return dir.listFiles { f -> f.isFile && f.extension == "json" }
            ?.sortedBy { it.name.lowercase() }
            ?.mapNotNull { f ->
                runCatching {
                    val dto = json.decodeFromString<SavedDiagramDto>(f.readText())
                    SavedDiagram(dto.name, dto.visualizer, dto.source)
                }.getOrNull()
            }
            ?: emptyList()
    }

    actual fun saveDiagram(diagram: SavedDiagram): Result<Unit> = runCatching {
        val slug = diagram.name.trim().replace(Regex("[^a-zA-Z0-9._-]+"), "_").ifBlank { "untitled" }
        val file = File(savedDir(), "$slug.json")
        val dto = SavedDiagramDto(diagram.name.trim().ifBlank { slug }, diagram.visualizer, diagram.source)
        file.writeText(json.encodeToString(dto))
    }

    actual fun deleteSavedDiagram(name: String): Result<Unit> = runCatching {
        val slug = name.trim().replace(Regex("[^a-zA-Z0-9._-]+"), "_")
        val exact = File(savedDir(), "$slug.json")
        if (exact.exists()) {
            exact.delete()
        } else {
            savedDir().listFiles { f -> f.extension == "json" }?.forEach { f ->
                val dto = runCatching { json.decodeFromString<SavedDiagramDto>(f.readText()) }.getOrNull()
                if (dto?.name == name) f.delete()
            }
        }
    }

    actual fun exportSvg(defaultFileName: String, svgContent: String): Result<String> = runCatching {
        val dialog = FileDialog(null as Frame?, "Export SVG", FileDialog.SAVE).apply {
            file = if (defaultFileName.endsWith(".svg")) defaultFileName else "$defaultFileName.svg"
            isVisible = true
        }
        val dir = dialog.directory ?: return Result.success("Export cancelled")
        val name = dialog.file ?: return Result.success("Export cancelled")
        val out = File(dir, name)
        out.writeText(svgContent)
        "Exported SVG → ${out.name}"
    }

    actual fun exportSource(defaultFileName: String, sourceContent: String): Result<String> = runCatching {
        val dialog = FileDialog(null as Frame?, "Export Diagrammer Source", FileDialog.SAVE).apply {
            file = if (defaultFileName.endsWith(".txt")) defaultFileName else "$defaultFileName.txt"
            isVisible = true
        }
        val dir = dialog.directory ?: return Result.success("Export cancelled")
        val name = dialog.file ?: return Result.success("Export cancelled")
        val out = File(dir, name)
        out.writeText(sourceContent)
        "Exported source → ${out.name}"
    }

    actual fun importSource(): Result<Pair<String, String>?> = runCatching {
        val dialog = FileDialog(null as Frame?, "Import Diagrammer File", FileDialog.LOAD).apply {
            isVisible = true
        }
        val dir = dialog.directory ?: return Result.success(null)
        val name = dialog.file ?: return Result.success(null)
        val file = File(dir, name)
        file.nameWithoutExtension to file.readText()
    }
}

