package com.diagrammer.ffi

import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer
import java.io.File

private interface AndroidDiagrammerNativeLib : Library {
    fun diagrammer_render(input: String, visualizer: String): Pointer?
    fun diagrammer_render_with_files(input: String, visualizer: String, filesJson: String?): Pointer?
    fun diagrammer_list_visualizers(): Pointer?
    fun diagrammer_free_string(ptr: Pointer?)
}

private object AndroidNativeLoader {
    val lib: AndroidDiagrammerNativeLib? by lazy {
        // 1. Real Android device/emulator: load bundled jniLibs/<abi>/libdiagrammer_ffi.so
        runCatching {
            Native.load("diagrammer_ffi", AndroidDiagrammerNativeLib::class.java)
        }.getOrNull() ?: run {
            // 2. Host JVM fallback (Android Compose Preview / Layoutlib on macOS/Linux/Windows):
            //    locate target/release/libdiagrammer_ffi.{dylib,so,dll} if available.
            val os = System.getProperty("os.name").orEmpty().lowercase()
            val libFile = when {
                "mac" in os -> "libdiagrammer_ffi.dylib"
                "win" in os -> "diagrammer_ffi.dll"
                else -> "libdiagrammer_ffi.so"
            }
            val candidates = listOf(
                File(System.getProperty("user.dir").orEmpty(), "../target/release/$libFile"),
                File(System.getProperty("user.dir").orEmpty(), "target/release/$libFile"),
                File("/Users/ede/src/diagrammer/target/release/$libFile"),
            )
            val found = candidates.firstOrNull { it.isFile }
            if (found != null) {
                runCatching {
                    Native.load(found.absolutePath, AndroidDiagrammerNativeLib::class.java)
                }.getOrNull()
            } else {
                null
            }
        }
    }

    fun consumeString(ptr: Pointer?): String {
        val loaded = lib ?: return """{"ok":false,"error":"Diagrammer native library unavailable"}"""
        if (ptr == null) return """{"ok":false,"error":"Null pointer returned from Rust FFI"}"""
        return try {
            ptr.getString(0, "UTF-8")
        } finally {
            loaded.diagrammer_free_string(ptr)
        }
    }
}

actual object DiagrammerEngine {
    actual fun render(input: String, visualizer: String): RenderResult {
        val loaded = AndroidNativeLoader.lib
            ?: return RenderResult.Failure("Diagrammer FFI native library not loaded")
        val raw = AndroidNativeLoader.consumeString(loaded.diagrammer_render(input, visualizer))
        return decodeEnvelope(raw)
    }

    actual fun renderWithFiles(input: String, visualizer: String, filesJson: String?): RenderResult {
        val loaded = AndroidNativeLoader.lib
            ?: return RenderResult.Failure("Diagrammer FFI native library not loaded")
        val raw = AndroidNativeLoader.consumeString(
            loaded.diagrammer_render_with_files(input, visualizer, filesJson),
        )
        return decodeEnvelope(raw)
    }

    actual fun listVisualizers(): List<VisualizerInfo> {
        val loaded = AndroidNativeLoader.lib ?: return fallbackVisualizers()
        return runCatching {
            val raw = AndroidNativeLoader.consumeString(loaded.diagrammer_list_visualizers())
            ffiJson.decodeFromString<List<VisualizerInfo>>(raw)
        }.getOrElse { fallbackVisualizers() }
    }

    private fun fallbackVisualizers(): List<VisualizerInfo> = listOf(
        VisualizerInfo("flowchart", "Flowchart"),
        VisualizerInfo("layered", "Layered"),
        VisualizerInfo("state", "State Machine"),
        VisualizerInfo("sequence", "Sequence"),
        VisualizerInfo("sankey", "Sankey"),
        VisualizerInfo("dot", "Graphviz DOT"),
        VisualizerInfo("mermaid", "Mermaid"),
    )

    private fun decodeEnvelope(raw: String): RenderResult {
        val env = ffiJson.decodeFromString<FfiEnvelope>(raw)
        return if (env.ok && env.output != null) {
            RenderResult.Success(env.output)
        } else {
            RenderResult.Failure(env.error ?: "Unknown Diagrammer FFI error")
        }
    }
}
