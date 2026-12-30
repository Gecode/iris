package dev.gecode.iris;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/**
 * Every Java module is either in the live build or suspended in {@code
 * conformance/gaps/java-tests.json} with the task that brings it back, and every test removed from
 * a live module is listed there with its replacement.
 */
class TestInventoryTest {
  private static final String REVISION = "e32d9f308c9593116505843ef1f3cb432250cd56";
  private static final Pattern INCLUDED = Pattern.compile("\"([a-z-]+)\"");
  private static final Pattern TASK = Pattern.compile("v1-0[4-7][0-9]|v1-03[89]");

  /** The listed sources of a live module that stay in the tree, out of its build. */
  private static final Set<String> KEPT = Set.of("java/iris-examples/src/main/kotlin");

  private static Path repository() {
    return Path.of(System.getProperty("iris.repository"));
  }

  private static Map<?, ?> families() throws IOException {
    Map<String, @Nullable Object> inventory =
        JsonText.object(
            Files.readString(repository().resolve("conformance/gaps/java-tests.json"), UTF_8));
    assertEquals(Set.of("revision", "families"), inventory.keySet());
    assertEquals(REVISION, inventory.get("revision"));
    return assertInstanceOf(Map.class, inventory.get("families"));
  }

  /** Returns the projects that {@code java/settings.gradle.kts} includes. */
  private static Set<String> included() throws IOException {
    String settings = Files.readString(repository().resolve("java/settings.gradle.kts"), UTF_8);
    String include = settings.substring(settings.indexOf("include("));
    Matcher name = INCLUDED.matcher(include.substring(0, include.indexOf(')')));
    Set<String> included = new TreeSet<>();
    while (name.find()) {
      included.add(name.group(1));
    }
    return included;
  }

  /**
   * Returns the modules of the Java build: directories with a build but no settings of their own.
   */
  private static Set<String> modules() throws IOException {
    Set<String> modules = new TreeSet<>();
    try (Stream<Path> children = Files.list(repository().resolve("java"))) {
      for (Path child : children.toList()) {
        if (Files.exists(child.resolve("build.gradle.kts"))
            && !Files.exists(child.resolve("settings.gradle.kts"))) {
          modules.add(child.getFileName().toString());
        }
      }
    }
    return modules;
  }

  @Test
  void everyModuleIsLiveOrSuspended() throws IOException {
    Map<?, ?> families = families();
    Set<String> included = included();
    assertTrue(included.contains("iris") && included.contains("iris-driver"), included.toString());
    for (String module : modules()) {
      boolean suspended = families.containsKey("java/" + module);
      assertTrue(included.contains(module) != suspended, module);
    }
    for (String module : included) {
      assertTrue(modules().contains(module), module);
    }
  }

  @Test
  void everyKeptSourceDirectoryIsListed() throws IOException {
    assertTrue(families().keySet().containsAll(KEPT), KEPT.toString());
  }

  @Test
  void everyFamilyNamesItsTaskAndReplacement() throws IOException {
    for (Map.Entry<?, ?> entry : families().entrySet()) {
      String path = (String) entry.getKey();
      Map<?, ?> family = assertInstanceOf(Map.class, entry.getValue());
      assertEquals(Set.of("task", "reason", "replacement"), family.keySet(), path);
      String task = assertInstanceOf(String.class, family.get("task"));
      String reason = assertInstanceOf(String.class, family.get("reason"));
      String replacement = assertInstanceOf(String.class, family.get("replacement"));
      assertTrue(TASK.matcher(task).matches(), path);
      assertFalse(reason.isBlank(), path);
      assertGone(path);
      assertPresent(replacement);
    }
  }

  /**
   * Checks that a suspended module or source directory is still in the tree and that a removed test
   * is gone.
   */
  private static void assertGone(String path) throws IOException {
    int hash = path.indexOf('#');
    if (hash < 0) {
      Path target = repository().resolve(path);
      boolean kept = path.split("/").length == 2 || KEPT.contains(path);
      assertEquals(kept, kept ? Files.isDirectory(target) : Files.exists(target), path);
      return;
    }
    String source = Files.readString(repository().resolve(path.substring(0, hash)), UTF_8);
    assertFalse(source.contains(" " + path.substring(hash + 1) + "("), path);
  }

  private static void assertPresent(String path) throws IOException {
    int hash = path.indexOf('#');
    Path file = repository().resolve(hash < 0 ? path : path.substring(0, hash));
    assertTrue(Files.exists(file), path);
    if (hash >= 0) {
      assertTrue(
          Files.readString(file, UTF_8).contains(" " + path.substring(hash + 1) + "("), path);
    }
  }
}
