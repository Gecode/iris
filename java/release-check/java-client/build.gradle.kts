import java.io.ByteArrayOutputStream
import javax.inject.Inject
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

/**
 * Prints the view of each reader spec with `iris gen --lang java`, into the package client.views.
 */
abstract class GenerateViews @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    /** The command that runs `iris`. */
    @get:Input abstract val iris: ListProperty<String>

    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val specs: ConfigurableFileCollection

    @get:InputFile
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val library: RegularFileProperty

    @get:OutputDirectory abstract val output: DirectoryProperty

    @TaskAction
    fun generate() {
        val views = output.get().asFile
        views.deleteRecursively()
        val directory = views.resolve("client/views").apply { mkdirs() }
        for (spec in specs.files) {
            val printed = ByteArrayOutputStream()
            exec.exec {
                commandLine(iris.get() + listOf("gen", "--lang", "java"))
                args("--library", library.get().asFile.path, spec.path)
                standardOutput = printed
            }
            // The view is a class of the unnamed package, called after its file. A project gives it
            // a package line, after the comment that says where it comes from.
            val (comment, code) = printed.toString(Charsets.UTF_8).split("\n", limit = 2)
            val name = spec.nameWithoutExtension.replaceFirstChar(Char::uppercase)
            directory.resolve("$name.java").writeText("$comment\npackage client.views;\n$code")
        }
    }
}

val repository: File = rootDir.parentFile.parentFile
val specs: File = rootDir.resolve("specs")

val generateViews =
    tasks.register<GenerateViews>("generateViews") {
        description = "Prints the views of the fixed reader specs with the iris CLI."
        iris =
            providers
                .environmentVariable("IRIS_EXECUTABLE")
                .map { listOf(it) }
                .orElse(
                    listOf(
                        "cargo",
                        "run",
                        "--quiet",
                        "--locked",
                        "--manifest-path=${repository.resolve("rust/Cargo.toml")}",
                        "--package=gecode-iris-cli",
                        "--bin=iris",
                        "--",
                    )
                )
        specs.from(fileTree(rootDir.resolve("specs")) { include("*.iris") })
        library = rootDir.resolve("specs/gecode.iris-library")
        output = layout.buildDirectory.dir("generated/views")
        // The interfaces are those of the present generator, which is no declared input.
        outputs.upToDateWhen { false }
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
