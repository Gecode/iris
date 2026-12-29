plugins {
  `java-library`
  id("iris.java-conventions")
  id("iris.published")
}

description = "Read text instance files with Iris reader specs, in pure Java"

dependencies { api(libs.jspecify) }

// Only the exported package has a public API. The source path resolves the rest.
tasks.javadoc {
  exclude("dev/gecode/iris/internal/**")
  (options as StandardJavadocDocletOptions).apply {
    addBooleanOption("Xwerror", true)
    addStringOption("-source-path", sourceSets.main.get().java.srcDirs.single().path)
  }
}

tasks.check { dependsOn(tasks.javadoc) }

// Error Prone and NullAway for the compilation tests of dev.gecode.iris.build, which run javac.
val nullawayCheck: Configuration by configurations.creating

dependencies {
  nullawayCheck(libs.errorprone.core)
  nullawayCheck(libs.nullaway)
}

val repository = rootDir.parentFile
val installedDriver = project(":iris-driver").layout.buildDirectory.dir("install/iris-driver")

tasks.withType<Test>().configureEach {
  dependsOn(":iris-driver:installDist")
  systemProperty("iris.driverHome", installedDriver.get().asFile.path)
  systemProperty("iris.repository", repository.path)
  inputs.files(nullawayCheck).withNormalizer(ClasspathNormalizer::class)
  jvmArgumentProviders.add(
      CommandLineArgumentProvider { listOf("-Diris.errorprone=${nullawayCheck.asPath}") }
  )
  inputs.dir(installedDriver).withPathSensitivity(PathSensitivity.RELATIVE)
  for (path in listOf("conformance/cases/1.0", "formats", "rust/iris-conformance")) {
    inputs.dir(repository.resolve(path)).withPathSensitivity(PathSensitivity.RELATIVE)
  }
  val files =
      listOf(
          "conformance/gaps/java.json",
          "conformance/gaps/java-tests.json",
          "conformance/nesting.toml",
          "docs/1.0-reader-cases.md",
          "java/settings.gradle.kts",
          "spec/1.0/errors.md",
      )
  for (path in files) {
    inputs.file(repository.resolve(path)).withPathSensitivity(PathSensitivity.RELATIVE)
  }
}

// The tests that run programs of the Rust workspace.
val conformanceTests = listOf("dev.gecode.iris.ConformanceTest", "dev.gecode.iris.FloatDifferentialTest")

tasks.test {
  // DznTest loads dzn with the MiniZinc executable that this variable names.
  inputs.property("minizinc", providers.environmentVariable("IRIS_MINIZINC").orElse(""))
}

tasks.test { filter { conformanceTests.forEach { excludeTestsMatching(it) } } }

val conformance =
    tasks.register<Test>("conformance") {
      description =
          "Runs every Iris 1.0 and format case through the Java driver, and compares floats with Rust."
      group = LifecycleBasePlugin.VERIFICATION_GROUP
      testClassesDirs = sourceSets.test.get().output.classesDirs
      classpath = sourceSets.test.get().runtimeClasspath
      filter { conformanceTests.forEach { includeTestsMatching(it) } }
      for (crate in listOf("iris-core", "iris-driver")) {
        inputs.dir(repository.resolve("rust/$crate/src")).withPathSensitivity(PathSensitivity.RELATIVE)
      }
      providers.gradleProperty("irisFloatValues").orNull?.let {
        systemProperty("iris.floatValues", it)
      }
    }

tasks.check { dependsOn(conformance) }
