pluginManagement { includeBuild("build-logic") }

dependencyResolutionManagement { repositories { mavenCentral() } }

rootProject.name = "iris-java"

// The live build reads Iris 1.0. iris-jmh still uses the 0.1 API: it stays in the tree, runs at the
// saved revision of conformance/gaps/java-tests.json, and returns with the task that it names.
include(
    "iris",
    "iris-consumer",
    "iris-driver",
    "iris-examples",
    "iris-kotlin",
    "iris-kotlin-round-trip",
    "iris-processor",
    "iris-round-trip",
    "iris-views",
)
