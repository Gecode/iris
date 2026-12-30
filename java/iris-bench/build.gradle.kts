plugins {
  application
  id("iris.java-conventions")
}

// The phase program of scripts/reader-benchmark.py, which builds it with installDist and starts the
// JVM with options of its own. It is not published.
dependencies { implementation(project(":iris")) }

application { mainClass = "dev.gecode.iris.bench.ReaderPhases" }

val formats = rootDir.resolveSibling("formats")

tasks.test {
  systemProperty("iris.formats", formats.path)
  inputs.dir(formats).withPathSensitivity(PathSensitivity.RELATIVE)
}
