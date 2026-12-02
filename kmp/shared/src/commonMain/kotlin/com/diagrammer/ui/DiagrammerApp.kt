package com.diagrammer.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.diagrammer.ffi.BuiltinExamples
import com.diagrammer.ffi.DiagramExample
import com.diagrammer.ffi.DiagrammerEngine
import com.diagrammer.ffi.RenderResult
import com.diagrammer.ffi.VisualizerInfo
import com.diagrammer.platform.PlatformStorage
import com.diagrammer.platform.SavedDiagram
import kotlinx.coroutines.launch

private data class AppPalette(
    val canvasBg: Color,
    val chromeBg: Color,
    val editorBg: Color,
    val panelBg: Color,
    val elevatedBg: Color,
    val border: Color,
    val accent: Color,
    val accentMuted: Color,
    val emerald: Color,
    val textPrimary: Color,
    val textSecondary: Color,
    val textMuted: Color,
    val dotColor: Color,
    val errorBg: Color,
    val errorText: Color,
)

private fun paletteFor(dark: Boolean): AppPalette = if (dark) {
    AppPalette(
        canvasBg = Color(0xFF0B1120),
        chromeBg = Color(0xFF0F172A),
        editorBg = Color(0xFF111827),
        panelBg = Color(0xFF131C31),
        elevatedBg = Color(0xFF1E293B),
        border = Color(0xFF273549),
        accent = Color(0xFF38BDF8),
        accentMuted = Color(0x2638BDF8),
        emerald = Color(0xFF10B981),
        textPrimary = Color(0xFFF1F5F9),
        textSecondary = Color(0xFFCBD5E1),
        textMuted = Color(0xFF64748B),
        dotColor = Color(0xFF1E293B),
        errorBg = Color(0xFF2D1215),
        errorText = Color(0xFFFCA5A5),
    )
} else {
    AppPalette(
        canvasBg = Color(0xFFF8FAFC),
        chromeBg = Color(0xFFFFFFFF),
        editorBg = Color(0xFFFFFFFF),
        panelBg = Color(0xFFF1F5F9),
        elevatedBg = Color(0xFFE2E8F0),
        border = Color(0xFFCBD5E1),
        accent = Color(0xFF2563EB),
        accentMuted = Color(0x1F2563EB),
        emerald = Color(0xFF059669),
        textPrimary = Color(0xFF0F172A),
        textSecondary = Color(0xFF334155),
        textMuted = Color(0xFF64748B),
        dotColor = Color(0xFFCBD5E1),
        errorBg = Color(0xFFFEF2F2),
        errorText = Color(0xFFB91C1C),
    )
}

@Composable
fun DiagrammerApp() {
    var darkTheme by remember { mutableStateOf(true) }
    val p = remember(darkTheme) { paletteFor(darkTheme) }

    val visualizers = remember { DiagrammerEngine.listVisualizers() }
    val repoExamples = remember { PlatformStorage.loadRepoExamples() }
    var savedDiagrams by remember { mutableStateOf(PlatformStorage.listSavedDiagrams()) }
    var currentDocName by remember { mutableStateOf(BuiltinExamples.first().title) }
    var activeExampleTitle by remember { mutableStateOf(BuiltinExamples.first().title) }
    var selectedVisualizer by remember { mutableStateOf(BuiltinExamples.first().visualizer) }
    var lockHints by remember { mutableStateOf(false) }
    var code by remember { mutableStateOf(BuiltinExamples.first().source) }
    var showSaveDialog by remember { mutableStateOf(false) }

    var showShapesToolbar by remember { mutableStateOf(false) }
    var shapesTab by remember { mutableStateOf(0) } // 0 = Shapes, 1 = Connectors
    var showSnippetsSidebar by remember { mutableStateOf(false) }
    var previewTab by remember { mutableStateOf(0) } // 0 = Preview, 1 = Raw SVG
    var mobileMode by remember { mutableStateOf(0) } // 0 = Diagram, 1 = Code
    var zoom by remember { mutableStateOf(1f) }
    var resetKey by remember { mutableStateOf(0) }
    var selectedNode by remember { mutableStateOf<CanvasNodeInfo?>(null) }
    var statusBanner by remember { mutableStateOf<String?>(null) }

    val drawerState = rememberDrawerState(initialValue = DrawerValue.Closed)
    val scope = rememberCoroutineScope()

    val effectiveVisualizer = remember(code, selectedVisualizer, lockHints, visualizers) {
        if (!lockHints) {
            val hint = extractVisualizerHint(code)
            if (hint != null && visualizers.any { it.id == hint }) hint else selectedVisualizer
        } else {
            selectedVisualizer
        }
    }

    val renderResult = remember(code, effectiveVisualizer) {
        DiagrammerEngine.render(code, effectiveVisualizer)
    }

    val appendSnippet: (String) -> Unit = { snippet ->
        val sep = if (code.isEmpty() || code.endsWith("\n")) "" else "\n"
        code = "$code$sep$snippet\n"
    }

    val colorScheme = if (darkTheme) {
        darkColorScheme(
            background = p.canvasBg,
            surface = p.chromeBg,
            surfaceVariant = p.panelBg,
            primary = p.accent,
            secondary = p.emerald,
            onBackground = p.textPrimary,
            onSurface = p.textPrimary,
            outline = p.border,
        )
    } else {
        lightColorScheme(
            background = p.canvasBg,
            surface = p.chromeBg,
            surfaceVariant = p.panelBg,
            primary = p.accent,
            secondary = p.emerald,
            onBackground = p.textPrimary,
            onSurface = p.textPrimary,
            outline = p.border,
        )
    }

    MaterialTheme(colorScheme = colorScheme) {
        ModalNavigationDrawer(
            drawerState = drawerState,
            scrimColor = Color(0x99000000),
            drawerContent = {
                AppNavigationDrawer(
                    p = p,
                    darkTheme = darkTheme,
                    activeExampleTitle = activeExampleTitle,
                    repoExamples = repoExamples,
                    savedDiagrams = savedDiagrams,
                    onSelectExample = { ex ->
                        activeExampleTitle = ex.title
                        currentDocName = ex.title.removeSuffix(".txt")
                        code = ex.source
                        selectedVisualizer = ex.visualizer
                        lockHints = false
                        selectedNode = null
                        zoom = 1f
                        resetKey++
                        statusBanner = "Loaded ${ex.title}"
                        scope.launch { drawerState.close() }
                    },
                    onLoadSaved = { saved ->
                        activeExampleTitle = saved.name
                        currentDocName = saved.name
                        code = saved.source
                        selectedVisualizer = saved.visualizer
                        lockHints = false
                        selectedNode = null
                        zoom = 1f
                        resetKey++
                        statusBanner = "Loaded saved: ${saved.name}"
                        scope.launch { drawerState.close() }
                    },
                    onDeleteSaved = { name ->
                        PlatformStorage.deleteSavedDiagram(name)
                        savedDiagrams = PlatformStorage.listSavedDiagrams()
                        statusBanner = "Deleted saved: $name"
                    },
                    onSaveCurrent = {
                        showSaveDialog = true
                        scope.launch { drawerState.close() }
                    },
                    onImportFile = {
                        scope.launch { drawerState.close() }
                        PlatformStorage.importSource().onSuccess { imported ->
                            if (imported != null) {
                                currentDocName = imported.first
                                activeExampleTitle = imported.first
                                code = imported.second
                                lockHints = false
                                selectedNode = null
                                zoom = 1f
                                resetKey++
                                statusBanner = "Imported ${imported.first}"
                            }
                        }.onFailure { err ->
                            statusBanner = "Import failed: ${err.message}"
                        }
                    },
                    onExportSource = {
                        scope.launch { drawerState.close() }
                        PlatformStorage.exportSource(currentDocName, code)
                            .onSuccess { statusBanner = it }
                            .onFailure { statusBanner = "Export failed: ${it.message}" }
                    },
                    onExportSvg = {
                        scope.launch { drawerState.close() }
                        val svg = (renderResult as? RenderResult.Success)?.svg
                        if (svg != null) {
                            PlatformStorage.exportSvg(currentDocName, svg)
                                .onSuccess { statusBanner = it }
                                .onFailure { statusBanner = "Export SVG failed: ${it.message}" }
                        } else {
                            statusBanner = "Fix diagram errors before exporting SVG"
                        }
                    },
                    onToggleTheme = { darkTheme = !darkTheme },
                    onToggleShapes = {
                        showShapesToolbar = !showShapesToolbar
                        scope.launch { drawerState.close() }
                    },
                    onToggleSnippets = {
                        showSnippetsSidebar = !showSnippetsSidebar
                        scope.launch { drawerState.close() }
                    },
                )
            },
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .background(p.canvasBg),
            ) {
                TopHeaderBar(
                    p = p,
                    darkTheme = darkTheme,
                    visualizers = visualizers,
                    effectiveVisualizer = effectiveVisualizer,
                    lockHints = lockHints,
                    showShapesToolbar = showShapesToolbar,
                    showSnippetsSidebar = showSnippetsSidebar,
                    onOpenDrawer = { scope.launch { drawerState.open() } },
                    onSelectVisualizer = { visId ->
                        selectedVisualizer = visId
                        lockHints = true
                        zoom = 1f
                        resetKey++
                    },
                    onToggleLockHints = { lockHints = !lockHints },
                    onToggleShapes = { showShapesToolbar = !showShapesToolbar },
                    onToggleSnippets = { showSnippetsSidebar = !showSnippetsSidebar },
                    onSaveClick = { showSaveDialog = true },
                    onExportSvgClick = {
                        val svg = (renderResult as? RenderResult.Success)?.svg
                        if (svg != null) {
                            PlatformStorage.exportSvg(currentDocName, svg)
                                .onSuccess { statusBanner = it }
                                .onFailure { statusBanner = "Export failed: ${it.message}" }
                        }
                    },
                    onToggleTheme = { darkTheme = !darkTheme },
                )

                // Pullout: Shapes & Connectors Accordion Strip
                AnimatedVisibility(visible = showShapesToolbar) {
                    ShapesAndConnectorsStrip(
                        p = p,
                        activeTab = shapesTab,
                        onSelectTab = { shapesTab = it },
                        onInsert = appendSnippet,
                        onClose = { showShapesToolbar = false },
                    )
                }

                // Main Adaptive Workspace
                BoxWithConstraints(modifier = Modifier.weight(1f).fillMaxWidth()) {
                    val isWide = maxWidth >= 780.dp
                    if (isWide) {
                        Row(modifier = Modifier.fillMaxSize()) {
                            // Pullout: Left Snippets Sidebar
                            AnimatedVisibility(visible = showSnippetsSidebar) {
                                SnippetsSidebar(
                                    p = p,
                                    onInsert = appendSnippet,
                                    onClose = { showSnippetsSidebar = false },
                                )
                            }

                            CodeEditorPane(
                                p = p,
                                darkTheme = darkTheme,
                                code = code,
                                onCodeChange = { code = it },
                                onReset = {
                                    val ex = (BuiltinExamples + repoExamples).firstOrNull { it.title == activeExampleTitle }
                                        ?: BuiltinExamples.first()
                                    code = ex.source
                                    selectedVisualizer = ex.visualizer
                                },
                                onClear = { code = "" },
                                showSymbolBar = false,
                                modifier = Modifier
                                    .weight(0.42f)
                                    .fillMaxHeight(),
                            )

                            Box(
                                modifier = Modifier
                                    .width(1.dp)
                                    .fillMaxHeight()
                                    .background(p.border),
                            )

                            DiagramPreviewPane(
                                p = p,
                                result = renderResult,
                                activeVisualizerName = visualizers.firstOrNull { it.id == effectiveVisualizer }?.name
                                    ?: effectiveVisualizer,
                                previewTab = previewTab,
                                onSelectPreviewTab = { previewTab = it },
                                zoom = zoom,
                                resetKey = resetKey,
                                selectedNode = selectedNode,
                                statusBanner = statusBanner,
                                onZoomChange = { zoom = it },
                                onResetView = {
                                    zoom = 1f
                                    resetKey++
                                },
                                onNodeClick = { node ->
                                    selectedNode = node
                                    statusBanner = null
                                },
                                onDismissNodeEditor = { selectedNode = null },
                                onUpdateNode = { nodeId, newLabel, newColor ->
                                    code = updateNodeInSource(code, nodeId, newLabel, newColor)
                                    selectedNode = selectedNode?.copy(
                                        label = newLabel ?: selectedNode!!.label,
                                        fillHex = newColor ?: selectedNode!!.fillHex,
                                    )
                                },
                                onNodeConnect = { src, dst ->
                                    appendSnippet("$src > $dst")
                                    statusBanner = "Connected $src > $dst"
                                },
                                modifier = Modifier
                                    .weight(0.58f)
                                    .fillMaxHeight(),
                            )
                        }
                    } else {
                        // Mobile Phone: Finger-first Full-Screen Diagram | Code mode
                        Column(modifier = Modifier.fillMaxSize()) {
                            Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                                if (mobileMode == 0) {
                                    DiagramPreviewPane(
                                        p = p,
                                        result = renderResult,
                                        activeVisualizerName = visualizers.firstOrNull { it.id == effectiveVisualizer }?.name
                                            ?: effectiveVisualizer,
                                        previewTab = previewTab,
                                        onSelectPreviewTab = { previewTab = it },
                                        zoom = zoom,
                                        resetKey = resetKey,
                                        selectedNode = selectedNode,
                                        statusBanner = statusBanner,
                                        onZoomChange = { zoom = it },
                                        onResetView = {
                                            zoom = 1f
                                            resetKey++
                                        },
                                        onNodeClick = { node ->
                                            selectedNode = node
                                            statusBanner = null
                                        },
                                        onDismissNodeEditor = { selectedNode = null },
                                        onUpdateNode = { nodeId, newLabel, newColor ->
                                            code = updateNodeInSource(code, nodeId, newLabel, newColor)
                                            selectedNode = selectedNode?.copy(
                                                label = newLabel ?: selectedNode!!.label,
                                                fillHex = newColor ?: selectedNode!!.fillHex,
                                            )
                                        },
                                        onNodeConnect = { src, dst ->
                                            appendSnippet("$src > $dst")
                                            statusBanner = "Connected $src > $dst"
                                        },
                                        modifier = Modifier.fillMaxSize(),
                                    )
                                } else {
                                    CodeEditorPane(
                                        p = p,
                                        darkTheme = darkTheme,
                                        code = code,
                                        onCodeChange = { code = it },
                                        onReset = {
                                            val ex = (BuiltinExamples + repoExamples).firstOrNull { it.title == activeExampleTitle }
                                                ?: BuiltinExamples.first()
                                            code = ex.source
                                        },
                                        onClear = { code = "" },
                                        showSymbolBar = true,
                                        modifier = Modifier.fillMaxSize(),
                                    )
                                }
                            }
                            MobileBottomBar(
                                p = p,
                                mobileMode = mobileMode,
                                onSelectMode = { mobileMode = it },
                            )
                        }
                    }
                }
            }

            if (showSaveDialog) {
                SaveDiagramDialog(
                    p = p,
                    initialName = currentDocName,
                    onDismiss = { showSaveDialog = false },
                    onConfirm = { name ->
                        val clean = name.trim().ifBlank { "Untitled" }
                        currentDocName = clean
                        PlatformStorage.saveDiagram(SavedDiagram(clean, effectiveVisualizer, code))
                            .onSuccess {
                                savedDiagrams = PlatformStorage.listSavedDiagrams()
                                statusBanner = "Saved '$clean'"
                            }
                            .onFailure { statusBanner = "Save failed: ${it.message}" }
                        showSaveDialog = false
                    },
                )
            }
        }
    }
}

@Composable
private fun TopHeaderBar(
    p: AppPalette,
    darkTheme: Boolean,
    visualizers: List<VisualizerInfo>,
    effectiveVisualizer: String,
    lockHints: Boolean,
    showShapesToolbar: Boolean,
    showSnippetsSidebar: Boolean,
    onOpenDrawer: () -> Unit,
    onSelectVisualizer: (String) -> Unit,
    onToggleLockHints: () -> Unit,
    onToggleShapes: () -> Unit,
    onToggleSnippets: () -> Unit,
    onSaveClick: () -> Unit,
    onExportSvgClick: () -> Unit,
    onToggleTheme: () -> Unit,
) {
    var visMenuExpanded by remember { mutableStateOf(false) }

    Column(modifier = Modifier.fillMaxWidth().background(p.chromeBg)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(48.dp)
                .padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            // Hamburger button
            HeaderChipButton(
                p = p,
                text = "☰",
                active = false,
                onClick = onOpenDrawer,
            )

            // Brand mark + title + Rust FFI badge
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(7.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(22.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(p.accent),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "D",
                        color = Color(0xFF0B1120),
                        fontSize = 13.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                }
                Text(
                    text = "Diagrammer",
                    color = p.textPrimary,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                )
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(4.dp))
                        .background(p.emerald.copy(alpha = 0.16f))
                        .border(1.dp, p.emerald.copy(alpha = 0.35f), RoundedCornerShape(4.dp))
                        .padding(horizontal = 6.dp, vertical = 2.dp),
                ) {
                    Text(
                        text = "RUST FFI",
                        color = p.emerald,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold,
                        letterSpacing = 0.6.sp,
                    )
                }
            }

            Spacer(Modifier.weight(1f))

            // Snippets pullout toggle
            HeaderChipButton(
                p = p,
                text = if (showSnippetsSidebar) "▾ Snippets" else "▸ Snippets",
                active = showSnippetsSidebar,
                onClick = onToggleSnippets,
            )

            // Shapes & Connectors pullout toggle
            HeaderChipButton(
                p = p,
                text = if (showShapesToolbar) "▾ Shapes" else "▸ Shapes",
                active = showShapesToolbar,
                onClick = onToggleShapes,
            )

            // Save & Export SVG quick buttons
            HeaderChipButton(
                p = p,
                text = "Save",
                active = false,
                onClick = onSaveClick,
            )
            HeaderChipButton(
                p = p,
                text = "Export SVG",
                active = false,
                onClick = onExportSvgClick,
            )

            // Follow Hints / Lock Visualizer toggle
            HeaderChipButton(
                p = p,
                text = if (lockHints) "Locked" else "Auto",
                active = lockHints,
                onClick = onToggleLockHints,
            )

            // Visualizer dropdown pill
            Box {
                val activeName = visualizers.firstOrNull { it.id == effectiveVisualizer }?.name
                    ?: effectiveVisualizer
                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(7.dp))
                        .background(p.elevatedBg)
                        .border(1.dp, p.border, RoundedCornerShape(7.dp))
                        .clickable { visMenuExpanded = true }
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(7.dp)
                            .clip(CircleShape)
                            .background(p.accent),
                    )
                    Text(
                        text = activeName,
                        color = p.textPrimary,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text("▾", color = p.textMuted, fontSize = 11.sp)
                }

                DropdownMenu(
                    expanded = visMenuExpanded,
                    onDismissRequest = { visMenuExpanded = false },
                    modifier = Modifier
                        .background(p.panelBg)
                        .border(1.dp, p.border, RoundedCornerShape(8.dp)),
                ) {
                    visualizers.forEach { vis ->
                        val isSelected = vis.id == effectiveVisualizer
                        DropdownMenuItem(
                            text = {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(6.dp)
                                            .clip(CircleShape)
                                            .background(if (isSelected) p.accent else Color.Transparent),
                                    )
                                    Text(
                                        text = vis.name,
                                        color = if (isSelected) p.accent else p.textPrimary,
                                        fontSize = 13.sp,
                                        fontWeight = if (isSelected) FontWeight.SemiBold else FontWeight.Normal,
                                    )
                                }
                            },
                            onClick = {
                                onSelectVisualizer(vis.id)
                                visMenuExpanded = false
                            },
                        )
                    }
                }
            }

            // Theme toggle
            HeaderChipButton(
                p = p,
                text = if (darkTheme) "☀" else "☾",
                active = false,
                onClick = onToggleTheme,
            )
        }
        Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(p.border))
    }
}

@Composable
private fun HeaderChipButton(
    p: AppPalette,
    text: String,
    active: Boolean,
    onClick: () -> Unit,
) {
    val bg = if (active) p.accentMuted else p.elevatedBg.copy(alpha = 0.65f)
    val border = if (active) p.accent.copy(alpha = 0.6f) else p.border
    val fg = if (active) p.accent else p.textSecondary
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(7.dp))
            .background(bg)
            .border(1.dp, border, RoundedCornerShape(7.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            color = fg,
            fontSize = 12.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
        )
    }
}

@Composable
private fun ShapesAndConnectorsStrip(
    p: AppPalette,
    activeTab: Int,
    onSelectTab: (Int) -> Unit,
    onInsert: (String) -> Unit,
    onClose: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth().background(p.panelBg)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            HeaderChipButton(p, "Shapes (${ShapePaletteItems.size})", activeTab == 0) { onSelectTab(0) }
            HeaderChipButton(p, "Connectors (${ConnectorPaletteItems.size})", activeTab == 1) { onSelectTab(1) }
            Spacer(Modifier.weight(1f))
            Text(
                text = "Click any item to insert into code",
                color = p.textMuted,
                fontSize = 11.sp,
            )
            HeaderChipButton(p, "✕", false, onClose)
        }

        val items = if (activeTab == 0) ShapePaletteItems else ConnectorPaletteItems
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(start = 12.dp, end = 12.dp, bottom = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            items.forEach { item ->
                Column(
                    modifier = Modifier
                        .clip(RoundedCornerShape(6.dp))
                        .background(p.elevatedBg)
                        .border(1.dp, p.border, RoundedCornerShape(6.dp))
                        .clickable { onInsert(item.snippet) }
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(
                        text = item.glyph,
                        color = p.accent,
                        fontSize = 15.sp,
                    )
                    Text(
                        text = item.label,
                        color = p.textSecondary,
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace,
                    )
                }
            }
        }
        Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(p.border))
    }
}

@Composable
private fun SnippetsSidebar(
    p: AppPalette,
    onInsert: (String) -> Unit,
    onClose: () -> Unit,
) {
    Row(modifier = Modifier.width(230.dp).fillMaxHeight()) {
        Column(
            modifier = Modifier
                .weight(1f)
                .fillMaxHeight()
                .background(p.panelBg),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(34.dp)
                    .padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "SNIPPETS",
                    color = p.textMuted,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    letterSpacing = 0.8.sp,
                )
                Spacer(Modifier.weight(1f))
                Text(
                    text = "✕",
                    color = p.textMuted,
                    fontSize = 12.sp,
                    modifier = Modifier.clickable(onClick = onClose).padding(4.dp),
                )
            }
            Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(p.border))
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                SnippetPaletteItems.forEach { item ->
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(7.dp))
                            .background(p.elevatedBg.copy(alpha = 0.7f))
                            .border(1.dp, p.border, RoundedCornerShape(7.dp))
                            .clickable { onInsert(item.snippet) }
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Text(item.glyph, color = p.accent, fontSize = 13.sp)
                            Text(
                                text = item.label,
                                color = p.textPrimary,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                        Spacer(Modifier.height(2.dp))
                        Text(
                            text = item.description,
                            color = p.textMuted,
                            fontSize = 11.sp,
                            maxLines = 2,
                        )
                    }
                }
            }
        }
        Box(modifier = Modifier.width(1.dp).fillMaxHeight().background(p.border))
    }
}

@Composable
private fun AppNavigationDrawer(
    p: AppPalette,
    darkTheme: Boolean,
    activeExampleTitle: String,
    repoExamples: List<DiagramExample>,
    savedDiagrams: List<SavedDiagram>,
    onSelectExample: (DiagramExample) -> Unit,
    onLoadSaved: (SavedDiagram) -> Unit,
    onDeleteSaved: (String) -> Unit,
    onSaveCurrent: () -> Unit,
    onImportFile: () -> Unit,
    onExportSource: () -> Unit,
    onExportSvg: () -> Unit,
    onToggleTheme: () -> Unit,
    onToggleShapes: () -> Unit,
    onToggleSnippets: () -> Unit,
) {
    var searchQuery by remember { mutableStateOf("") }
    val filteredRepo = remember(repoExamples, searchQuery) {
        val q = searchQuery.trim().lowercase()
        if (q.isEmpty()) repoExamples else repoExamples.filter {
            it.title.lowercase().contains(q) || it.visualizer.lowercase().contains(q)
        }
    }

    ModalDrawerSheet(
        drawerContainerColor = p.chromeBg,
        drawerContentColor = p.textPrimary,
        modifier = Modifier.width(310.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(14.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier.padding(vertical = 4.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(28.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(p.accent),
                    contentAlignment = Alignment.Center,
                ) {
                    Text("D", color = Color(0xFF0B1120), fontWeight = FontWeight.ExtraBold, fontSize = 16.sp)
                }
                Column {
                    Text("Diagrammer", color = p.textPrimary, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                    Text("Pure Rust Core · Native FFI", color = p.textMuted, fontSize = 11.sp)
                }
            }

            Spacer(Modifier.height(12.dp))
            Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(p.border))
            Spacer(Modifier.height(10.dp))

            // File Actions (Save / Import / Export)
            Text(
                text = "FILE & EXPORT",
                color = p.textMuted,
                fontSize = 10.sp,
                fontWeight = FontWeight.Bold,
                letterSpacing = 0.9.sp,
                modifier = Modifier.padding(horizontal = 6.dp, vertical = 4.dp),
            )
            Row(
                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                HeaderChipButton(p, "Save", false, onSaveCurrent)
                HeaderChipButton(p, "Import", false, onImportFile)
                HeaderChipButton(p, "Export .txt", false, onExportSource)
                HeaderChipButton(p, "SVG", false, onExportSvg)
            }

            if (savedDiagrams.isNotEmpty()) {
                Spacer(Modifier.height(8.dp))
                Text(
                    text = "SAVED GRAPHS (${savedDiagrams.size})",
                    color = p.textMuted,
                    fontSize = 10.sp,
                    fontWeight = FontWeight.Bold,
                    letterSpacing = 0.9.sp,
                    modifier = Modifier.padding(horizontal = 6.dp, vertical = 4.dp),
                )
                savedDiagrams.forEach { saved ->
                    val selected = saved.name == activeExampleTitle
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 2.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(if (selected) p.accentMuted else Color.Transparent)
                            .clickable { onLoadSaved(saved) }
                            .padding(horizontal = 10.dp, vertical = 7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = saved.name,
                            color = if (selected) p.accent else p.textPrimary,
                            fontSize = 12.sp,
                            modifier = Modifier.weight(1f),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = "✕",
                            color = p.textMuted,
                            fontSize = 11.sp,
                            modifier = Modifier
                                .clickable { onDeleteSaved(saved.name) }
                                .padding(horizontal = 4.dp),
                        )
                    }
                }
            }

            Spacer(Modifier.height(10.dp))
            Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(p.border))
            Spacer(Modifier.height(10.dp))

            Text(
                text = "FEATURED EXAMPLES",
                color = p.textMuted,
                fontSize = 10.sp,
                fontWeight = FontWeight.Bold,
                letterSpacing = 0.9.sp,
                modifier = Modifier.padding(horizontal = 6.dp, vertical = 4.dp),
            )

            BuiltinExamples.forEach { ex ->
                val selected = ex.title == activeExampleTitle
                DrawerExampleRow(p, ex, selected) { onSelectExample(ex) }
            }

            if (repoExamples.isNotEmpty()) {
                Spacer(Modifier.height(12.dp))
                Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(p.border))
                Spacer(Modifier.height(10.dp))

                Text(
                    text = "REPO TEST INPUTS (${filteredRepo.size}/${repoExamples.size})",
                    color = p.textMuted,
                    fontSize = 10.sp,
                    fontWeight = FontWeight.Bold,
                    letterSpacing = 0.9.sp,
                    modifier = Modifier.padding(horizontal = 6.dp, vertical = 4.dp),
                )
                BasicTextField(
                    value = searchQuery,
                    onValueChange = { searchQuery = it },
                    singleLine = true,
                    textStyle = TextStyle(color = p.textPrimary, fontSize = 12.sp, fontFamily = FontFamily.Monospace),
                    cursorBrush = SolidColor(p.accent),
                    decorationBox = { inner ->
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 4.dp)
                                .clip(RoundedCornerShape(6.dp))
                                .background(p.editorBg)
                                .border(1.dp, p.border, RoundedCornerShape(6.dp))
                                .padding(horizontal = 8.dp, vertical = 6.dp),
                        ) {
                            if (searchQuery.isEmpty()) {
                                Text("Filter examples...", color = p.textMuted, fontSize = 12.sp)
                            }
                            inner()
                        }
                    },
                )
                filteredRepo.forEach { ex ->
                    val selected = ex.title == activeExampleTitle
                    DrawerExampleRow(p, ex, selected) { onSelectExample(ex) }
                }
            }

            Spacer(Modifier.height(14.dp))
            Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(p.border))
            Spacer(Modifier.height(12.dp))

            Text(
                text = "PANELS & APPEARANCE",
                color = p.textMuted,
                fontSize = 10.sp,
                fontWeight = FontWeight.Bold,
                letterSpacing = 0.9.sp,
                modifier = Modifier.padding(horizontal = 6.dp, vertical = 4.dp),
            )

            DrawerActionRow(p, "Shapes & Connectors Toolbar", onToggleShapes)
            DrawerActionRow(p, "Snippets Sidebar", onToggleSnippets)
            DrawerActionRow(p, if (darkTheme) "Switch to Light Theme" else "Switch to Dark Theme", onToggleTheme)
        }
    }
}

@Composable
private fun DrawerExampleRow(
    p: AppPalette,
    ex: DiagramExample,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp)
            .clip(RoundedCornerShape(8.dp))
            .background(if (selected) p.accentMuted else Color.Transparent)
            .border(
                width = 1.dp,
                color = if (selected) p.accent.copy(alpha = 0.5f) else Color.Transparent,
                shape = RoundedCornerShape(8.dp),
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = ex.title,
            color = if (selected) p.accent else p.textPrimary,
            fontSize = 12.sp,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
            modifier = Modifier.weight(1f),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Box(
            modifier = Modifier
                .clip(RoundedCornerShape(4.dp))
                .background(p.elevatedBg)
                .padding(horizontal = 6.dp, vertical = 2.dp),
        ) {
            Text(
                text = ex.visualizer,
                color = p.textMuted,
                fontSize = 10.sp,
                fontFamily = FontFamily.Monospace,
            )
        }
    }
}

@Composable
private fun DrawerActionRow(
    p: AppPalette,
    label: String,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp)
            .clip(RoundedCornerShape(8.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text = label, color = p.textSecondary, fontSize = 13.sp)
    }
}

@Composable
private fun CodeEditorPane(
    p: AppPalette,
    darkTheme: Boolean,
    code: String,
    onCodeChange: (String) -> Unit,
    onReset: () -> Unit,
    onClear: () -> Unit,
    showSymbolBar: Boolean,
    modifier: Modifier = Modifier,
) {
    val lineCount = remember(code) { code.count { it == '\n' } + 1 }
    val scrollState = rememberScrollState()
    val syntaxTransform = remember(darkTheme) { DiagrammerSyntaxTransformation(darkTheme) }

    Column(modifier = modifier.background(p.editorBg)) {
        // Editor subheader
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(34.dp)
                .background(p.panelBg)
                .padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = "SOURCE",
                color = p.textMuted,
                fontSize = 11.sp,
                fontWeight = FontWeight.Bold,
                letterSpacing = 0.8.sp,
            )
            Text(
                text = "$lineCount lines",
                color = p.textMuted,
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace,
            )
            Spacer(Modifier.weight(1f))
            Text(
                text = "Reset",
                color = p.textSecondary,
                fontSize = 11.sp,
                modifier = Modifier
                    .clip(RoundedCornerShape(4.dp))
                    .clickable(onClick = onReset)
                    .padding(horizontal = 6.dp, vertical = 3.dp),
            )
            Text(
                text = "Clear",
                color = p.textMuted,
                fontSize = 11.sp,
                modifier = Modifier
                    .clip(RoundedCornerShape(4.dp))
                    .clickable(onClick = onClear)
                    .padding(horizontal = 6.dp, vertical = 3.dp),
            )
        }
        Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(p.border))

        if (showSymbolBar) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(p.panelBg)
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 8.dp, vertical = 5.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                QuickSymbolChips.forEach { sym ->
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(6.dp))
                            .background(p.elevatedBg)
                            .border(1.dp, p.border, RoundedCornerShape(6.dp))
                            .clickable { onCodeChange(code + sym) }
                            .padding(horizontal = 10.dp, vertical = 5.dp),
                    ) {
                        Text(sym.trim(), color = p.accent, fontFamily = FontFamily.Monospace, fontSize = 12.sp)
                    }
                }
            }
            Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(p.border))
        }

        // Line-number gutter + syntax-highlighted editor
        Row(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(scrollState)
                .padding(vertical = 10.dp),
        ) {
            Column(
                modifier = Modifier
                    .width(42.dp)
                    .padding(end = 10.dp),
                horizontalAlignment = Alignment.End,
            ) {
                for (i in 1..lineCount) {
                    Text(
                        text = i.toString(),
                        color = p.textMuted.copy(alpha = 0.65f),
                        fontFamily = FontFamily.Monospace,
                        fontSize = 13.sp,
                        lineHeight = 20.sp,
                    )
                }
            }
            BasicTextField(
                value = code,
                onValueChange = onCodeChange,
                visualTransformation = syntaxTransform,
                textStyle = TextStyle(
                    color = p.textPrimary,
                    fontFamily = FontFamily.Monospace,
                    fontSize = 13.sp,
                    lineHeight = 20.sp,
                ),
                cursorBrush = SolidColor(p.accent),
                modifier = Modifier
                    .weight(1f)
                    .defaultMinSize(minHeight = 400.dp)
                    .padding(end = 12.dp),
            )
        }
    }
}

@Composable
private fun DiagramPreviewPane(
    p: AppPalette,
    result: RenderResult,
    activeVisualizerName: String,
    previewTab: Int,
    onSelectPreviewTab: (Int) -> Unit,
    zoom: Float,
    resetKey: Int,
    selectedNode: CanvasNodeInfo?,
    statusBanner: String?,
    onZoomChange: (Float) -> Unit,
    onResetView: () -> Unit,
    onNodeClick: (CanvasNodeInfo) -> Unit,
    onDismissNodeEditor: () -> Unit,
    onUpdateNode: (nodeId: String, newLabel: String?, newColorHex: String?) -> Unit,
    onNodeConnect: (sourceId: String, targetId: String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.background(p.canvasBg)) {
        // Preview subheader bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(34.dp)
                .background(p.panelBg)
                .padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            SubTabChip(p, "Preview", previewTab == 0) { onSelectPreviewTab(0) }
            SubTabChip(p, "Raw SVG", previewTab == 1) { onSelectPreviewTab(1) }

            Spacer(Modifier.weight(1f))

            if (result is RenderResult.Success) {
                val kb = ((result.svg.length / 102.4f).toInt()) / 10.0
                Text(
                    text = "$activeVisualizerName · ${kb} KB",
                    color = p.textMuted,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                )
            }
        }
        Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(p.border))

        Box(modifier = Modifier.fillMaxSize()) {
            // Subtle dot-grid engineering canvas background
            if (previewTab == 0) {
                Canvas(modifier = Modifier.fillMaxSize()) {
                    val step = 24.dp.toPx()
                    var x = step
                    while (x < size.width) {
                        var y = step
                        while (y < size.height) {
                            drawCircle(color = p.dotColor, radius = 1.2f, center = Offset(x, y))
                            y += step
                        }
                        x += step
                    }
                }
            }

            when (result) {
                is RenderResult.Success -> {
                    if (previewTab == 0) {
                        SvgCanvas(
                            svg = result.svg,
                            zoom = zoom,
                            resetKey = resetKey,
                            selectedNodeId = selectedNode?.id,
                            onZoomChange = onZoomChange,
                            onNodeClick = onNodeClick,
                            onNodeConnect = onNodeConnect,
                            modifier = Modifier.fillMaxSize().padding(16.dp),
                        )

                        // Floating bottom-left Node Inspector (when a node is clicked) or Hint Pill
                        if (selectedNode != null) {
                            NodeInspectorCard(
                                p = p,
                                node = selectedNode,
                                onUpdate = { lbl, col -> onUpdateNode(selectedNode.id, lbl, col) },
                                onClose = onDismissNodeEditor,
                                modifier = Modifier
                                    .align(Alignment.BottomStart)
                                    .padding(14.dp),
                            )
                        } else {
                            Box(
                                modifier = Modifier
                                    .align(Alignment.BottomStart)
                                    .padding(14.dp)
                                    .clip(RoundedCornerShape(7.dp))
                                    .background(p.chromeBg.copy(alpha = 0.88f))
                                    .border(1.dp, p.border, RoundedCornerShape(7.dp))
                                    .padding(horizontal = 10.dp, vertical = 6.dp),
                            ) {
                                Text(
                                    text = statusBanner ?: "Click a node to edit · Drag node → node to connect",
                                    color = if (statusBanner != null) p.emerald else p.textMuted,
                                    fontSize = 11.sp,
                                )
                            }
                        }

                        // Floating bottom-right Zoom Controls pill
                        Row(
                            modifier = Modifier
                                .align(Alignment.BottomEnd)
                                .padding(14.dp)
                                .clip(RoundedCornerShape(8.dp))
                                .background(p.chromeBg.copy(alpha = 0.92f))
                                .border(1.dp, p.border, RoundedCornerShape(8.dp))
                                .padding(horizontal = 4.dp, vertical = 3.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(2.dp),
                        ) {
                            ZoomPillBtn(p, "−") { onZoomChange((zoom - 0.15f).coerceAtLeast(0.25f)) }
                            Text(
                                text = "${(zoom * 100).toInt()}%",
                                color = p.textSecondary,
                                fontSize = 11.sp,
                                fontFamily = FontFamily.Monospace,
                                modifier = Modifier.padding(horizontal = 6.dp),
                            )
                            ZoomPillBtn(p, "+") { onZoomChange((zoom + 0.15f).coerceAtMost(5f)) }
                            Box(modifier = Modifier.width(1.dp).height(14.dp).background(p.border))
                            ZoomPillBtn(p, "Fit", onResetView)
                        }
                    } else {
                        Box(
                            modifier = Modifier
                                .fillMaxSize()
                                .background(p.editorBg)
                                .verticalScroll(rememberScrollState())
                                .padding(14.dp),
                        ) {
                            Text(
                                text = result.svg,
                                color = p.textSecondary,
                                fontFamily = FontFamily.Monospace,
                                fontSize = 12.sp,
                                lineHeight = 18.sp,
                            )
                        }
                    }
                }
                is RenderResult.Failure -> {
                    Surface(
                        color = p.errorBg,
                        shape = RoundedCornerShape(10.dp),
                        border = BorderStroke(1.dp, p.errorText.copy(alpha = 0.35f)),
                        modifier = Modifier
                            .align(Alignment.Center)
                            .padding(24.dp)
                            .widthIn(max = 520.dp),
                    ) {
                        Column(modifier = Modifier.padding(16.dp)) {
                            Text(
                                text = "Parse / Render Error",
                                color = p.errorText,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Bold,
                            )
                            Spacer(Modifier.height(6.dp))
                            Text(
                                text = result.error,
                                color = p.errorText.copy(alpha = 0.9f),
                                fontFamily = FontFamily.Monospace,
                                fontSize = 12.sp,
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun NodeInspectorCard(
    p: AppPalette,
    node: CanvasNodeInfo,
    onUpdate: (newLabel: String?, newColorHex: String?) -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var draftLabel by remember(node.id) { mutableStateOf(node.label) }
    Surface(
        color = p.chromeBg.copy(alpha = 0.96f),
        shape = RoundedCornerShape(10.dp),
        border = BorderStroke(1.dp, p.accent.copy(alpha = 0.5f)),
        modifier = modifier.width(280.dp),
    ) {
        Column(
            modifier = Modifier.padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(4.dp))
                        .background(p.accentMuted)
                        .padding(horizontal = 6.dp, vertical = 2.dp),
                ) {
                    Text(
                        text = node.id,
                        color = p.accent,
                        fontSize = 11.sp,
                        fontFamily = FontFamily.Monospace,
                        fontWeight = FontWeight.Bold,
                    )
                }
                Spacer(Modifier.width(8.dp))
                Text("Edit Node", color = p.textPrimary, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                Spacer(Modifier.weight(1f))
                Text(
                    text = "✕",
                    color = p.textMuted,
                    fontSize = 12.sp,
                    modifier = Modifier.clickable(onClick = onClose).padding(4.dp),
                )
            }

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                BasicTextField(
                    value = draftLabel,
                    onValueChange = { draftLabel = it },
                    singleLine = true,
                    textStyle = TextStyle(
                        color = p.textPrimary,
                        fontSize = 12.sp,
                        fontFamily = FontFamily.Monospace,
                    ),
                    cursorBrush = SolidColor(p.accent),
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(6.dp))
                        .background(p.editorBg)
                        .border(1.dp, p.border, RoundedCornerShape(6.dp))
                        .padding(horizontal = 8.dp, vertical = 6.dp),
                )
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(6.dp))
                        .background(p.accent)
                        .clickable { onUpdate(draftLabel, null) }
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                ) {
                    Text("Apply", color = Color(0xFF0B1120), fontSize = 11.sp, fontWeight = FontWeight.Bold)
                }
            }

            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                NodeColorSwatches.forEach { (hex, color) ->
                    val isCurrent = node.fillHex?.equals(hex, ignoreCase = true) == true
                    Box(
                        modifier = Modifier
                            .size(20.dp)
                            .clip(CircleShape)
                            .background(color)
                            .border(
                                width = if (isCurrent) 2.dp else 1.dp,
                                color = if (isCurrent) Color.White else p.border,
                                shape = CircleShape,
                            )
                            .clickable { onUpdate(null, hex) },
                    )
                }
            }
        }
    }
}

@Composable
private fun SubTabChip(
    p: AppPalette,
    label: String,
    active: Boolean,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(5.dp))
            .background(if (active) p.accentMuted else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 3.dp),
    ) {
        Text(
            text = label,
            color = if (active) p.accent else p.textMuted,
            fontSize = 11.sp,
            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
        )
    }
}

@Composable
private fun ZoomPillBtn(
    p: AppPalette,
    label: String,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(5.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 4.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = p.textPrimary,
            fontSize = 12.sp,
            fontWeight = FontWeight.Medium,
        )
    }
}

@Composable
private fun MobileBottomBar(
    p: AppPalette,
    mobileMode: Int,
    onSelectMode: (Int) -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth().background(p.chromeBg)) {
        Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(p.border))
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            listOf("Diagram" to 0, "Code" to 1).forEach { (label, idx) ->
                val active = mobileMode == idx
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(8.dp))
                        .background(if (active) p.accent else p.elevatedBg)
                        .clickable { onSelectMode(idx) }
                        .padding(vertical = 10.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = label,
                        color = if (active) Color(0xFF0B1120) else p.textSecondary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }
        }
    }
}

@Composable
private fun SaveDiagramDialog(
    p: AppPalette,
    initialName: String,
    onDismiss: () -> Unit,
    onConfirm: (String) -> Unit,
) {
    var name by remember { mutableStateOf(initialName) }
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = p.chromeBg,
        titleContentColor = p.textPrimary,
        textContentColor = p.textSecondary,
        title = { Text("Save Diagram", fontSize = 15.sp, fontWeight = FontWeight.Bold) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Saved locally to ~/.diagrammer/saved/", color = p.textMuted, fontSize = 11.sp)
                BasicTextField(
                    value = name,
                    onValueChange = { name = it },
                    singleLine = true,
                    textStyle = TextStyle(color = p.textPrimary, fontSize = 13.sp, fontFamily = FontFamily.Monospace),
                    cursorBrush = SolidColor(p.accent),
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(6.dp))
                        .background(p.editorBg)
                        .border(1.dp, p.border, RoundedCornerShape(6.dp))
                        .padding(horizontal = 10.dp, vertical = 8.dp),
                )
            }
        },
        confirmButton = {
            Button(onClick = { onConfirm(name) }) { Text("Save") }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel") }
        },
    )
}
