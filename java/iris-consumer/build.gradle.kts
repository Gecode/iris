plugins { id("iris.java-conventions") }

// A consumer of the published module, as an application that reads instances of several problems
// would use it. It is not published.
dependencies { implementation(project(":iris")) }

val repository = rootDir.parentFile
val cases =
    listOf(
        "formats--format-cnf",
        "formats--format-psplib",
        "cases--format-psplib-short",
        "formats--format-qaplib",
        "cases--format-qaplib-short",
        "formats--format-tsptw",
        "cases--format-tsptw-window",
        "formats--format-nonogram",
        "cases--format-nonogram-wide",
        "formats--format-col",
        "cases--format-col-outside",
        "formats--format-tsplib",
        "cases--format-tsplib-missing",
        "formats--format-cvrplib",
        "cases--format-cvrplib-depot",
        "formats--format-wcnf",
    )

tasks.test {
  // A read must stop on a huge count before it allocates for it.
  maxHeapSize = "64m"
  // The tests of the formats read the Specification's examples and the format library.
  systemProperty("iris.repository", repository.path)
  inputs.dir(repository.resolve("formats")).withPathSensitivity(PathSensitivity.RELATIVE)
  for (name in cases) {
    inputs
        .dir(repository.resolve("conformance/cases/1.0/spec-examples/$name"))
        .withPathSensitivity(PathSensitivity.RELATIVE)
  }
}
