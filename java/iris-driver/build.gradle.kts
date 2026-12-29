plugins {
  application
  id("iris.java-conventions")
}

dependencies { implementation(project(":iris")) }

application {
  mainClass = "dev.gecode.iris.driver.Main"
  applicationDefaultJvmArgs = listOf("-XX:TieredStopAtLevel=1", "-XX:+UseSerialGC", "-XX:-UsePerfData")
}

// The POSIX start script picks the locale of the JVM before it starts it.
val launcherLocale = layout.projectDirectory.file("src/launcher/locale.sh")

// A second start script runs one JVM for the many requests of a differential run.
val serveScripts =
    tasks.register<CreateStartScripts>("serveScripts") {
      applicationName = "iris-driver-serve"
      mainClass = "dev.gecode.iris.driver.Serve"
      classpath = tasks.startScripts.get().classpath
      defaultJvmOpts = application.applicationDefaultJvmArgs
      outputDir = layout.buildDirectory.dir("serve-scripts").get().asFile
    }

distributions.main { contents { from(serveScripts) { into("bin") } } }

tasks.withType<CreateStartScripts>().configureEach {
  inputs.file(launcherLocale)
  doLast {
    val exec = "\nexec \"\$JAVACMD\" \"\$@\"\n"
    val script = unixScript.readText()
    check(script.endsWith(exec)) { "the start script no longer ends with $exec" }
    unixScript.writeText(script.removeSuffix(exec) + "\n" + launcherLocale.asFile.readText() + exec.drop(1))
  }
}
