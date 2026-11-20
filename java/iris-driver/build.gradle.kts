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

tasks.startScripts {
  inputs.file(launcherLocale)
  doLast {
    val exec = "\nexec \"\$JAVACMD\" \"\$@\"\n"
    val script = unixScript.readText()
    check(script.endsWith(exec)) { "the start script no longer ends with $exec" }
    unixScript.writeText(script.removeSuffix(exec) + "\n" + launcherLocale.asFile.readText() + exec.drop(1))
  }
}
