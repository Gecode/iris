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
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

class ConformanceSuiteTest {
  private static final Path REPOSITORY = Path.of("/repository");
  private static final Path READ_CASE = REPOSITORY.resolve("cases/a");
  private static final String REFUSAL =
      "read: driver misuse (exit 2); exit status: 2; stdout: \"\"; stderr: \"iris-driver:"
          + " unsupported: the Java reader does not implement parameters yet (task v1-043)\"";
  private static final String HOST =
      "read: host/adapter failure (exit 3); exit status: 3; stdout: \"\"; stderr: \"\"";
  private static final String OPENING = "conformance/cases/1.0/read/opening-a";
  private static final String TABLE_CASE = "conformance/cases/1.0/spec-examples/cases--intro";
  private static final String OTHER = "conformance/cases/1.0/spec-examples/cases--other";
  private static final ConformanceSuite.Outcome PASS =
      new ConformanceSuite.Outcome(true, List.of());

  private static List<String> account(
      ConformanceSuite.Outcome other, boolean transport, Map<String, ConformanceSuite.Gap> gaps) {
    return ConformanceSuite.account(
        Map.of(OPENING, PASS, TABLE_CASE, PASS, OTHER, other),
        Map.of(OPENING, false, TABLE_CASE, false, OTHER, transport),
        gaps,
        Set.of("intro"),
        2);
  }

  private static ConformanceSuite.Outcome fail(String detail) {
    return new ConformanceSuite.Outcome(false, List.of(detail));
  }

  private static Map<String, ConformanceSuite.Gap> gap(String task, String kind) {
    return Map.of(OTHER, new ConformanceSuite.Gap("needs it", task, kind));
  }

  @Test
  void acceptsAListedRefusalThatNamesItsTask() {
    assertEquals(List.of(), account(fail(REFUSAL), false, gap("v1-043", "language")));
    assertEquals(List.of(), account(fail(REFUSAL), true, gap("v1-043", "transport")));
    assertEquals(
        List.of(),
        account(fail("document: expected 1, actual 2"), false, gap("v1-043", "language")));
  }

  @Test
  void rejectsWhatTheAccountingDoesNotAllow() {
    assertEquals(1, account(fail(REFUSAL), false, Map.of()).size());
    assertEquals(1, account(fail(REFUSAL), false, gap("v1-044", "language")).size());
    assertEquals(1, account(fail(REFUSAL), false, gap("v1-043", "transport")).size());
    assertEquals(1, account(fail(REFUSAL), true, gap("v1-043", "language")).size());
    assertEquals(1, account(fail(HOST), false, gap("v1-043", "language")).size());
    assertEquals(1, account(PASS, false, gap("v1-043", "language")).size());
    var stale =
        Map.of("conformance/cases/1.0/gone", new ConformanceSuite.Gap("r", "v1-043", "language"));
    assertEquals(1, account(PASS, false, stale).size());
  }

  @Test
  void requiresTheOpeningCasesToPassWithoutAnEntry() {
    List<String> problems =
        ConformanceSuite.account(
            Map.of(OPENING, fail(REFUSAL), TABLE_CASE, PASS),
            Map.of(OPENING, false, TABLE_CASE, false),
            Map.of(TABLE_CASE, new ConformanceSuite.Gap("r", "v1-043", "language")),
            Set.of("intro"),
            2);
    assertEquals(2, problems.size(), problems.toString());
  }

  @Test
  void requiresEveryOpeningCaseOfTheTable() {
    assertEquals(
        2,
        ConformanceSuite.account(
                Map.of(OPENING, PASS), Map.of(OPENING, false), Map.of(), Set.of("intro"), 2)
            .size());
  }

  @Test
  void readsTheIdsOfTheFinishedStepsOfTheTable() {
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

        ## 7. Later
        | e | `w` |
        """;
    assertEquals(
        Set.of("x", "y-1", "z", "v", "u", "t", "s", "r"), ConformanceSuite.required(table));
    assertThrows(IllegalArgumentException.class, () -> ConformanceSuite.required("## 1. Next\n"));
    assertThrows(
        IllegalArgumentException.class,
        () -> ConformanceSuite.required("## 0. Opening job shop\n| a | `x` |\n"));
  }

  @Test
  void readsTheManifest() {
    String manifest =
        "{\"driver\":\"java\",\"language\":\"1.0\",\"cases\":{\"p\":"
            + "{\"reason\":\"r\",\"task\":\"v1-043\",\"kind\":\"transport\"}}}";
    assertEquals(
        Map.of("p", new ConformanceSuite.Gap("r", "v1-043", "transport")),
        ConformanceSuite.gaps(manifest));
    assertThrows(
        IllegalArgumentException.class,
        () -> ConformanceSuite.gaps(manifest.replace("v1-043", "v1-036")));
    assertThrows(
        IllegalArgumentException.class,
        () -> ConformanceSuite.gaps(manifest.replace("transport", "other")));
    assertThrows(
        IllegalArgumentException.class,
        () -> ConformanceSuite.gaps(manifest.replace("\"java\"", "\"rust\"")));
  }

  @Test
  void readsWhetherACaseAsksForARefusedForm() {
    assertEquals(false, ConformanceSuite.transportForm("operation = \"parse\" # a comment\n"));
    assertEquals(false, ConformanceSuite.transportForm("source = \"s\"\noperation = \"read\"\n"));
    assertEquals(
        false,
        ConformanceSuite.transportForm(
            "operation = \"read\"\ncarried_from = \"formats/f/c\"\nchange = \"spec/1.0/a.md#b\"\n"));
    assertEquals(true, ConformanceSuite.transportForm("operation=\"dzn\"\n[input]\nx = 1\n"));
    assertEquals(false, ConformanceSuite.transportForm("operation = \"read_all\"\n"));
    assertEquals(
        false, ConformanceSuite.transportForm("operation = \"read\"\nselector = { index = 0 }\n"));
    assertEquals(
        true,
        ConformanceSuite.transportForm(
            "operation = \"parse\"\nlibraries = [\"l.iris-library\"]\n"));
  }

  @ParameterizedTest
  @ValueSource(
      strings = {
        "\"operation\" = \"parse\"",
        "operation.kind = \"parse\"",
        "unknown = 1",
        "operation = \"format\"",
        "operation = 'parse'",
        "operation = \"parse\"\noperation = \"read\"",
        "source = \"s\"",
      })
  void rejectsMetadataOutsideTheSubset(String metadata) {
    assertThrows(IllegalArgumentException.class, () -> ConformanceSuite.transportForm(metadata));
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
