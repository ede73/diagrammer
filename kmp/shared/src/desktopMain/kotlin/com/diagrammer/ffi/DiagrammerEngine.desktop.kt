package com.diagrammer.ffi

import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer
import java.io.File

private interface DiagrammerNativeLib : Library {
    fun diagrammer_render(input: String, visualizer: String): Pointer?
    fun diagrammer_render_with_files(input: String, visualizer: String, filesJson: String?): Pointer?
    fun diagrammer_list_visualizers(): Pointer?
    fun diagrammer_free_string(ptr: Pointer?)
}

private object NativeLoader {
    val lib: DiagrammerNativeLib by lazy {
        val osName = System.getProperty("os.name").lowercase()
        val libFileName = when {
            osName.contains("mac") -> "libdiagrammer_ffi.dylib"
            osName.contains("win") -> "diagrammer_ffi.dll"
            else -> "libdiagrammer_ffi.so"
        }

        // Resolve from bundled app resources, diagrammer.ffi.dir (../target/release), or system search
        val candidateDirs = listOfNotNull(
            System.getProperty("compose.application.resources.dir"),
            System.getProperty("diagrammer.ffi.dir"),
            File("../target/release").canonicalPath,
            File("../../target/release").canonicalPath,
        )
        val explicitPath = candidateDirs
            .map { File(it, libFileName) }
            .firstOrNull { it.exists() }
            ?.absolutePath

        if (explicitPath != null) {
            Native.load(explicitPath, DiagrammerNativeLib::class.java)
        } else {
            Native.load("diagrammer_ffi", DiagrammerNativeLib::class.java)
        }
    }

    fun consumeString(ptr: Pointer?): String {
        if (ptr == null) return """{"ok":false,"error":"Null pointer returned from Rust FFI"}"""
        return try {
            ptr.getString(0, "UTF-8")
        } finally {
            lib.diagrammer_free_string(ptr)
        }
    }
}

actual object DiagrammerEngine {
    actual fun render(input: String, visualizer: String): RenderResult {
        val raw = NativeLoader.consumeString(NativeLoader.lib.diagrammer_render(input, visualizer))
        return decodeEnvelope(raw)
    }

    actual fun renderWithFiles(input: String, visualizer: String, filesJson: String?): RenderResult {
        val raw = NativeLoader.consumeString(
            NativeLoader.lib.diagrammer_render_with_files(input, visualizer, filesJson),
        )
        return decodeEnvelope(raw)
    }

    actual fun listVisualizers(): List<VisualizerInfo> {
        val raw = NativeLoader.consumeString(NativeLoader.lib.diagrammer_list_visualizers())
        return ffiJson.decodeFromString<List<VisualizerInfo>>(raw)
    }

    private fun decodeEnvelope(raw: String): RenderResult {
        val env = ffiJson.decodeFromString<FfiEnvelope>(raw)
        return if (env.ok && env.output != null) {
            RenderResult.Success(env.output)
        } else {
            RenderResult.Failure(env.error ?: "Unknown Diagrammer FFI error")
        }
    }
}

