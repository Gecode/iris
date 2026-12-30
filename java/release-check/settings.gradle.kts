import org.gradle.api.initialization.resolve.RepositoriesMode

// A build of its own, with no project of ../settings.gradle.kts: it finds dev.gecode only in the
// repository that irisRepository names, as a program that depends on the published artifacts does.
rootProject.name = "iris-release-check"

val irisRepository =
    providers.gradleProperty("irisRepository").orElse("../build/release-check/maven").get()

dependencyResolutionManagement {
    repositoriesMode = RepositoriesMode.FAIL_ON_PROJECT_REPOS
    repositories {
        exclusiveContent {
            forRepository { maven { url = uri(irisRepository) } }
            filter { includeGroup("dev.gecode") }
        }
        mavenCentral()
    }
    versionCatalogs { create("libs") { from(files("../gradle/libs.versions.toml")) } }
}

include("java-client", "kotlin-client")
