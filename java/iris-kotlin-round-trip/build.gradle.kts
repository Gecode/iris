import org.jetbrains.kotlin.gradle.dsl.ExplicitApiMode

plugins {
    `java-library`
    id("iris.kotlin-conventions")
}

dependencies {
    api(project(":iris-round-trip"))
    implementation(project(":iris-kotlin"))
    implementation(libs.kotlin.reflect)
}

// The generated programs are what a user writes: a visibility modifier on each function would only
// add noise.
kotlin { explicitApi = ExplicitApiMode.Disabled }

// The builder programs and views that rust/gecode-iris/tests/builder_round_trip_kotlin.rs
// generates, copied into the build directory, since Spotless checks only files inside the project.
// They join the runner in one compilation, with the build's flags and warnings as errors, Spotless
// checks them with the build's ktfmt, and detekt checks them with the build's rules and the
// exceptions for generated code in this module's detekt.yml.
val sources = providers.gradleProperty("irisKotlinRoundTripSources")
val programs = layout.buildDirectory.dir("programs")

val copyPrograms =
    tasks.register<Sync>("copyPrograms") {
        from(sources)
        into(programs)
    }

detekt { config.from(file("detekt.yml")) }

if (sources.isPresent) {
    kotlin { sourceSets.main { kotlin.srcDir(copyPrograms) } }
}

tasks.register<JavaExec>("roundTrip") {
    description =
        "Runs every generated builder program, prints and reads its spec and tries its handles."
    dependsOn("spotlessCheck", "detektMain")
    classpath = sourceSets.main.get().runtimeClasspath
    mainClass = "dev.gecode.iris.roundtrip.kotlin.MainKt"
    // The limit specs nest blocks 255 deep, and each block of the builder takes several frames,
    // more than the default stack holds while the frames are still interpreted.
    jvmArgs("-Xss256m")
    val cases = providers.gradleProperty("irisKotlinRoundTripCases")
    val out = providers.gradleProperty("irisKotlinRoundTripOut")
    doFirst {
        require(sources.isPresent && cases.isPresent && out.isPresent) {
            "set -PirisKotlinRoundTripSources=DIR, -PirisKotlinRoundTripCases=DIR and " +
                "-PirisKotlinRoundTripOut=DIR"
        }
    }
    argumentProviders.add(
        CommandLineArgumentProvider { listOf(programs.get().asFile.path, cases.get(), out.get()) }
    )
}
