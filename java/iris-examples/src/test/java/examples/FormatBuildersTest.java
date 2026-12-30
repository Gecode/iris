package examples;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertAll;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import dev.gecode.iris.build.Iris;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import org.junit.jupiter.api.function.Executable;
import org.junit.jupiter.api.io.TempDir;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.FieldSource;

/**
 * Checks the hand-written builder of every format against the format's reader spec: every case
 * gives the same document through the conformance runner and {@link FormatBuilderDriver}, and the
 * two specs are the same syntax tree.
 */
class FormatBuildersTest {
  static final List<String> LANGUAGES = FormatBuilder.LANGUAGES;

  private static final Path REPOSITORY = Path.of(System.getProperty("iris.repository", ""));
  private static final Path SOURCES = Path.of(System.getProperty("iris.examples", ""));
  private static final String CLASS_PATH = System.getProperty("iris.testClasspath", "");

  private static final Pattern SUMMARY =
      Pattern.compile("^Summary: total=(\\d+) pass=(\\d+)(.*)$", Pattern.MULTILINE);

  @TempDir Path scratch;

  @ParameterizedTest
  @FieldSource("LANGUAGES")
  void everyCaseReadsWithItsBuilder(String language) throws IOException, InterruptedException {
    List<Executable> checks = new ArrayList<>();
    int cases = 0;
    for (FormatBuilder builder : FormatBuilder.all(language)) {
      int expected =
          names(REPOSITORY.resolve("formats").resolve(builder.format() + "/cases")).size();
      Output report =
          conformance(
              "run",
              "--version",
              "1.0",
              "--driver",
              driverCommand(language, builder.format()),
              REPOSITORY.resolve("formats").resolve(builder.format()).toString());
      Matcher summary = SUMMARY.matcher(report.text());
      assertTrue(summary.find(), () -> "no summary in the report:\n" + report.text());
      System.out.printf(
          "%s %s: %s of %d cases pass%n", language, builder.format(), summary.group(2), expected);
      cases += Integer.parseInt(summary.group(2));
      List<String> counts = List.of(summary.group(1), summary.group(2));
      String count = Integer.toString(expected);
      checks.add(() -> assertEquals(List.of(count, count), counts, report.text()));
      checks.add(() -> assertFalse(report.text().contains("SKIP"), report.text()));
      checks.add(() -> assertEquals(0, report.status(), report.text()));
    }
    assertAll(checks);
    System.out.printf(
        "Format builders: %d formats, %d cases, 0 skipped (%s)%n",
        FormatBuilder.all(language).size(), cases, language);
  }

  @ParameterizedTest
  @FieldSource("LANGUAGES")
  void everySpecIsTheFormatsSyntaxTree(String language) throws IOException, InterruptedException {
    List<FormatBuilder> builders = FormatBuilder.all(language);
    var manifest = new StringBuilder();
    for (FormatBuilder builder : builders) {
      String file = builder.format() + ".iris";
      Path built = scratch.resolve(file);
      Files.writeString(built, Iris.builder(builder.body()).source());
      Path original = REPOSITORY.resolve("formats").resolve(builder.format()).resolve(file);
      manifest.append(original).append('\t').append(built).append('\n');
    }
    Path list = scratch.resolve("manifest.tsv");
    Files.writeString(list, manifest);
    Output report = conformance("compare", "--version", "1.0", "--manifest", list.toString());
    assertEquals(0, report.status(), report.text());
    String summary = "Compare summary: compared=" + builders.size() + " skipped=0 differences=0";
    assertTrue(report.text().contains(summary), report.text());
    System.out.println(language + " " + summary);
  }

  @ParameterizedTest
  @FieldSource("LANGUAGES")
  void everyFormatHasABuilderAndEveryBuilderAFormat(String language) throws IOException {
    List<FormatBuilder> builders = FormatBuilder.all(language);
    assertEquals(
        builders.stream().map(FormatBuilder::format).collect(Collectors.toSet()),
        names(REPOSITORY.resolve("formats")));
    Set<String> files =
        builders.stream()
            .map(FormatBuilder::file)
            .flatMap(file -> Stream.of(file, file.substring(0, file.indexOf('.')) + ".out"))
            .collect(Collectors.toSet());
    try (Stream<Path> entries = Files.list(SOURCES.resolve(language).resolve("examples"))) {
      assertEquals(
          files,
          entries
              .map(entry -> String.valueOf(entry.getFileName()))
              .filter(name -> name.startsWith("Build"))
              .collect(Collectors.toSet()));
    }
  }

  /** The names of the subdirectories of {@code directory}. */
  private static Set<String> names(Path directory) throws IOException {
    try (Stream<Path> entries = Files.list(directory)) {
      return entries
          .filter(Files::isDirectory)
          .map(entry -> String.valueOf(entry.getFileName()))
          .collect(Collectors.toSet());
    }
  }

  private record Output(int status, String text) {}

  private static Output conformance(String... arguments) throws IOException, InterruptedException {
    List<String> command =
        new ArrayList<>(
            List.of("cargo", "run", "--quiet", "--locked", "-p", "gecode-iris-conformance", "--"));
    command.addAll(List.of(arguments));
    Process process =
        new ProcessBuilder(command)
            .directory(REPOSITORY.resolve("rust").toFile())
            .redirectErrorStream(true)
            .start();
    String text = new String(process.getInputStream().readAllBytes(), UTF_8);
    return new Output(process.waitFor(), text);
  }

  /**
   * Returns the runner's command for the driver, with each word in single quotes, as {@code
   * ConformanceSuite} quotes it: on Windows {@code ProcessBuilder} would drop double quotes, and
   * the runner would then read the backslashes of a path as escapes.
   */
  private static String driverCommand(String language, String format) {
    String java = Path.of(System.getProperty("java.home"), "bin", "java").toString();
    return Stream.of(
            java,
            "-XX:TieredStopAtLevel=1",
            "-XX:+UseSerialGC",
            "-cp",
            CLASS_PATH,
            "examples.FormatBuilderDriver",
            language,
            format)
        .map(word -> "'" + word.replace("'", "'\\''") + "'")
        .collect(Collectors.joining(" "));
  }
}
