package dev.gecode.iris;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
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
   * The shell script holds the argument's bytes, so this JVM's locale cannot change them. It starts
   * {@code java} itself, as {@link ConformanceSuite} does, so the locale stays C: a Linux JVM then
   * decodes arguments as ASCII, and the driver reads the bytes from {@code /proc/self/cmdline}; a
   * macOS JVM decodes them as UTF-8 in every locale.
   */
  @Test
  @EnabledOnOs({OS.LINUX, OS.MAC})
  void theDriverKeepsParamsInTheCLocale(@TempDir Path directory)
      throws IOException, InterruptedException {
    Path spec = Files.writeString(directory.resolve("spec.iris"), "param p = \"\"\n");
    Path input = Files.createFile(directory.resolve("input.txt"));
    String output =
        runInTheCLocale(
            directory,
            "exec \"$1\" -cp \"$2\" dev.gecode.iris.driver.Main read \"$3\" \"$4\""
                + " --params '{\"p\":\"é😀\"}'\n",
            Path.of(System.getProperty("java.home"), "bin", "java").toString(),
            driverHome().resolve("lib").resolve("*").toString(),
            spec.toString(),
            input.toString());
    assertTrue(output.contains("\"value\":\"é😀\""), output);
  }

  /**
   * The shell script names the files, so this JVM's locale cannot refuse their paths. A Linux JVM
   * in the C locale can name no such file, so the installed launcher runs it in C.UTF-8.
   */
  @Test
  @EnabledOnOs({OS.LINUX, OS.MAC})
  void theLauncherOpensUtf8PathsInTheCLocale(@TempDir Path directory)
      throws IOException, InterruptedException {
    String output =
        runInTheCLocale(
            directory,
            "mkdir \"$2/répertoire\" && cd \"$2/répertoire\""
                + " && printf 'n: int\\n' > spéc.iris && printf '7\\n' > entrée.txt"
                + " && exec \"$1\" read \"$PWD/spéc.iris\" \"$PWD/entrée.txt\"\n",
            driverHome().resolve("bin").resolve("iris-driver").toString(),
            directory.toString());
    assertTrue(output.contains("\"value\":7"), output);
  }

  private static Path driverHome() {
    return Path.of(System.getProperty("iris.driverHome"));
  }

  /**
   * Runs {@code script} with {@code arguments} under {@code LC_ALL=C} and returns its output,
   * requiring exit status 0.
   */
  private static String runInTheCLocale(Path directory, String script, String... arguments)
      throws IOException, InterruptedException {
    Path file = Files.writeString(directory.resolve("run.sh"), script, UTF_8);
    List<String> command = new ArrayList<>(List.of("/bin/sh", file.toString()));
    command.addAll(List.of(arguments));
    var launcher = new ProcessBuilder(command);
    launcher.environment().put("LC_ALL", "C");
    launcher.environment().put("JAVA_HOME", System.getProperty("java.home"));
    Process process = launcher.redirectError(ProcessBuilder.Redirect.DISCARD).start();
    String output = new String(process.getInputStream().readAllBytes(), UTF_8);
    assertEquals(0, process.waitFor(), output);
    return output;
  }
}
