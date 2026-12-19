import org.jetbrains.intellij.platform.gradle.tasks.PrepareSandboxTask
import org.jetbrains.intellij.platform.gradle.TestFrameworkType
import org.jetbrains.intellij.platform.gradle.IntelliJPlatformType

plugins {
    kotlin("jvm") version "2.2.20"
    id("org.jetbrains.intellij.platform") version "2.19.0"
}

group = "dev.gecode.iris"
version = "0.1.0-SNAPSHOT"

repositories {
    mavenCentral()
    intellijPlatform { defaultRepositories() }
}

dependencies {
    intellijPlatform {
        intellijIdea("2025.3.3")
        bundledPlugin("org.jetbrains.plugins.textmate")
        testFramework(TestFrameworkType.Platform)
        pluginVerifier()
    }
    testImplementation("junit:junit:4.13.2")
}

kotlin { jvmToolchain(21) }

intellijPlatform {
    sandboxContainer = layout.buildDirectory.dir("sandbox")
    buildSearchableOptions = false
    pluginConfiguration {
        ideaVersion {
            sinceBuild = "253"
            untilBuild = "262.*"
        }
    }
    pluginVerification {
        ides {
            // One release of each supported line; override for other products.
            create(IntelliJPlatformType.IntellijIdea, "2025.3.3")
            create(IntelliJPlatformType.IntellijIdea, "2026.1.4")
            create(IntelliJPlatformType.IntellijIdea, "2026.2.4")
        }
    }
}

tasks.processResources {
    filesMatching("iris-version.txt") { expand("version" to project.version.toString()) }
    // Preserve the tuned brand artwork; only set its display dimensions.
    from("../../brand/favicon/favicon.svg") {
        into("icons")
        rename { "iris.svg" }
        filter { it.replace("<svg ", "<svg width=\"16\" height=\"16\" ") }
    }
    from("../../brand/favicon/favicon.svg") {
        into("META-INF")
        rename { "pluginIcon.svg" }
        filter { it.replace("<svg ", "<svg width=\"40\" height=\"40\" ") }
    }
}

// Package the tracked Iris 1.0 grammar. Both the ZIP and test sandbox contain this directory.
val prepareTextMateBundle = tasks.register<Sync>("prepareTextMateBundle") {
    from("../textmate/iris-1.0.tmLanguage.json")
    from("src/main/textmate/package.json")
    into(layout.buildDirectory.dir("textmate/iris"))
}

tasks.withType<PrepareSandboxTask>().configureEach {
    from(prepareTextMateBundle) { into(pluginName.map { "$it/textmate/iris" }) }
}

tasks.test {
    val executable = providers.environmentVariable("IRIS_TEST_EXECUTABLE").orNull?.takeIf { it.isNotBlank() }
    check(providers.environmentVariable("CI").orNull == null || executable != null) {
        "CI requires IRIS_TEST_EXECUTABLE: the real-server DIMACS reader test must run"
    }
    if (executable == null) {
        logger.lifecycle("SKIPPED testDimacsReaderWithRealServer: IRIS_TEST_EXECUTABLE is unset; build iris to run it")
        filter { excludeTestsMatching("dev.gecode.iris.IrisPluginTest.testDimacsReaderWithRealServer") }
    } else {
        systemProperty("iris.executable", executable)
    }
    systemProperty("java.awt.headless", "true")
    systemProperty("iris.stub", layout.projectDirectory.file("src/test/resources/stub_server.py").asFile.absolutePath)
    systemProperty("idea.log.debug.categories", "#com.intellij.platform.lsp")
}
