import java.io.ByteArrayOutputStream
import java.io.File
import javax.inject.Inject
import org.gradle.api.DefaultTask
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.ListProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.process.ExecOperations

/**
 * Prints the view of each reader spec in `specs/` with `iris gen --lang LANGUAGE`, into the package
 * `client.views`, or `client.kotlin.views` for Kotlin.
 */
abstract class GenerateViews @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    /** `java` or `kotlin`. */
    @get:Input abstract val language: Property<String>

    /** The command that runs `iris`: `IRIS_EXECUTABLE`, or else Cargo. */
    @get:Input abstract val iris: ListProperty<String>

    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val specs: ConfigurableFileCollection

    @get:InputFile
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val library: RegularFileProperty

    @get:OutputDirectory abstract val output: DirectoryProperty

    init {
        val root: File = project.rootDir
        val manifest = root.parentFile.parentFile.resolve("rust/Cargo.toml")
        val cargo = "cargo run --quiet --locked --package=gecode-iris-cli --bin=iris".split(" ")
        iris.convention(
            project.providers
                .environmentVariable("IRIS_EXECUTABLE")
                .map { listOf(it) }
                .orElse(cargo + listOf("--manifest-path=$manifest", "--"))
        )
        specs.from(project.fileTree(root.resolve("specs")) { include("*.iris") })
        library.convention(
            project.layout.file(project.provider { root.resolve("specs/gecode.iris-library") })
        )
        // The interfaces are those of the present generator, which is no declared input.
        outputs.upToDateWhen { false }
    }

    @TaskAction
    fun generate() {
        val kotlin = language.get() == "kotlin"
        val views = output.get().asFile
        views.deleteRecursively()
        val directory = views.resolve(if (kotlin) "client/kotlin/views" else "client/views")
        directory.mkdirs()
        val line = if (kotlin) "package client.kotlin.views" else "package client.views;"
        for (spec in specs.files) {
            val printed = ByteArrayOutputStream()
            exec.exec {
                commandLine(iris.get() + listOf("gen", "--lang", language.get()))
                args("--library", library.get().asFile.path, spec.path)
                standardOutput = printed
            }
            // The view is in the unnamed package, called after its file. A project gives it a
            // package line, after the comment that says where it comes from.
            val (comment, code) = printed.toString(Charsets.UTF_8).split("\n", limit = 2)
            val name = spec.nameWithoutExtension.replaceFirstChar(Char::uppercase)
            directory
                .resolve("$name.${if (kotlin) "kt" else "java"}")
                .writeText("$comment\n$line\n$code")
        }
    }
}
