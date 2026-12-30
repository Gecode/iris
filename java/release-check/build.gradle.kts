import com.diffplug.spotless.LineEnding
import java.util.Properties

plugins {
    base
    id("com.diffplug.spotless") version libs.versions.spotless
    id("net.ltgt.errorprone") version libs.versions.errorprone.plugin apply false
    id("net.ltgt.nullaway") version libs.versions.nullaway.plugin apply false
    kotlin("jvm") version libs.versions.kotlin apply false
}

val current =
    Properties().apply { file("../gradle.properties").inputStream().use(::load) }["version"]

/** The version of the published artifacts, that of the sources beside this build unless named. */
extra["irisVersion"] = providers.gradleProperty("irisVersion").getOrElse(current.toString())

// The formatters of ../build-logic.
spotless {
    lineEndings = LineEnding.UNIX
    java {
        target("java-client/src/**/*.java")
        googleJavaFormat(libs.versions.google.java.format.get())
    }
    kotlin {
        target("kotlin-client/src/**/*.kt", "buildSrc/src/**/*.kt")
        ktfmt(libs.versions.ktfmt.get()).kotlinlangStyle()
    }
    kotlinGradle {
        target("*.gradle.kts", "*/*.gradle.kts")
        ktfmt(libs.versions.ktfmt.get()).kotlinlangStyle()
    }
}
