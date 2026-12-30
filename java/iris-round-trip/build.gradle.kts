import com.diffplug.gradle.spotless.JavaExtension

plugins { id("iris.java-conventions") }

dependencies {
  implementation(project(":iris"))
  compileOnly(project(":iris-processor"))
  annotationProcessor(project(":iris-processor"))
}

tasks.compileJava {
  // The processor leaves @IrisSpec unclaimed, so javac would warn that no processor claimed it.
  options.compilerArgs.add("-Xlint:-processing")
  // The limit specs nest 255 blocks, each a lambda inside the one before, and javac recurses over
  // them on a thread of Gradle, whose default stack overflowed on Linux.
  options.isFork = true
  options.forkOptions.jvmArgs = listOf("-Xss64m")
}

// The builder programs that rust/gecode-iris/tests/builder_round_trip_java.rs generates, copied
// into the build directory, since Spotless checks only files inside the project. They join the
// runner in one compilation, with the build's flags, Error Prone and NullAway, where iris-processor
// writes its classes for the same specs, and Spotless checks both with the build's
// google-java-format.
val sources = providers.gradleProperty("irisJavaRoundTripSources")
val programs = layout.buildDirectory.dir("programs")

val copyPrograms =
    tasks.register<Sync>("copyPrograms") {
      from(sources)
      into(programs)
    }

val processorOutput = tasks.compileJava.flatMap { it.options.generatedSourceOutputDirectory }

if (sources.isPresent) {
  sourceSets { main { java { srcDir(copyPrograms) } } }

  spotless {
    // The path of a spec can be longer than a line.
    java { targetExclude("**/Processed.java") }
    // The classes that iris-processor writes, as google-java-format lays them out.
    format("processorOutput", JavaExtension::class.java) {
      target(processorOutput.map { fileTree(it) { include("**/*.java") } })
      googleJavaFormat(libs.versions.google.java.format.get())
    }
  }

  tasks.named("spotlessProcessorOutput") { dependsOn(tasks.compileJava) }
}

tasks.register<JavaExec>("roundTrip") {
  description =
      "Runs every generated builder program, prints and reads its spec and tries its handles."
  dependsOn("spotlessCheck")
  classpath = sourceSets.main.get().runtimeClasspath
  mainClass = "dev.gecode.iris.roundtrip.Main"
  // The limit specs nest blocks 255 deep, and each block of the builder takes several frames,
  // more than the default stack holds while the frames are still interpreted.
  jvmArgs("-Xss256m")
  val cases = providers.gradleProperty("irisJavaRoundTripCases")
  val out = providers.gradleProperty("irisJavaRoundTripOut")
  doFirst {
    require(sources.isPresent && cases.isPresent && out.isPresent) {
      "set -PirisJavaRoundTripSources=DIR, -PirisJavaRoundTripCases=DIR and -PirisJavaRoundTripOut=DIR"
    }
  }
  argumentProviders.add(
      CommandLineArgumentProvider { listOf(programs.get().asFile.path, cases.get(), out.get()) }
  )
}
