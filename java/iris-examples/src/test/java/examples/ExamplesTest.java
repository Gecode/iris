package examples;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.File;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.TimeUnit;
import java.util.stream.Stream;
import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.TestFactory;
import org.junit.jupiter.api.io.TempDir;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

/**
 * Runs each example from the repository root, as a reader of the guide does, in a JVM of its own.
 * It must exit with status 0, print nothing on standard error, and print its recording. Task v1-074
 * ports the guide and with it the test that the guide shows these examples.
 */
class ExamplesTest {
  private static final Path REPOSITORY = Path.of(System.getProperty("iris.repository", ""));
  private static final Path SOURCES = Path.of(System.getProperty("iris.examples", ""));
  private static final String CLASS_PATH = System.getProperty("iris.examplesClasspath", "");

  @TempDir Path scratch;

  private record Example(Path source, String mainClass) {
    Path recording() {
      String file = String.valueOf(source.getFileName());
      return source.resolveSibling(file.substring(0, file.lastIndexOf('.')) + ".out");
    }
  }

  @TestFactory
  Stream<DynamicTest> everyExamplePrintsItsRecording() throws IOException {
    return Stream.concat(
            examplesIn("java", ".java", "").stream(), examplesIn("kotlin", ".kt", "Kt").stream())
        .map(example -> DynamicTest.dynamicTest(example.mainClass(), () -> check(example)));
  }

  /** The command of view.sh prints the checked-in view of the job shop reader spec. */
  @ParameterizedTest
  @ValueSource(strings = {"java", "kotlin"})
  void theViewIsWhatTheCommandPrints(String language) throws IOException, InterruptedException {
    Path directory = SOURCES.resolve(language).resolve("examples");
    List<String> words = List.of(read(directory.resolve("view.sh")).strip().split(" "));
    assertEquals("iris", words.getFirst());
    List<String> command =
        new ArrayList<>(
            List.of("cargo", "run", "--quiet", "--locked", "--manifest-path", "rust/Cargo.toml"));
    command.addAll(List.of("-p", "gecode-iris-cli", "--bin", "iris", "--"));
    command.addAll(words.subList(1, words.size()));
    // Cargo may first have to build the command.
    assertEquals(read(directory.resolve("view.out")), run("view", command, 20));
  }

  private static List<Example> examplesIn(String language, String extension, String classSuffix)
      throws IOException {
    Path directory = SOURCES.resolve(language).resolve("examples");
    try (Stream<Path> files = Files.list(directory)) {
      List<Example> examples =
          files
              .filter(file -> file.toString().endsWith(extension))
              .filter(file -> !file.endsWith("package-info.java"))
              .sorted()
              .map(file -> new Example(file, mainClass(file, extension, classSuffix)))
              .toList();
      assertFalse(examples.isEmpty(), "no examples in " + directory);
      return examples;
    }
  }

  private static String mainClass(Path source, String extension, String classSuffix) {
    String file = String.valueOf(source.getFileName());
    return "examples." + file.substring(0, file.length() - extension.length()) + classSuffix;
  }

  private void check(Example example) throws IOException, InterruptedException {
    String java = Path.of(System.getProperty("java.home"), "bin", "java").toString();
    List<String> command = List.of(java, "-cp", CLASS_PATH, example.mainClass());
    assertEquals(read(example.recording()), run(example.mainClass(), command, 1));
  }

  /** Runs {@code command} from the repository root and returns its output. */
  private String run(String name, List<String> command, int minutes)
      throws IOException, InterruptedException {
    Path output = scratch.resolve(name + ".out");
    Path errors = scratch.resolve(name + ".err");
    Process process =
        new ProcessBuilder(command)
            .directory(REPOSITORY.toFile())
            .redirectInput(new File(devNull()))
            .redirectOutput(output.toFile())
            .redirectError(errors.toFile())
            .start();
    assertTrue(process.waitFor(minutes, TimeUnit.MINUTES), name + " did not finish");
    assertEquals(0, process.exitValue(), () -> name + ": " + read(errors));
    assertEquals("", read(errors));
    return read(output);
  }

  private static String devNull() {
    return System.getProperty("os.name").startsWith("Windows") ? "NUL" : "/dev/null";
  }

  /** Reads a file. Windows ends the lines of standard output with CRLF. */
  private static String read(Path file) {
    try {
      return Files.readString(file).replace("\r\n", "\n");
    } catch (IOException e) {
      throw new UncheckedIOException(e);
    }
  }
}
