import net.ltgt.gradle.errorprone.errorprone
import net.ltgt.gradle.nullaway.nullaway

plugins {
    java
    id("net.ltgt.errorprone")
    id("net.ltgt.nullaway")
}

val irisVersion = rootProject.extra["irisVersion"] as String

dependencies {
    implementation("dev.gecode:iris:$irisVersion")
    compileOnly("dev.gecode:iris-processor:$irisVersion")
    annotationProcessor("dev.gecode:iris-processor:$irisVersion")
    errorprone(libs.errorprone.core)
    errorprone(libs.nullaway)
}

java { toolchain { languageVersion = JavaLanguageVersion.of(27) } }

val specs: File = rootDir.resolve("specs")

val generateViews =
    tasks.register<GenerateViews>("generateViews") {
        description = "Prints the Java views of the fixed reader specs with the iris CLI."
        language = "java"
        output = layout.buildDirectory.dir("generated/views")
    }

sourceSets { main { java.srcDir(generateViews) } }

nullaway { onlyNullMarked = true }

tasks.compileJava {
    options.release = 27
    options.encoding = "UTF-8"
    // @IrisSpec stays unclaimed, and its jar is an automatic module.
    options.compilerArgs.addAll(
        listOf("-Xlint:all", "-Xlint:-processing", "-Xlint:-requires-automatic", "-Werror")
    )
    options.compilerArgs.add("-Airis.root=$rootDir")
    inputs.dir(specs).withPathSensitivity(PathSensitivity.RELATIVE)
    options.errorprone.nullaway {
        error()
        jspecifyMode = true
    }
}

val runOnModulePath =
    tasks.register<JavaExec>("runOnModulePath") {
        description = "Runs the client as a named module."
        classpath = sourceSets.main.get().runtimeClasspath
        mainModule = "client"
        mainClass = "client.Main"
        args(specs.path)
    }

val runOnClassPath =
    tasks.register<JavaExec>("runOnClassPath") {
        description = "Runs the client from the class path."
        classpath = sourceSets.main.get().runtimeClasspath
        modularity.inferModulePath = false
        mainClass = "client.Main"
        args(specs.path)
    }

tasks.check { dependsOn(runOnModulePath, runOnClassPath) }
