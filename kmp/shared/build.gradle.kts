import org.jetbrains.compose.desktop.application.dsl.TargetFormat

plugins {
    alias(libs.plugins.kotlinMultiplatform)
    alias(libs.plugins.kotlinSerialization)
    alias(libs.plugins.androidKotlinMultiplatformLibrary)
    alias(libs.plugins.jetbrainsCompose)
    alias(libs.plugins.composeCompiler)
    alias(libs.plugins.composeHotReload)
}

kotlin {
    jvm("desktop")

    android {
        namespace = "com.diagrammer.shared"
        compileSdk {
            version = release(37) {
                minorApiLevel = 2
            }
        }
        minSdk = 24
    }

    sourceSets {
        commonMain.dependencies {
            implementation(compose.runtime)
            implementation(compose.foundation)
            implementation(compose.material3)
            implementation(compose.ui)
            implementation(libs.kotlinx.serialization.json)
        }
        val desktopMain by getting {
            dependencies {
                implementation(compose.desktop.currentOs)
                implementation(libs.jna)
            }
        }
        val desktopTest by getting {
            dependencies {
                implementation(libs.kotlin.test)
            }
        }
        androidMain.dependencies {
            implementation("net.java.dev.jna:jna:5.15.0@aar")
        }
    }
}

val appResourcesDir = layout.buildDirectory.dir("app-resources")

val stageRustFfiForPackage by tasks.registering(Copy::class) {
    from(rootProject.projectDir.resolve("../target/release")) {
        include("libdiagrammer_ffi.dylib", "libdiagrammer_ffi.so", "diagrammer_ffi.dll")
    }
    into(appResourcesDir.map { it.dir("common") })
}

compose.desktop {
    application {
        mainClass = "com.diagrammer.MainKt"
        nativeDistributions {
            targetFormats(TargetFormat.Dmg, TargetFormat.Msi, TargetFormat.Deb)
            packageName = "Diagrammer"
            packageVersion = "1.0.0"
            description = "Pure-Rust multi-layout diagramming IDE"
            vendor = "Erkka Marjakangas"
            appResourcesRootDir.set(appResourcesDir)
            macOS {
                bundleID = "com.diagrammer.desktop"
            }
        }
    }
}

tasks.matching { it.name == "prepareAppResources" }.configureEach {
    dependsOn(stageRustFfiForPackage)
}

// Point Desktop JVM & tests directly at the compiled Rust libdiagrammer_ffi dynamic library
val rustReleaseDir = rootProject.projectDir.resolve("../target/release").canonicalPath
val repoExamplesDir = rootProject.projectDir.resolve("../tests/test_inputs").canonicalPath
val desktopIconFile = projectDir.resolve("src/desktopMain/resources/diagrammer-icon.png").canonicalPath
val isMacOs = System.getProperty("os.name").startsWith("Mac", ignoreCase = true)

tasks.withType<JavaExec>().configureEach {
    systemProperty("diagrammer.ffi.dir", rustReleaseDir)
    systemProperty("jna.library.path", rustReleaseDir)
    systemProperty("diagrammer.examples.dir", repoExamplesDir)
    if (isMacOs) {
        jvmArgs(
            "-Xdock:name=Diagrammer",
            "-Xdock:icon=$desktopIconFile",
        )
    }
}
tasks.withType<Test>().configureEach {
    systemProperty("diagrammer.ffi.dir", rustReleaseDir)
    systemProperty("jna.library.path", rustReleaseDir)
    systemProperty("diagrammer.examples.dir", repoExamplesDir)
    systemProperty("diagrammer.screenshots.dir", rootProject.projectDir.resolve("../screenshots/desktop").canonicalPath)
    systemProperty("java.awt.headless", "true")
}

