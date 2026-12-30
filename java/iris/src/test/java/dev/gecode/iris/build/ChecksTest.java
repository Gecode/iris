package dev.gecode.iris.build;

import static dev.gecode.iris.build.Iris.*;
import static java.util.Objects.requireNonNull;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import dev.gecode.iris.Data;
import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.Params;
import dev.gecode.iris.build.BuildException.Kind;
import java.util.List;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.Consumer;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;

/**
 * The builder's own checks, one group per {@link Kind}, and the errors of the language in the text
 * that a builder writes. Each failure names the line of this file that made the statement.
 */
class ChecksTest {
  /** {@return the line after the caller's} */
  static int next() {
    return StackWalker.getInstance()
            .walk(frames -> frames.skip(1).findFirst().orElseThrow())
            .getLineNumber()
        + 1;
  }

  /** Runs {@code body}, which sets {@code at[0]}, and checks that the failure names that line. */
  @CanIgnoreReturnValue
  static BuildException fails(Kind kind, int[] at, Executable body) {
    BuildException failure = assertThrows(BuildException.class, body);
    assertEquals(kind, failure.kind(), failure.getMessage());
    StackTraceElement site = requireNonNull(failure.callSite(), failure.getMessage());
    assertEquals("ChecksTest.java", site.getFileName(), failure.getMessage());
    assertEquals(at[0], site.getLineNumber(), failure.getMessage());
    assertTrue(failure.getMessage().contains("call site: " + site), failure.getMessage());
    return failure;
  }

  @CanIgnoreReturnValue
  private static BuildException fails(Kind kind, Runnable body) {
    BuildException failure = assertThrows(BuildException.class, () -> spec(body));
    assertEquals(kind, failure.kind(), failure.getMessage());
    return failure;
  }

  // Null handles

  @Test
  @SuppressWarnings("NullAway") // As a static handle that is declared below the spec.
  void aNullHandleSaysToDeclareItAboveTheSpec() {
    IntField<Long> n = intField("n");
    IntField<Long> late = null;
    IntParam lateParam = null;
    List<Runnable> bodies =
        List.of(
            () -> read(late, intType()),
            () -> compute(late, n),
            () -> compute(n, late),
            () -> check(n.gt(late), "message"),
            () -> readLine("{}", capture(late, intType())),
            () -> sections(untilEof(), () -> arm(late, "N", intType())),
            () -> read(record1("rows"), keyed(1, late, 1, () -> {})),
            () -> param(lateParam, intType()));
    for (Runnable body : bodies) {
      assertNullHandle(() -> spec(body));
    }
    assertNullHandle(() -> Params.of().with(lateParam, 1L));
    Data data = spec(() -> read(n, intType())).read("1");
    assertNullHandle(() -> data.get(late));
  }

  private static void assertNullHandle(Executable use) {
    String message = requireNonNull(assertThrows(NullPointerException.class, use).getMessage());
    assertTrue(message.endsWith("declare handles above the reader spec that uses them"), message);
  }

  // Scope

  @Test
  void aStatementOutsideABuilderThrows() {
    var x = intField("x");
    assertThrows(IllegalStateException.class, () -> read(x, intType()));
    assertThrows(IllegalStateException.class, () -> path("x"));
  }

  @Test
  void aBodyKeptAndRunLaterThrows() throws InterruptedException {
    AtomicReference<@Nullable Runnable> kept = new AtomicReference<>();
    var _ = builder(() -> kept.set(() -> check(lit(true), "kept")));
    Runnable body = requireNonNull(kept.get());
    assertThrows(IllegalStateException.class, body::run);
    AtomicReference<@Nullable Throwable> thrown = new AtomicReference<>();
    var _ =
        builder(() -> {
          Thread other = new Thread(() -> check(lit(true), "elsewhere"));
          other.setUncaughtExceptionHandler((thread, error) -> thrown.set(error));
          other.start();
          try {
            other.join();
          } catch (InterruptedException e) {
            throw new AssertionError(e);
          }
        });
    assertInstanceOf(IllegalStateException.class, thrown.get());
  }

  @Test
  void anArmStandsOnlyInSections() {
    int[] at = new int[1];
    fails(
        Kind.SCOPE,
        at,
        () ->
            spec(() -> {
              at[0] = next();
              arm(intField("x"), "X", intType());
            }));
    fails(
        Kind.SCOPE,
        at,
        () ->
            spec(() -> {
              Runnable arms =
                  () -> {
                    at[0] = next();
                    read(intField("x"), intType());
                  };
              sections(untilEof(), arms);
            }));
  }

  @Test
  void aBranchStandsOnlyInAChoice() {
    int[] at = new int[1];
    fails(
        Kind.SCOPE,
        at,
        () ->
            spec(() -> {
              at[0] = next();
              when("a", "a", () -> {});
            }));
    fails(
        Kind.SCOPE,
        at,
        () ->
            spec(() -> {
              Runnable branches =
                  () -> {
                    at[0] = next();
                    check(lit(true), "between the branches");
                  };
              read(variantField("t"), choice(branches));
            }));
  }

  @Test
  void aSettingStandsAtTheTopLevel() {
    int[] at = new int[1];
    List<Runnable> settings =
        List.of(
            () -> format("x"),
            () -> comment("#"),
            () -> stop("EOF"),
            () -> ignoreBlankLines(),
            () -> separators(","),
            () -> param(intParam("k"), intType()),
            () -> instances(() -> {}));
    for (Runnable setting : settings) {
      BuildException failure =
          fails(Kind.SCOPE, () -> read(recordField("r"), block(() -> setting.run())));
      assertTrue(failure.reason().contains("top level"), failure.getMessage());
    }
    fails(
        Kind.SCOPE,
        at,
        () ->
            spec(() -> {
              Runnable inside =
                  () -> {
                    at[0] = next();
                    stop("EOF");
                  };
              read(recordField("r"), block(inside));
            }));
  }

  /** The builder that a failure left unfinished cannot be printed or built. */
  @Test
  void aFailureThatTheBodyCatchesStillFailsTheBuild() {
    Builder builder =
        builder(() -> assertThrows(BuildException.class, () -> when("a", "a", () -> {})));
    BuildException source = assertThrows(BuildException.class, builder::source);
    assertEquals(Kind.SCOPE, source.kind());
    assertSame(source, assertThrows(BuildException.class, builder::build));
  }

  // Provenance

  @Test
  void aLocalOfAnotherBuilderIsAProvenanceError() {
    int[] at = new int[1];
    AtomicReference<IntExpr> kept = new AtomicReference<>(lit(0));
    int defined = next();
    var _ = builder(() -> kept.set(let("half", lit(1))));
    BuildException failure =
        fails(
            Kind.PROVENANCE,
            at,
            () ->
                spec(() -> {
                  at[0] = next();
                  compute(intField("y"), kept.get().plus(1));
                }));
    assertEquals(defined, requireNonNull(failure.otherCallSite()).getLineNumber());
    assertTrue(failure.getMessage().contains("other call site: "), failure.getMessage());
  }

  @Test
  void aTypeOfAnotherBuilderIsAProvenanceError() {
    AtomicReference<Reader<ValueKind.Int>> kept = new AtomicReference<>(intType());
    var _ = builder(() -> kept.set(defineType("Row", array(3, intType()))));
    fails(Kind.PROVENANCE, () -> read(int1("r"), kept.get()));
  }

  // Printable

  @Test
  void namesAndNumbersWithoutASpellingAreRejectedWhereTheyAreWritten() {
    int[] at = new int[1];
    fails(
        Kind.PRINTABLE,
        at,
        () -> {
          at[0] = next();
          intField("not a name");
        });
    for (String path : List.of("", "_", "a b", "a..b", ".a", "a.", "9a", "a-b")) {
      assertPrintable(() -> intField(path));
    }
    assertPrintable(() -> lit(Double.NaN));
    assertPrintable(() -> lit(Double.POSITIVE_INFINITY));
    assertPrintable(() -> floatField("x").plus(Double.NEGATIVE_INFINITY));
    assertPrintable(() -> lit("\ud800"));
    assertPrintable(() -> oneOf("a", "\udc00"));
  }

  private static void assertPrintable(Executable body) {
    BuildException failure = assertThrows(BuildException.class, body);
    assertEquals(Kind.PRINTABLE, failure.kind(), failure.getMessage());
  }

  /** No text that a method takes for a name can add statements to the reader spec. */
  @Test
  void everyNameThatAMethodTakesMustBeAName() {
    List<Consumer<String>> uses =
        List.of(
            text -> check(lit(0).le(name(text)), "x"),
            text -> check(lit(0).le(library(text, "max_int")), "x"),
            text -> check(lit(0).le(library("Gecode", text)), "x"),
            text -> let(text, lit(1)),
            text -> param(intParam(text), intType()),
            text -> defineType(text, intType()),
            text -> read(int1("r"), array(lit(2), text, i -> range(0, i))),
            text -> compute(boolField("b"), over(int1("xs")).named(text).all(x -> x.gt(0))),
            text -> check(recordField("shape").is(text), "x"),
            text -> check(recordField("shape").member(text).ge(0), "x"),
            text -> read(variantField("v"), choice(() -> when("a", text, () -> {}))),
            text -> read(intField(path(text)), intType()));
    for (Consumer<String> use : uses) {
      for (String text : List.of("0 \"m\"\nextra: int\ncheck true", "_", "a b", "")) {
        fails(Kind.PRINTABLE, () -> use.accept(text));
      }
    }
  }

  // References

  @Test
  void aShadowedNameIsAReferenceErrorNamingBothCallSites() {
    int[] at = new int[1];
    int[] inner = new int[1];
    var x = intField("x");
    BuildException failure =
        fails(
            Kind.REFERENCE,
            at,
            () ->
                spec(() -> {
                  read(x, intType());
                  Runnable body =
                      () -> {
                        inner[0] = next();
                        read(floatField("r.x"), floatType());
                        at[0] = next();
                        compute(intField("r.y"), x.plus(1));
                      };
                  read(recordField("r"), block(body));
                }));
    assertEquals(inner[0], requireNonNull(failure.otherCallSite()).getLineNumber());
  }

  @Test
  void anIndexOutsideItsArrayIsAReferenceError() {
    AtomicReference<IntExpr> kept = new AtomicReference<>(lit(0));
    fails(
        Kind.REFERENCE,
        () -> {
          read(
              int1("a"),
              array(
                  2,
                  i -> {
                    kept.set(i);
                    return intType();
                  }));
          compute(intField("y"), kept.get().plus(1));
        });
  }

  @Test
  void aFieldIsReadOnlyIntoTheRecordThatItsPathNames() {
    int[] at = new int[1];
    BuildException failure =
        fails(
            Kind.REFERENCE,
            at,
            () ->
                spec(() -> {
                  Runnable job =
                      () -> {
                        at[0] = next();
                        read(intField("m"), intType());
                      };
                  read(record1("jobs"), array(2, block(job)));
                }));
    assertTrue(failure.reason().contains("'m' is 'jobs.m'"), failure.reason());
    fails(Kind.REFERENCE, () -> read(intField("a.b"), intType()));
  }

  @Test
  void aSelectionStaysBelowItsRecord() {
    var jobs = record1("jobs");
    fails(Kind.REFERENCE, () -> check(jobs.at(0).get(intField("n")).gt(0), "elsewhere"));
    fails(Kind.REFERENCE, () -> check(jobs.at(0).get(jobs).at(0).is("a"), "itself"));
  }

  // Handles

  @Test
  void aHandleThatIsAbsentForSomeReadsIsAPresenceError() {
    int[] at = new int[1];
    BuildException failure =
        fails(
            Kind.PRESENCE,
            at,
            () ->
                spec(() -> {
                  Runnable shapes =
                      () -> {
                        at[0] = next();
                        whenLine("circle", "circle", () -> read(intField("shape.r"), intType()));
                        otherwise("other", () -> read(stringField("shape.t"), line(raw())));
                      };
                  read(variantField("shape"), choice(shapes));
                }));
    assertTrue(failure.reason().contains("shape.r"), failure.reason());
    fails(
        Kind.PRESENCE,
        () -> sections(untilEof(), () -> arm(intField("o"), "O", optional(), intType())));
  }

  @Test
  void aComputedCopyOfAnOptionalFieldIsOptionalToo() {
    var o = optional(intField("o"));
    fails(
        Kind.PRESENCE,
        () -> {
          sections(untilEof(), () -> arm(o, "O", optional(), intType()));
          compute(intField("later"), o);
        });
  }

  @Test
  void aHandleOfAnotherDepthIsAHandleError() {
    int[] at = new int[1];
    fails(
        Kind.HANDLE,
        at,
        () ->
            spec(() -> {
              at[0] = next();
              read(intField("xs"), array(2, intType()));
            }));
    fails(
        Kind.HANDLE,
        () -> {
          read(record1("xs"), array(2, block(() -> read(int1("xs.x"), intType()))));
          compute(intField("copy"), int1("xs.x"));
        });
  }

  @Test
  void aRecordHandleDoesNotNameAVariant() {
    fails(Kind.HANDLE, () -> read(recordField("t"), choice(() -> when("a", "a", () -> {}))));
    fails(Kind.HANDLE, () -> read(variantField("t"), block(() -> {})));
  }

  /** The other arm has the depth that the handle claims. */
  @Test
  void aHandleMustFitTheArmThatItWasReadIn() {
    int[] at = new int[1];
    fails(
        Kind.HANDLE,
        at,
        () ->
            spec(() -> {
              Runnable second =
                  () -> {
                    at[0] = next();
                    read(intField("t.y"), array(2, intType()));
                  };
              Runnable arms =
                  () -> {
                    when("a", "a", () -> read(intField("t.y"), intType()));
                    when("b", "b", second);
                  };
              read(variantField("t"), choice(arms));
            }));
  }

  @Test
  void aCheckThatRulesAnArmOutMakesItsFieldsRequired() {
    var shape = variantField("shape");
    var r = intField("shape.r");
    var built =
        spec(() -> {
          Runnable shapes =
              () -> {
                whenLine("circle", "circle", () -> read(r, intType()));
                otherwise("other", () -> read(optional(stringField("shape.t")), line(raw())));
              };
          read(shape, choice(shapes));
          check(shape.is("circle"), "a circle");
        });
    assertEquals(2, built.read("circle\n2\n").get(r));
  }

  // Language

  @Test
  void aTextThatTheLanguageRejectsIsALanguageErrorWithItsLine() {
    int[] at = new int[1];
    BuildException failure =
        fails(
            Kind.LANGUAGE,
            at,
            () ->
                spec(() -> {
                  read(intField("x"), intType());
                  at[0] = next();
                  read(intField("x"), atLeast(0));
                }));
    var error = requireNonNull(failure.failure());
    assertSame(error, failure.getCause());
    assertEquals(2, requireNonNull(error.error().specSpan()).line());
    assertEquals("x: 0..", failure.emittedLine());
    assertEquals("x: int\nx: 0..\n", failure.text());
    assertTrue(
        failure
            .getMessage()
            .startsWith(error.code().text() + ": " + error.error().message() + "\n     2 | x: 0.."),
        failure.getMessage());
  }

  @Test
  void theLanguageDecidesWhatTheBuilderLeavesOpen() {
    BuildException unknown =
        fails(Kind.LANGUAGE, () -> compute(intField("y"), intField("nowhere")));
    assertEquals(ErrorCode.E_SOURCE_NAME, requireNonNull(unknown.failure()).code());
    BuildException reserved = fails(Kind.LANGUAGE, () -> compute(intField("if"), lit(1)));
    assertEquals("if = 1", reserved.emittedLine());
    for (String word : List.of("optional", "many", "required")) {
      BuildException arm =
          fails(
              Kind.LANGUAGE, () -> sections(untilEof(), () -> arm(intField(word), "X", intType())));
      assertEquals(ErrorCode.E_SOURCE_SYNTAX, requireNonNull(arm.failure()).code());
      assertEquals(word + ": \"X\" int", requireNonNull(arm.emittedLine()).strip());
    }
    BuildException mixed =
        fails(Kind.LANGUAGE, () -> check(lit(1).dynamic().eq(lit("a")), "an int is no string"));
    assertEquals(ErrorCode.E_SOURCE_TYPE, requireNonNull(mixed.failure()).code());
  }
}
