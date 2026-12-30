pluginManagement { includeBuild("build-logic") }

dependencyResolutionManagement { repositories { mavenCentral() } }

rootProject.name = "iris-java"

// The live build reads Iris 1.0. The modules that still use the 0.1 API (iris-jmh and
// iris-kotlin-round-trip) stay in the tree, run at the saved revision of
// conformance/gaps/java-tests.json, and return with the tasks that it names.
include(
    "iris",
    "iris-consumer",
    "iris-driver",
    "iris-examples",
    "iris-kotlin",
    "iris-processor",
    "iris-round-trip",
    "iris-views",
)
