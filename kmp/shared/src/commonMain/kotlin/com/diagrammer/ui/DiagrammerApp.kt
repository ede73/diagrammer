package com.diagrammer.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.diagrammer.ffi.BuiltinExamples
import com.diagrammer.ffi.DiagrammerEngine
import com.diagrammer.ffi.RenderResult
import kotlinx.coroutines.launch

private val QuickSymbols = listOf(">", ".>", "<>", "[", "]", "{", "}", "(", ")", ";", "#", "if ", "while ")

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DiagrammerApp() {
    var darkTheme by remember { mutableStateOf(true) }
    val visualizers = remember { DiagrammerEngine.listVisualizers() }
    var selectedVisualizer by remember { mutableStateOf(BuiltinExamples.first().visualizer) }
    var code by remember { mutableStateOf(BuiltinExamples.first().source) }
    var visMenuExpanded by remember { mutableStateOf(false) }
    var mobileMode by remember { mutableStateOf(0) } // 0 = Diagram, 1 = Code

    val drawerState = rememberDrawerState(initialValue = DrawerValue.Closed)
    val scope = rememberCoroutineScope()

    val renderResult = remember(code, selectedVisualizer) {
        DiagrammerEngine.render(code, selectedVisualizer)
    }

    val colorScheme = if (darkTheme) {
        darkColorScheme(
            background = Color(0xFF0F172A),
            surface = Color(0xFF1E293B),
            primary = Color(0xFF38BDF8),
            onBackground = Color(0xFFF8FAFC),
            onSurface = Color(0xFFF8FAFC),
        )
    } else {
        lightColorScheme(
            background = Color(0xFFF8FAFC),
            surface = Color(0xFFFFFFFF),
            primary = Color(0xFF2563EB),
        )
    }

    MaterialTheme(colorScheme = colorScheme) {
        ModalNavigationDrawer(
            drawerState = drawerState,
            drawerContent = {
                ModalDrawerSheet {
                    Text(
                        text = "Diagrammer (Rust FFI)",
                        style = MaterialTheme.typography.titleMedium,
                        modifier = Modifier.padding(16.dp),
                    )
                    HorizontalDivider()
                    Text(
                        text = "Examples",
                        style = MaterialTheme.typography.labelMedium,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                    )
                    BuiltinExamples.forEach { ex ->
                        NavigationDrawerItem(
                            label = { Text(ex.title) },
                            selected = code == ex.source,
                            onClick = {
                                code = ex.source
                                selectedVisualizer = ex.visualizer
                                scope.launch { drawerState.close() }
                            },
                            modifier = Modifier.padding(horizontal = 8.dp),
                        )
                    }
                    HorizontalDivider(modifier = Modifier.padding(vertical = 8.dp))
                    NavigationDrawerItem(
                        label = { Text(if (darkTheme) "Switch to Light Theme" else "Switch to Dark Theme") },
                        selected = false,
                        onClick = {
                            darkTheme = !darkTheme
                            scope.launch { drawerState.close() }
                        },
                        modifier = Modifier.padding(horizontal = 8.dp),
                    )
                }
            },
        ) {
            Scaffold(
                topBar = {
                    TopAppBar(
                        title = { Text("Diagrammer") },
                        navigationIcon = {
                            TextButton(onClick = { scope.launch { drawerState.open() } }) {
                                Text("☰", fontSize = 20.sp)
                            }
                        },
                        actions = {
                            Box {
                                OutlinedButton(onClick = { visMenuExpanded = true }) {
                                    val label = visualizers.firstOrNull { it.id == selectedVisualizer }?.name
                                        ?: selectedVisualizer
                                    Text("$label ▾")
                                }
                                DropdownMenu(
                                    expanded = visMenuExpanded,
                                    onDismissRequest = { visMenuExpanded = false },
                                ) {
                                    visualizers.forEach { vis ->
                                        DropdownMenuItem(
                                            text = { Text(vis.name) },
                                            onClick = {
                                                selectedVisualizer = vis.id
                                                visMenuExpanded = false
                                            },
                                        )
                                    }
                                }
                            }
                            Spacer(Modifier.width(8.dp))
                        },
                    )
                },
            ) { padding ->
                BoxWithConstraints(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(padding)
                        .background(MaterialTheme.colorScheme.background),
                ) {
                    val isWide = maxWidth >= 760.dp
                    if (isWide) {
                        // Desktop / Tablet: Side-by-side Split View
                        Row(modifier = Modifier.fillMaxSize()) {
                            CodeEditorPane(
                                code = code,
                                onCodeChange = { code = it },
                                showSymbolBar = false,
                                modifier = Modifier
                                    .weight(0.42f)
                                    .fillMaxHeight(),
                            )
                            VerticalDivider()
                            DiagramPreviewPane(
                                result = renderResult,
                                modifier = Modifier
                                    .weight(0.58f)
                                    .fillMaxHeight(),
                            )
                        }
                    } else {
                        // Mobile Phone: Finger-first Full-Screen Diagram | Code toggle
                        Column(modifier = Modifier.fillMaxSize()) {
                            Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                                if (mobileMode == 0) {
                                    DiagramPreviewPane(
                                        result = renderResult,
                                        modifier = Modifier.fillMaxSize(),
                                    )
                                } else {
                                    CodeEditorPane(
                                        code = code,
                                        onCodeChange = { code = it },
                                        showSymbolBar = true,
                                        modifier = Modifier.fillMaxSize(),
                                    )
                                }
                            }
                            HorizontalDivider()
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(8.dp),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Button(
                                    onClick = { mobileMode = 0 },
                                    modifier = Modifier.weight(1f),
                                    colors = if (mobileMode == 0) ButtonDefaults.buttonColors()
                                    else ButtonDefaults.outlinedButtonColors(),
                                ) { Text("Diagram") }
                                Button(
                                    onClick = { mobileMode = 1 },
                                    modifier = Modifier.weight(1f),
                                    colors = if (mobileMode == 1) ButtonDefaults.buttonColors()
                                    else ButtonDefaults.outlinedButtonColors(),
                                ) { Text("Code") }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun CodeEditorPane(
    code: String,
    onCodeChange: (String) -> Unit,
    showSymbolBar: Boolean,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.background(MaterialTheme.colorScheme.surface)) {
        if (showSymbolBar) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 8.dp, vertical = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                QuickSymbols.forEach { sym ->
                    FilledTonalButton(
                        onClick = { onCodeChange(code + sym) },
                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                    ) {
                        Text(sym.trim(), fontFamily = FontFamily.Monospace)
                    }
                }
            }
            HorizontalDivider()
        }
        BasicTextField(
            value = code,
            onValueChange = onCodeChange,
            textStyle = TextStyle(
                color = MaterialTheme.colorScheme.onSurface,
                fontFamily = FontFamily.Monospace,
                fontSize = 14.sp,
                lineHeight = 20.sp,
            ),
            cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
            modifier = Modifier
                .fillMaxSize()
                .padding(12.dp),
        )
    }
}

@Composable
private fun DiagramPreviewPane(
    result: RenderResult,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier.padding(12.dp),
        contentAlignment = Alignment.Center,
    ) {
        when (result) {
            is RenderResult.Success -> SvgCanvas(
                svg = result.svg,
                modifier = Modifier.fillMaxSize(),
            )
            is RenderResult.Failure -> Text(
                text = "Parse / Render Error:\n${result.error}",
                color = MaterialTheme.colorScheme.error,
                fontFamily = FontFamily.Monospace,
                modifier = Modifier.padding(16.dp),
            )
        }
    }
}

