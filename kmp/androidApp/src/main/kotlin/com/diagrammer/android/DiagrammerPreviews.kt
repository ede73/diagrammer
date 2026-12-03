package com.diagrammer.android

import androidx.compose.runtime.Composable
import androidx.compose.ui.tooling.preview.Preview
import com.diagrammer.ui.DiagrammerApp

@Preview(
    name = "Phone Portrait — Diagram",
    widthDp = 411,
    heightDp = 891,
    showBackground = true,
)
@Composable
fun PhonePortraitDiagramPreview() {
    DiagrammerApp(
        initialDarkTheme = true,
        initialMobileMode = 0,
    )
}

@Preview(
    name = "Phone Portrait — Code",
    widthDp = 411,
    heightDp = 891,
    showBackground = true,
)
@Composable
fun PhonePortraitCodePreview() {
    DiagrammerApp(
        initialDarkTheme = true,
        initialMobileMode = 1,
    )
}

@Preview(
    name = "Phone Landscape",
    widthDp = 891,
    heightDp = 411,
    showBackground = true,
)
@Composable
fun PhoneLandscapePreview() {
    DiagrammerApp(
        initialDarkTheme = true,
    )
}

@Preview(
    name = "Tablet Portrait",
    widthDp = 800,
    heightDp = 1280,
    showBackground = true,
)
@Composable
fun TabletPortraitPreview() {
    DiagrammerApp(
        initialDarkTheme = true,
    )
}

@Preview(
    name = "Tablet Landscape",
    widthDp = 1280,
    heightDp = 800,
    showBackground = true,
)
@Composable
fun TabletLandscapePreview() {
    DiagrammerApp(
        initialDarkTheme = true,
    )
}

