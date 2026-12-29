plugins { id("iris.java-conventions") }

// A consumer of the published module, as an application that reads job shop, DIMACS CNF and
// PSPLIB instances would use it. It is not published.
dependencies { implementation(project(":iris")) }

val repository = rootDir.parentFile
val cases =
    listOf(
        "formats--format-cnf",
        "formats--format-psplib",
        "cases--format-psplib-short",
    )

tasks.test {
  // A read must stop on a huge count before it allocates for it.
  maxHeapSize = "64m"
  // The CNF and PSPLIB tests read the Specification's examples.
  systemProperty("iris.repository", repository.path)
  for (name in cases) {
    inputs
        .dir(repository.resolve("conformance/cases/1.0/spec-examples/$name"))
        .withPathSensitivity(PathSensitivity.RELATIVE)
  }
}
