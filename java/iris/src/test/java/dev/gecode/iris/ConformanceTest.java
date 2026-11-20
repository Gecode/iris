package dev.gecode.iris;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.ExecutionException;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.EnabledOnOs;
import org.junit.jupiter.api.condition.OS;
import org.junit.jupiter.api.io.TempDir;

/** The tests that run the installed driver. The task {@code conformance} runs them. */
class ConformanceTest {
  @Test
  void everyCasePasses() throws IOException, InterruptedException, ExecutionException {
    ConformanceSuite.fromBuild().requireAllPass();
  }

  /**
   * The shell script holds the argument's bytes, so this JVM's locale cannot change them. In the C
   * locale a Linux JVM decodes arguments as ASCII, and the driver reads the bytes from {@code
   * /proc/self/cmdline}; a macOS JVM decodes them as UTF-8 in every locale.
   */
  @Test
  @EnabledOnOs({OS.LINUX, OS.MAC})
  void theLauncherKeepsParamsInTheCLocale(@TempDir Path directory)
      throws IOException, InterruptedException {
    Path spec = Files.writeString(directory.resolve("spec.iris"), "param p = \"\"\n");
    Path input = Files.createFile(directory.resolve("input.txt"));
    Path script =
        Files.writeString(
            directory.resolve("run.sh"),
            "exec \"$1\" read \"$2\" \"$3\" --params '{\"p\":\"é😀\"}'\n",
            UTF_8);
    var launcher =
        new ProcessBuilder(
            "/bin/sh",
            script.toString(),
            Path.of(System.getProperty("iris.driverHome"), "bin", "iris-driver").toString(),
            spec.toString(),
            input.toString());
    launcher.environment().put("LC_ALL", "C");
    launcher.environment().put("JAVA_HOME", System.getProperty("java.home"));
    Process process = launcher.redirectError(ProcessBuilder.Redirect.DISCARD).start();
    String output = new String(process.getInputStream().readAllBytes(), UTF_8);
    int status = process.waitFor();
    assertEquals(0, status, output);
    assertTrue(output.contains("\"value\":\"é😀\""), output);
  }
}
