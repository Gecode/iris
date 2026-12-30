package dev.gecode.iris.build;

import static dev.gecode.iris.build.ChecksTest.next;
import static dev.gecode.iris.build.Iris.*;
import static java.util.Objects.requireNonNull;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import dev.gecode.iris.Catalog;
import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Spec;
import dev.gecode.iris.build.BuildException.Kind;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * Errors point at the host code: every statement records the line that called it, and an error of a
 * built reader spec has that line beside its span in the printed text. The builder's own checks are
 * in {@link ChecksTest}.
 */
class CallSitesTest {
  private static final String FILE = "CallSitesTest.java";

  private static void assertHere(StackTraceElement site, int line) {
    assertEquals(FILE + ":" + line, site.getFileName() + ":" + site.getLineNumber());
  }

  private static void assertHere(IrisException failure, int line) {
    assertHere(failure.callSite().orElseThrow(() -> new AssertionError(failure)), line);
  }

  private static IrisException readFails(Spec spec, String input) {
    return assertThrows(IrisException.class, () -> spec.read(input, "input.txt"));
  }

  @Test
  void aFailedCheckNamesTheCheckInItsNestedBlock() {
    int[] at = new int[1];
    var n = intField("n");
    var m = int1("jobs.m");
    var machine = int2("jobs.steps.machine");
    Runnable step =
        () -> {
          read(machine, atLeast(0).below(m));
          read(int2("jobs.steps.duration"), atLeast(0));
        };
    Runnable job =
        () -> {
          read(m, atLeast(0));
          read(record2("jobs.steps"), array(m, block(step)));
          at[0] = next();
          check(distinct(machine), "machine used twice");
        };
    Spec spec =
        spec(() -> {
          read(n, atLeast(1));
          read(record1("jobs"), array(n, line(block(job))));
        });
    IrisException failure = readFails(spec, "1\n2 0 4 0 3\n");
    assertEquals(ErrorCode.E_CHECK_FAILED, failure.code());
    assertHere(failure, at[0]);
    assertTrue(
        requireNonNull(failure.getMessage())
            .endsWith("\ncall site: " + failure.callSite().orElseThrow()),
        failure.getMessage());
  }

  @Test
  void aMissingInputNamesTheStatementThatRead() {
    int[] at = new int[1];
    var n = intField("n");
    Spec spec =
        spec(() -> {
          read(n, intType());
          at[0] = next();
          read(int1("xs"), array(n, intType()));
        });
    IrisException failure = readFails(spec, "3 1 2");
    assertEquals(ErrorCode.E_INPUT_MISSING, failure.code());
    assertHere(failure, at[0]);
  }

  /** A reader made on one line and read on another belongs to the statement that reads it. */
  @Test
  void aReaderKeptInAVariableBelongsToItsStatement() {
    int[] at = new int[1];
    Reader<ValueKind.Int> positive = array(2, atLeast(1));
    Spec spec =
        spec(() -> {
          at[0] = next();
          read(int1("xs"), positive);
        });
    assertHere(readFails(spec, "1 0"), at[0]);
  }

  @Test
  void aCatalogRejectionAndAWholeFileFailureNameTheirStatements() {
    int[] at = new int[1];
    var n = intField("n");
    Spec spec =
        spec(() ->
            instances(() -> {
              read(n, intType());
              at[0] = next();
              check(n.gt(0), "not positive");
            }));
    IrisException all = assertThrows(IrisException.class, () -> spec.readAll("0 1", "input.txt"));
    assertHere(all, at[0]);
    Catalog catalog = spec.catalog("1 0", "input.txt");
    assertNull(catalog.get(0).rejection());
    IrisError rejection = requireNonNull(catalog.get(1).rejection());
    assertHere(requireNonNull(rejection.callSite()), at[0]);
    int read = next();
    Spec one = spec(() -> read(n, intType()));
    assertHere(assertThrows(IrisException.class, () -> one.readAll("word", "input.txt")), read);
  }

  @Test
  void aFailureWithoutAStatementHasNoCallSite() {
    Spec spec = spec(() -> read(intField("n"), intType()));
    IrisException failure = readFails(spec, "1 2");
    assertEquals(ErrorCode.E_TRAILING_INPUT, failure.code());
    assertTrue(failure.callSite().isEmpty());
    assertFalse(requireNonNull(failure.getMessage()).contains("call site"));
  }

  @Test
  void callSitesFollowStatementsAfterTextOfSeveralBytesPerCharacter() {
    int[] at = new int[1];
    Spec spec =
        spec(() -> {
          check(lit(true), "naïve ünïcode, 日本語 and 🙂");
          at[0] = next();
          read(intField("x"), atLeast(1));
        });
    assertHere(readFails(spec, "0"), at[0]);
  }

  /** The same text, parsed and built, differs only in the call site. */
  @Test
  void aSpecParsedFromTextHasNoCallSites() {
    var n = intField("n");
    Builder builder =
        builder(() -> {
          read(n, intType());
          check(n.gt(0), "not positive");
        });
    IrisException built = readFails(builder.build(), "0");
    IrisException parsed = readFails(Spec.parse(builder.source(), "builder"), "0");
    assertTrue(parsed.callSite().isEmpty());
    assertNull(parsed.error().callSite());
    assertEquals(built.callSite().orElseThrow(), built.error().callSite());
    // The canonical document has no call site.
    assertEquals(parsed.error().toJson(), built.error().toJson());
    assertEquals(builder.source(), builder.build().source());
    assertEquals(
        parsed.getMessage() + "\ncall site: " + built.callSite().orElseThrow(), built.getMessage());
  }

  @Test
  void aCallSiteSurvivesSerialization() throws IOException, ClassNotFoundException {
    IrisException failure = readFails(spec(() -> read(intField("n"), intType())), "word");
    var bytes = new ByteArrayOutputStream();
    try (var out = new ObjectOutputStream(bytes)) {
      out.writeObject(failure);
    }
    try (var in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
      IrisException copy = assertInstanceOf(IrisException.class, in.readObject());
      assertEquals(failure.callSite(), copy.callSite());
      assertEquals(failure.getMessage(), copy.getMessage());
    }
  }

  /** A helper's statements name the helper's own lines, as for any other method. */
  @Test
  void aHelperRecordsItsOwnLine() {
    int[] at = new int[1];
    IrisException failure = readFails(spec(() -> readX(at)), "word");
    assertHere(failure, at[0]);
    assertEquals("readX", failure.callSite().orElseThrow().getMethodName());
  }

  private static void readX(int[] at) {
    at[0] = next();
    read(intField("x"), intType());
  }

  /** A layer marked {@link TrackCaller}, and the classes that it encloses, are skipped. */
  @Test
  void aTrackedLayerNamesItsCallersLine() {
    int[] at = new int[1];
    Spec spec =
        spec(() -> {
          at[0] = next();
          Layer.Inner.positive("x");
        });
    assertHere(readFails(spec, "0"), at[0]);
    BuildException failure =
        assertThrows(
            BuildException.class,
            () ->
                spec(() -> {
                  at[0] = next();
                  Layer.positive("a.b");
                }));
    assertEquals(Kind.REFERENCE, failure.kind());
    assertHere(requireNonNull(failure.callSite()), at[0]);
  }

  @TrackCaller
  private static final class Layer {
    static void positive(String path) {
      read(intField(path), atLeast(1));
    }

    private static final class Inner {
      static void positive(String path) {
        Layer.positive(path);
      }
    }
  }

  // The call site of each statement

  /** The text that statements start with and the lines of their calls, in the order of the text. */
  private static final class Expected {
    private final List<String> starts = new ArrayList<>();
    private final List<Integer> lines = new ArrayList<>();

    /** Expects the statement on the caller's next line to start with {@code start}. */
    void next(String start) {
      starts.add(start);
      lines.add(
          StackWalker.getInstance()
                  .walk(frames -> frames.skip(1).findFirst().orElseThrow())
                  .getLineNumber()
              + 1);
    }

    /** Checks the call site that the printer gives the line of each expected statement. */
    void check(Builder builder) {
      builder.build();
      Printer.Printed printed = builder.printed();
      String text = printed.text();
      int cursor = 0;
      for (int k = 0; k < starts.size(); k++) {
        String start = starts.get(k);
        int offset = text.indexOf(start, cursor);
        assertTrue(offset >= 0, "no `" + start + "` after offset " + cursor + " of:\n" + text);
        int line = (int) text.substring(0, offset).chars().filter(c -> c == '\n').count() + 1;
        StackTraceElement site = requireNonNull(printed.sites().at(line), text);
        assertEquals(start + " at " + lines.get(k), start + " at " + site.getLineNumber(), text);
        assertEquals(FILE, site.getFileName());
        cursor = offset + start.length();
      }
    }
  }

  @Test
  void everyStatementRecordsItsCall() {
    var e = new Expected();
    var n = intField("n");
    Runnable row =
        () -> {
          e.next("id: int");
          read(int1("rows.id"), intType());
        };
    Runnable branches =
        () -> {
          e.next("line \"a\" => a");
          whenLine(
              "a",
              "a",
              () -> {
                e.next("y: int");
                read(optional(intField("t.y")), intType());
              });
          e.next("otherwise => b");
          otherwise("b", () -> lineOf("*"));
        };
    Runnable arms =
        () -> {
          e.next("name: \"NAME\"");
          arm(stringField("name"), "NAME", word());
          e.next("_: \"SKIP\"");
          discardArm("SKIP", rest());
          e.next("optional box: \"BOX\"");
          arm(
              optional(recordField("box")),
              "BOX",
              optional(),
              block(() -> {
                e.next("w: int");
                read(optional(intField("box.w")), intType());
              }));
        };
    Runnable body =
        () -> {
          e.next("format \"x\"");
          format("x");
          e.next("comment");
          comment("#");
          e.next("stop");
          stop("END");
          e.next("ignore blank lines");
          ignoreBlankLines();
          e.next("separators");
          separators(",");
          e.next("param p");
          param(intParam("p"), intType().withDefault(1));
          e.next("type T");
          Scalar<ValueKind.Int> type = defineType("T", atLeast(0));
          e.next("n: T");
          read(n, type);
          e.next("_: int");
          discard(intType());
          e.next("m = n");
          compute(intField("m"), n);
          e.next("let v");
          let("v", n.plus(1));
          e.next("check n");
          check(n.gt(0), "positive");
          e.next("check n");
          checkAt(n.gt(1), n, "above one");
          e.next("expect");
          expect("rows");
          e.next("rows: keyed");
          read(record1("rows"), keyed(n, int1("rows.id"), 1, row));
          e.next("skip blank lines");
          skipBlankLines();
          e.next("line \"x\"");
          readLine("x");
          e.next("line {");
          readLine(() -> {
            e.next("z: int");
            read(intField("z"), intType());
          });
          e.next("line of");
          lineOf("=");
          e.next("t: choice");
          read(variantField("t"), choice(branches));
          e.next("sections");
          sections(untilEof(), arms);
        };
    e.check(builder(body));
  }

  @Test
  void anInstanceRecordsItsCall() {
    var e = new Expected();
    e.check(
        builder(() -> {
          e.next("instances key id");
          instances(
              key(stringField("id")),
              () -> {
                e.next("id: word");
                read(stringField("id"), word());
              });
        }));
  }
}
