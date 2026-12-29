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
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import org.jspecify.annotations.Nullable;

/**
 * Runs the Iris 1.0 cases and the format library through the Rust runner with the Java driver, and
 * accounts for each case that does not pass yet.
 *
 * <p>This is development accounting, not a conformance pass: {@code conformance/gaps/java.json}
 * names every unfinished case with the task that owns it. The cases of the opening job shop and of
 * DIMACS CNF and PSPLIB must pass. Any other failure needs an entry, a listed case must fail, and a
 * refusal of the driver must name its entry's task. Crashes, timeouts, host failures and malformed
 * output always fail.
 */
final class ConformanceSuite {
  /** The 1.0 suite and the format library, which runs with it. */
  static final List<String> ROOTS = List.of("conformance/cases/1.0", "formats");

  static final String GAPS = "conformance/gaps/java.json";
  static final String READER_CASES = "docs/1.0-reader-cases.md";

  /**
   * The cases of the opening job shop and of DIMACS CNF and PSPLIB: those of the reader-case table
   * and two in {@code read/}.
   */
  static final int REQUIRED_CASES = 101;

  static final Set<String> TASKS =
      Set.of("v1-038", "v1-039", "v1-040", "v1-041", "v1-042", "v1-043");

  private static final int BATCH_SIZE = 25;
  private static final int MAX_PARALLEL_BATCHES = 8;
  private static final String DRIVER_MAIN_CLASS = "dev.gecode.iris.driver.Main";
  // The launcher's options from iris-driver/build.gradle.kts, and a heap for the largest cases.
  private static final List<String> DRIVER_JVM_OPTIONS =
      List.of("-XX:TieredStopAtLevel=1", "-XX:+UseSerialGC", "-XX:-UsePerfData", "-Xmx1g");
  private static final Set<String> TOP_LEVEL_KEYS =
      Set.of(
          "operation",
          "title",
          "section",
          "source",
          "tags",
          "carried_from",
          "change",
          "libraries",
          "selector",
          "requested_version");
  private static final Set<String> WHOLE_FILE_OPERATIONS = Set.of("read_all", "catalog", "dzn");
  private static final Pattern BARE_KEY = Pattern.compile("([A-Za-z0-9_-]+)\\s*=.*");
  private static final Pattern OPERATION =
      Pattern.compile("operation\\s*=\\s*\"(parse|read|read_all|catalog|dzn)\"\\s*(#.*)?");
  private static final Pattern OUTCOME = Pattern.compile("(PASS|FAIL) (.+)");
  private static final Pattern DRIVER_FAILURE =
      Pattern.compile("(parse|read|read_all|catalog|dzn): (.*); stdout: .*; stderr: (.*)");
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
   * @param task the Java task that adds it
   * @param kind {@code transport} for a request form the driver refuses, otherwise {@code language}
   */
  record Gap(String reason, String task, String kind) {}

  /**
   * Runs every case and throws unless the accounting holds.
   *
   * @return the summary line
   */
  String requireAccounted() throws IOException, InterruptedException, ExecutionException {
    List<Path> cases = new ArrayList<>();
    for (String root : ROOTS) {
      cases.addAll(discover(repository.resolve(root)));
    }
    Map<String, Gap> gaps = gaps(Files.readString(repository.resolve(GAPS), UTF_8));
    Set<String> required = required(Files.readString(repository.resolve(READER_CASES), UTF_8));
    Map<Path, Outcome> reported = run(cases);
    Map<String, Outcome> outcomes = new TreeMap<>();
    Map<String, Boolean> transport = new TreeMap<>();
    for (Path directory : cases) {
      String path = relative(directory);
      outcomes.put(path, requireNonNull(reported.get(directory)));
      transport.put(path, transportForm(directory));
    }
    List<String> problems = account(outcomes, transport, gaps, required, REQUIRED_CASES);
    if (!problems.isEmpty()) {
      throw new AssertionError(String.join("\n", problems));
    }
    long passed = outcomes.values().stream().filter(Outcome::passed).count();
    return "Development accounting "
        + outcomes.size()
        + " executed, "
        + passed
        + " passed, "
        + gaps.size()
        + " unfinished. This is not a conformance pass.";
  }

  /** Returns the repository path of {@code directory}, with forward slashes. */
  private String relative(Path directory) {
    return repository.relativize(directory).toString().replace(File.separatorChar, '/');
  }

  /**
   * Returns the problems of the accounting: a required case that fails, a failure without an entry
   * or of the wrong kind, a refusal that names another task, a hard driver failure, a listed case
   * that passes, and an entry for no case.
   *
   * @param outcomes the outcome of each case, by repository path
   * @param transport whether each case asks for a request form that the driver refuses
   * @param gaps the entries of the manifest
   * @param required the example IDs of the table's finished steps
   * @param requiredCount the number of cases that must pass
   */
  static List<String> account(
      Map<String, Outcome> outcomes,
      Map<String, Boolean> transport,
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
              : unaccounted(path, outcome, Boolean.TRUE.equals(transport.get(path)), gap);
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
  private static @Nullable String unaccounted(
      String path, Outcome outcome, boolean transport, @Nullable Gap gap) {
    if (gap == null) {
      return "a failure without an entry: " + path + " " + outcome.details();
    }
    Matcher driverFailure =
        outcome.details().stream()
            .map(DRIVER_FAILURE::matcher)
            .filter(Matcher::matches)
            .findFirst()
            .orElse(null);
    if (driverFailure == null) {
      return gap.kind().equals("language")
          ? null
          : "a language mismatch listed as " + gap.kind() + ": " + path;
    }
    if (!driverFailure.group(2).startsWith(MISUSE)) {
      return "a hard driver failure: " + path + " " + outcome.details();
    }
    String kind = transport ? "transport" : "language";
    if (!gap.kind().equals(kind)) {
      return "a refusal of kind " + kind + " listed as " + gap.kind() + ": " + path;
    }
    if (!driverFailure.group(3).contains("(task " + gap.task() + ")")) {
      return "a refusal that does not name " + gap.task() + ": " + path + " " + outcome.details();
    }
    return null;
  }

  /** Returns whether {@code path} is a hand-written case in {@code read/} or one of the table's. */
  private static boolean isRequired(String path, Set<String> required) {
    int slash = path.lastIndexOf('/');
    String name = path.substring(slash + 1);
    return path.substring(0, slash).endsWith("/read")
        || required.contains(name.substring(name.lastIndexOf("--") + 2));
  }

  /**
   * Returns the example IDs of the finished steps of the reader-case table, the opening job shop
   * and DIMACS CNF and PSPLIB: those in backquotes in the table rows from the opening heading to
   * the heading of step 2.
   */
  static Set<String> required(String table) {
    int from = table.indexOf("## 0. Opening job shop");
    int to = table.indexOf("\n## 2.", from);
    if (from < 0 || to < 0) {
      throw new IllegalArgumentException("the reader-case table has no opening steps");
    }
    Set<String> ids = new TreeSet<>();
    for (String row :
        table.substring(from, to).lines().filter(line -> line.startsWith("|")).toList()) {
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
        || !TASKS.contains(task)
        || !Set.of("transport", "language").contains(kind)) {
      throw new IllegalArgumentException("a blank reason, unknown task or unknown kind: " + path);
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

  /** Runs {@code selected} in batches. */
  private Map<Path, Outcome> run(List<Path> selected)
      throws InterruptedException, ExecutionException {
    List<Callable<Map<Path, Outcome>>> batches = new ArrayList<>();
    for (int start = 0; start < selected.size(); start += BATCH_SIZE) {
      List<Path> batch = selected.subList(start, Math.min(start + BATCH_SIZE, selected.size()));
      batches.add(() -> runBatch(batch));
    }
    int threads = Math.min(Runtime.getRuntime().availableProcessors(), MAX_PARALLEL_BATCHES);
    Map<Path, Outcome> outcomes = new LinkedHashMap<>();
    try (ExecutorService pool = Executors.newFixedThreadPool(threads)) {
      for (Future<Map<Path, Outcome>> batch : pool.invokeAll(batches)) {
        outcomes.putAll(batch.get());
      }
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

  /** Returns whether the case in {@code directory} asks for a request form the driver refuses. */
  private static boolean transportForm(Path directory) throws IOException {
    return Files.exists(directory.resolve("params.json"))
        || transportForm(Files.readString(directory.resolve("case.toml"), UTF_8));
  }

  /**
   * Returns whether the text of a {@code case.toml} asks for a whole-file operation, a selector or
   * libraries, which the driver refuses before it reads the spec.
   *
   * <p>This reads only the subset of TOML that the cases use before their first table, and rejects
   * anything else, so that no case can silently change its request.
   */
  static boolean transportForm(String metadata) {
    String operation = null;
    boolean transport = false;
    for (String text : metadata.split("\n", -1)) {
      String line = text.strip();
      if (line.startsWith("[")) {
        break;
      }
      if (line.isEmpty() || line.startsWith("#")) {
        continue;
      }
      Matcher key = BARE_KEY.matcher(line);
      if (!key.matches() || !TOP_LEVEL_KEYS.contains(key.group(1))) {
        throw new IllegalArgumentException("unexpected metadata line: " + line);
      }
      switch (key.group(1)) {
        case "operation" -> {
          Matcher value = OPERATION.matcher(line);
          if (operation != null || !value.matches()) {
            throw new IllegalArgumentException("bad or repeated operation: " + line);
          }
          operation = value.group(1);
        }
        case "selector", "libraries" -> transport = true;
        default -> {}
      }
    }
    if (operation == null) {
      throw new IllegalArgumentException("a case without an operation");
    }
    return transport || WHOLE_FILE_OPERATIONS.contains(operation);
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
    process.waitFor();
    return outcomes(report, cases);
  }
}
