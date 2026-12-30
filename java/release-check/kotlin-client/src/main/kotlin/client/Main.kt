package client.kotlin

import java.nio.file.Path

/**
 * An independent Kotlin client of the published artifacts.
 *
 * It is written by hand, and spells out what a program relies on: the extensions of iris-kotlin,
 * and the name, the path, the type and the nullability of every handle that `iris gen --lang
 * kotlin` prints for the reader specs in `specs/`. It reads fixed inputs through those handles, the
 * views of the Java client, the extensions and the Java API alike.
 *
 * A change that breaks this client breaks programs. Until publication, update it with each
 * intentional change of the API or of the generated interfaces.
 */
fun main(args: Array<String>) {
    val files = Files(Path.of(args.single()))
    checkExtensions()
    checkViews()
    JobShops(files).check()
    Suites(files).check()
    Formats(files).check()
    checkBuilder(files)
    val place = if (Files::class.java.module.isNamed) "module path" else "class path"
    println("Kotlin client on the $place: every check passed")
}
