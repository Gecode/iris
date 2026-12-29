package dev.gecode.iris;

import static java.nio.charset.StandardCharsets.UTF_8;
import static java.util.Objects.requireNonNull;

import java.io.File;
import java.io.IOException;
import java.nio.file.FileVisitResult;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.SimpleFileVisitor;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import org.jspecify.annotations.Nullable;

/**
 * Runs the Iris 1.0 cases and the format library through the Rust runner with the Java driver.
 *
 * <p>Every case must pass that {@code conformance/gaps/java.json} does not list. The reader has
 * every step of {@code docs/1.0-reader-cases.md}, so the file is empty. A case that a new language
 * form adds can wait there with the task that owns it, but not one of that table. A listed case
 * must fail, and a crash, a timeout, a host failure and malformed output always fail.
 */
final class ConformanceSuite {
  /** The 1.0 suite and the format library, which runs with it. */
  static final List<String> ROOTS = List.of("conformance/cases/1.0", "formats");

  static final String GAPS = "conformance/gaps/java.json";
  static final String READER_CASES = "docs/1.0-reader-cases.md";

  /**
   * The cases that no entry can excuse: those of the reader-case table and two in {@code read/}.
   */
  static final int REQUIRED_CASES = 272;

  /** The cases of one run of the runner, whose paths must fit a Windows command line. */
  private static final int BATCH_SIZE = 100;

  private static final String DRIVER_MAIN_CLASS = "dev.gecode.iris.driver.Main";
  // The launcher's options from iris-driver/build.gradle.kts, and a heap for the largest cases.
  private static final List<String> DRIVER_JVM_OPTIONS =
      List.of("-XX:TieredStopAtLevel=1", "-XX:+UseSerialGC", "-XX:-UsePerfData", "-Xmx1g");
  private static final Pattern OUTCOME = Pattern.compile("(PASS|FAIL) (.+)");
  private static final Pattern DRIVER_FAILURE =
      Pattern.compile("(?:parse|read|read_all|catalog|dzn): (.*); stdout: .*; stderr: .*");
  private static final Pattern TASK = Pattern.compile("v1-[0-9]{3}");
  private static final Pattern EXAMPLE_ID = Pattern.compile("`([a-z0-9-]+)`");
  private static final String MISUSE = "driver misuse (exit 2)";
  private static final String VERBATIM_PREFIX = "//?/";

  private final Path repository;
  private final String driver;

  ConformanceSuite(Path repository, String driver) {
    this.repository = repository;
    this.driver = driver;
  }

  /** Returns the suite for the driver and repository that Gradle passes to the tests. */
  static ConformanceSuite fromBuild() throws IOException {
    // The runner reports a case by its real path.
    return new ConformanceSuite(
        Path.of(System.getProperty("iris.repository")).toRealPath(),
        driverCommand(
            Path.of(System.getProperty("java.home"), "bin", "java"),
            Path.of(System.getProperty("iris.driverHome"))));
  }

  /**
   * Returns the runner's command for the driver installed in {@code driverHome}.
   *
   * <p>It starts {@code java} rather than the installed launcher, as Rust refuses to pass the
   * newline that ends a {@code params.json} to the launcher's batch file on Windows. Each word is
   * in single quotes: on Windows {@code ProcessBuilder} would drop double quotes around the
   * command, and the runner would then read the backslashes of a path as escapes.
   */
  static String driverCommand(Path java, Path driverHome) {
    List<String> words = new ArrayList<>();
    words.add(java.toString());
    words.addAll(DRIVER_JVM_OPTIONS);
    words.addAll(List.of("-cp", driverHome.resolve("lib") + File.separator + "*"));
    words.add(DRIVER_MAIN_CLASS);
    return words.stream().map(ConformanceSuite::quoted).collect(Collectors.joining(" "));
  }

  private static String quoted(String word) {
    return "'" + word.replace("'", "'\\''") + "'";
  }

  /**
   * What the runner reported for one case.
   *
   * @param passed whether the case passed
   * @param details the lines that explain a failure
   */
  record Outcome(boolean passed, List<String> details) {
    Outcome {
      details = List.copyOf(details);
    }
  }

  /**
   * An unfinished case of the manifest.
   *
   * @param reason what the Java reader lacks
   * @param task the task that adds it
   * @param kind {@code transport} for a request that the driver refuses as misuse, otherwise {@code
   *     language}
   */
  record Gap(String reason, String task, String kind) {}

  /**
   * Runs every case and throws unless the accounting holds.
   *
   * @return the summary line
   */
  String requireAccounted() throws IOException, InterruptedException {
    List<Path> cases = new ArrayList<>();
    for (String root : ROOTS) {
      cases.addAll(discover(repository.resolve(root)));
    }
    Map<String, Gap> gaps = gaps(Files.readString(repository.resolve(GAPS), UTF_8));
    Set<String> required = required(Files.readString(repository.resolve(READER_CASES), UTF_8));
    Map<Path, Outcome> reported = run(cases);
    Map<String, Outcome> outcomes = new TreeMap<>();
    for (Path directory : cases) {
      outcomes.put(relative(directory), requireNonNull(reported.get(directory)));
    }
    List<String> problems = account(outcomes, gaps, required, REQUIRED_CASES);
    if (!problems.isEmpty()) {
      throw new AssertionError(String.join("\n", problems));
    }
    String summary =
        "Java conformance: " + outcomes.size() + " cases, " + (outcomes.size() - gaps.size());
    return gaps.isEmpty()
        ? summary + " passed"
        : summary + " passed, " + gaps.size() + " unfinished. This is not a conformance pass.";
  }

  /** Returns the repository path of {@code directory}, with forward slashes. */
  private String relative(Path directory) {
    return repository.relativize(directory).toString().replace(File.separatorChar, '/');
  }

  /**
   * Returns the problems of the run: a required case that fails, a failure without an entry or of
   * the wrong kind, a hard driver failure, a listed case that passes, and an entry for no case.
   *
   * @param outcomes the outcome of each case, by repository path
   * @param gaps the entries of the manifest
   * @param required the example IDs of the table
   * @param requiredCount the number of cases that must pass
   */
  static List<String> account(
      Map<String, Outcome> outcomes,
      Map<String, Gap> gaps,
      Set<String> required,
      int requiredCount) {
    List<String> problems = new ArrayList<>();
    Set<String> stale = new TreeSet<>(gaps.keySet());
    stale.removeAll(outcomes.keySet());
    stale.forEach(path -> problems.add("an entry for no case: " + path));
    List<String> requiredCases = new ArrayList<>();
    for (Map.Entry<String, Outcome> entry : outcomes.entrySet()) {
      String path = entry.getKey();
      Outcome outcome = entry.getValue();
      Gap gap = gaps.get(path);
      boolean isRequired = isRequired(path, required);
      if (isRequired) {
        requiredCases.add(path);
        if (gap != null) {
          problems.add("an entry for a required case: " + path);
        }
      }
      if (outcome.passed()) {
        if (gap != null && !isRequired) {
          problems.add("remove the entry of a passing case: " + path);
        }
        continue;
      }
      String failure =
          isRequired
              ? "a required case fails: " + path + " " + outcome.details()
              : unaccounted(path, outcome, gap);
      if (failure != null) {
        problems.add(failure);
      }
    }
    for (String id : required) {
      long matches = requiredCases.stream().filter(path -> path.endsWith("--" + id)).count();
      if (matches != 1) {
        problems.add("the table's example " + id + " names " + matches + " cases");
      }
    }
    if (requiredCases.size() != requiredCount) {
      problems.add(
          "expected " + requiredCount + " required cases, but found " + requiredCases.size());
    }
    return problems;
  }

  /**
   * Returns what is wrong with the failure of the case at {@code path}, or null if it is listed.
   */
  private static @Nullable String unaccounted(String path, Outcome outcome, @Nullable Gap gap) {
    if (gap == null) {
      return "a failure without an entry: " + path + " " + outcome.details();
    }
    String kind = "language";
    for (String detail : outcome.details()) {
      Matcher driverFailure = DRIVER_FAILURE.matcher(detail);
      if (driverFailure.matches()) {
        if (!driverFailure.group(1).startsWith(MISUSE)) {
          return "a hard driver failure: " + path + " " + outcome.details();
        }
        kind = "transport";
      }
    }
    return gap.kind().equals(kind)
        ? null
        : "a failure of kind " + kind + " listed as " + gap.kind() + ": " + path;
  }

  /** Returns whether {@code path} is a hand-written case in {@code read/} or one of the table's. */
  private static boolean isRequired(String path, Set<String> required) {
    int slash = path.lastIndexOf('/');
    String name = path.substring(slash + 1);
    return path.substring(0, slash).endsWith("/read")
        || required.contains(name.substring(name.lastIndexOf("--") + 2));
  }

  /**
   * Returns the example IDs of the reader-case table, from the opening job shop to libraries,
   * parameters and dzn: those in backquotes in the table rows after the opening heading.
   */
  static Set<String> required(String table) {
    int from = table.indexOf("## 0. Opening job shop");
    if (from < 0 || table.indexOf("\n## 7. ", from) < 0) {
      throw new IllegalArgumentException("the reader-case table lacks its first or last step");
    }
    Set<String> ids = new TreeSet<>();
    for (String row : table.substring(from).lines().filter(line -> line.startsWith("|")).toList()) {
      Matcher id = EXAMPLE_ID.matcher(row);
      while (id.find()) {
        ids.add(id.group(1));
      }
    }
    return ids;
  }

  /**
   * Returns the entries of the manifest {@code text}, checking its driver, language, tasks and
   * kinds.
   */
  static Map<String, Gap> gaps(String text) {
    Map<String, @Nullable Object> manifest = JsonText.object(text);
    if (!"java".equals(manifest.get("driver")) || !"1.0".equals(manifest.get("language"))) {
      throw new IllegalArgumentException("the manifest is not for the Java driver and 1.0");
    }
    if (!(manifest.get("cases") instanceof Map<?, ?> cases) || manifest.size() != 3) {
      throw new IllegalArgumentException("the manifest needs exactly driver, language and cases");
    }
    Map<String, Gap> gaps = new LinkedHashMap<>();
    cases.forEach((path, value) -> gaps.put((String) path, gap((String) path, value)));
    return gaps;
  }

  private static Gap gap(String path, @Nullable Object value) {
    if (!(value instanceof Map<?, ?> fields)
        || !Set.of("reason", "task", "kind").equals(fields.keySet())
        || !(fields.get("reason") instanceof String reason)
        || !(fields.get("task") instanceof String task)
        || !(fields.get("kind") instanceof String kind)) {
      throw new IllegalArgumentException("an entry needs reason, task and kind: " + path);
    }
    if (reason.isBlank()
        || !TASK.matcher(task).matches()
        || !Set.of("transport", "language").contains(kind)) {
      throw new IllegalArgumentException("a blank reason, no task or an unknown kind: " + path);
    }
    return new Gap(reason, task, kind);
  }

  /**
   * Returns the outcome of each case, from the runner's report on {@code cases}. A report that
   * leaves out a case, or that says something else about one, is an error.
   */
  static Map<Path, Outcome> outcomes(String report, List<Path> cases) {
    Map<Path, Outcome> outcomes = new LinkedHashMap<>();
    Path current = null;
    boolean passed = false;
    List<String> details = new ArrayList<>();
    for (String line : report.lines().toList()) {
      if (current != null && line.startsWith("  ")) {
        details.add(line.substring(2));
        continue;
      }
      if (current != null) {
        outcomes.put(current, new Outcome(passed, details));
        current = null;
        details = new ArrayList<>();
      }
      Matcher outcome = OUTCOME.matcher(line);
      if (outcome.matches()) {
        current = Path.of(withNativeSeparators(outcome.group(2)));
        passed = outcome.group(1).equals("PASS");
      }
    }
    if (current != null) {
      outcomes.put(current, new Outcome(passed, details));
    }
    if (!outcomes.keySet().equals(Set.copyOf(cases))) {
      throw new AssertionError("the runner did not report each case once:\n" + report);
    }
    return outcomes;
  }

  /**
   * Returns a reported path that {@code Path} can read. On Windows the runner reports verbatim
   * paths with forward slashes, and {@code Path} knows that prefix, for drives and UNC shares
   * alike, only with backslashes.
   */
  static String withNativeSeparators(String reported) {
    return reported.startsWith(VERBATIM_PREFIX) ? reported.replace('/', '\\') : reported;
  }

  /** Runs {@code selected} in batches, whose cases the runner reads side by side. */
  private Map<Path, Outcome> run(List<Path> selected) throws IOException, InterruptedException {
    Map<Path, Outcome> outcomes = new LinkedHashMap<>();
    for (int start = 0; start < selected.size(); start += BATCH_SIZE) {
      int end = Math.min(start + BATCH_SIZE, selected.size());
      outcomes.putAll(runBatch(selected.subList(start, end)));
    }
    return outcomes;
  }

  /** Returns the case directories under {@code root}, in order, without following links. */
  static List<Path> discover(Path root) throws IOException {
    List<Path> cases = new ArrayList<>();
    Files.walkFileTree(
        root,
        new SimpleFileVisitor<>() {
          @Override
          public FileVisitResult preVisitDirectory(Path directory, BasicFileAttributes attributes) {
            if (Files.exists(directory.resolve("case.toml"))) {
              cases.add(directory);
              return FileVisitResult.SKIP_SUBTREE;
            }
            return FileVisitResult.CONTINUE;
          }
        });
    return cases.stream().sorted().toList();
  }

  private Map<Path, Outcome> runBatch(List<Path> cases) throws IOException, InterruptedException {
    List<String> command =
        new ArrayList<>(
            List.of(
                "cargo",
                "run",
                "--quiet",
                "--locked",
                "-p",
                "gecode-iris-conformance",
                "--",
                "run",
                "--driver",
                driver,
                "--version",
                "1.0"));
    cases.forEach(directory -> command.add(directory.toString()));
    var builder = new ProcessBuilder(command);
    builder.directory(repository.resolve("rust").toFile());
    builder.redirectErrorStream(true);
    Process process = builder.start();
    String report = new String(process.getInputStream().readAllBytes(), UTF_8);
    int status = process.waitFor();
    // The runner exits with 1 when a case fails.
    if (status > 1) {
      throw new AssertionError("the runner exited with " + status + ":\n" + report);
    }
    return outcomes(report, cases);
  }
}
