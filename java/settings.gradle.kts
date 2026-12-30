pluginManagement { includeBuild("build-logic") }

dependencyResolutionManagement { repositories { mavenCentral() } }

rootProject.name = "iris-java"

// The live build reads Iris 1.0. A module that still used the 0.1 API would be left out here and
// listed in conformance/gaps/java-tests.json.
include(
    "iris",
    "iris-bench",
    "iris-consumer",
    "iris-driver",
    "iris-examples",
    "iris-kotlin",
    "iris-kotlin-round-trip",
    "iris-processor",
    "iris-round-trip",
    "iris-views",
)
