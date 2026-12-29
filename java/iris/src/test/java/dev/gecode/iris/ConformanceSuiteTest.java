package dev.gecode.iris;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class ConformanceSuiteTest {
  private static final Path REPOSITORY = Path.of("/repository");
  private static final Path READ_CASE = REPOSITORY.resolve("cases/a");
  private static final String REFUSAL =
      "read: driver misuse (exit 2); exit status: 2; stdout: \"\"; stderr: \"iris-driver:"
          + " unknown command: count\"";
  private static final String HOST =
      "read: host/adapter failure (exit 3); exit status: 3; stdout: \"\"; stderr: \"\"";
  private static final String OPENING = "conformance/cases/1.0/read/opening-a";
  private static final String TABLE_CASE = "conformance/cases/1.0/spec-examples/cases--intro";
  private static final String OTHER = "conformance/cases/1.0/spec-examples/cases--other";
  private static final ConformanceSuite.Outcome PASS =
      new ConformanceSuite.Outcome(true, List.of());

  private static List<String> account(
      ConformanceSuite.Outcome other, Map<String, ConformanceSuite.Gap> gaps) {
    return ConformanceSuite.account(
        Map.of(OPENING, PASS, TABLE_CASE, PASS, OTHER, other), gaps, Set.of("intro"), 2);
  }

  private static ConformanceSuite.Outcome fail(String detail) {
    return new ConformanceSuite.Outcome(false, List.of(detail));
  }

  private static Map<String, ConformanceSuite.Gap> gap(String kind) {
    return Map.of(OTHER, new ConformanceSuite.Gap("needs it", "v1-099", kind));
  }

  @Test
  void acceptsAPassWithoutEntriesAndAListedFailure() {
    assertEquals(List.of(), account(PASS, Map.of()));
    assertEquals(List.of(), account(fail(REFUSAL), gap("transport")));
    assertEquals(List.of(), account(fail("document: expected 1, actual 2"), gap("language")));
  }

  @Test
  void rejectsWhatTheAccountingDoesNotAllow() {
    assertEquals(1, account(fail(REFUSAL), Map.of()).size());
    assertEquals(1, account(fail(REFUSAL), gap("language")).size());
    assertEquals(1, account(fail("document: expected 1, actual 2"), gap("transport")).size());
    assertEquals(1, account(fail(HOST), gap("transport")).size());
    assertEquals(1, account(fail(HOST), gap("language")).size());
    assertEquals(1, account(PASS, gap("language")).size());
    var stale =
        Map.of("conformance/cases/1.0/gone", new ConformanceSuite.Gap("r", "v1-099", "language"));
    assertEquals(1, account(PASS, stale).size());
  }

  @Test
  void requiresTheOpeningCasesToPassWithoutAnEntry() {
    List<String> problems =
        ConformanceSuite.account(
            Map.of(OPENING, fail(REFUSAL), TABLE_CASE, PASS),
            Map.of(TABLE_CASE, new ConformanceSuite.Gap("r", "v1-099", "language")),
            Set.of("intro"),
            2);
    assertEquals(2, problems.size(), problems.toString());
  }

  @Test
  void requiresEveryOpeningCaseOfTheTable() {
    assertEquals(
        2, ConformanceSuite.account(Map.of(OPENING, PASS), Map.of(), Set.of("intro"), 2).size());
  }

  @Test
  void readsTheIdsOfTheTable() {
    String table =
        """
        ## 0. Opening job shop
        | a | `x`, `y-1` |

        ## 1. Next

        A `type` reader.

        | b | `z` |

        ## 2. More
        | c | `v` |

        ## 3. Even more
        | d | `u` |

        ## 4. Yet more
        | t | `t` |

        ## 5. Still more
        | s | `s` |

        ## 6. Files
        | f | `r` |

        ## 7. Libraries
        | e | `w` |
        """;
    assertEquals(
        Set.of("x", "y-1", "z", "v", "u", "t", "s", "r", "w"), ConformanceSuite.required(table));
    assertThrows(IllegalArgumentException.class, () -> ConformanceSuite.required("## 1. Next\n"));
    assertThrows(
        IllegalArgumentException.class,
        () -> ConformanceSuite.required("## 0. Opening job shop\n| a | `x` |\n"));
  }

  @Test
  void readsTheManifest() {
    String manifest =
        "{\"driver\":\"java\",\"language\":\"1.0\",\"cases\":{\"p\":"
            + "{\"reason\":\"r\",\"task\":\"v1-099\",\"kind\":\"transport\"}}}";
    assertEquals(
        Map.of("p", new ConformanceSuite.Gap("r", "v1-099", "transport")),
        ConformanceSuite.gaps(manifest));
    assertThrows(
        IllegalArgumentException.class,
        () -> ConformanceSuite.gaps(manifest.replace("v1-099", "later")));
    assertThrows(
        IllegalArgumentException.class,
        () -> ConformanceSuite.gaps(manifest.replace("transport", "other")));
    assertThrows(
        IllegalArgumentException.class,
        () -> ConformanceSuite.gaps(manifest.replace("\"java\"", "\"rust\"")));
  }

  @Test
  void discoversCasesWithoutEnteringThem(@TempDir Path root) throws IOException {
    Path outer = Files.createDirectories(root.resolve("a/outer"));
    Files.writeString(outer.resolve("case.toml"), "");
    Path inner = Files.createDirectories(outer.resolve("inner"));
    Files.writeString(inner.resolve("case.toml"), "");
    Path binary = Files.createDirectories(root.resolve("b"));
    Files.writeString(binary.resolve("case.toml"), "");
    Files.write(binary.resolve("spec.bin"), new byte[] {(byte) 0xff});
    Files.writeString(Files.createDirectories(root.resolve("c")).resolve("spec.iris"), "");
    assertEquals(List.of(outer, binary), ConformanceSuite.discover(root));
  }

  @Test
  void readsTheOutcomesOfABatch() {
    Path other = REPOSITORY.resolve("cases/with space");
    String report =
        "PASS " + READ_CASE + "\nFAIL " + other + "\n  a detail\nSummary: total=2 pass=1\n";
    assertEquals(
        Map.of(READ_CASE, PASS, other, fail("a detail")),
        ConformanceSuite.outcomes(report, List.of(READ_CASE, other)));
  }

  @Test
  void readsAVerbatimPathFromTheRunner() {
    assertEquals("\\\\?\\D:\\a\\case", ConformanceSuite.withNativeSeparators("//?/D:/a/case"));
    assertEquals(
        "\\\\?\\UNC\\host\\share\\case",
        ConformanceSuite.withNativeSeparators("//?/UNC/host/share/case"));
    assertEquals("/a/case", ConformanceSuite.withNativeSeparators("/a/case"));
  }

  @Test
  void quotesTheDriverCommandForTheRunner() {
    String command = ConformanceSuite.driverCommand(Path.of("it's", "java"), Path.of("home"));
    assertTrue(command.startsWith("'it'\\''s" + File.separator + "java' '-XX:"), command);
    assertTrue(
        command.endsWith(
            " '-cp' 'home"
                + File.separator
                + "lib"
                + File.separator
                + "*' 'dev.gecode.iris.driver.Main'"),
        command);
  }

  @Test
  void rejectsAReportThatLeavesOutACase() {
    List<Path> cases = List.of(READ_CASE, REPOSITORY.resolve("cases/c"));
    assertThrows(
        AssertionError.class, () -> ConformanceSuite.outcomes("PASS " + READ_CASE + "\n", cases));
    assertThrows(AssertionError.class, () -> ConformanceSuite.outcomes("error: bad", cases));
  }
}
