package dev.gecode.iris;

import static java.util.Objects.requireNonNull;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CancellationException;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.atomic.AtomicBoolean;
import org.junit.jupiter.api.Test;

/**
 * Selection and reads of files with several instances: what the conformance cases, which see one
 * operation and its document, do not show.
 */
class InstancesTest {
  private static final Spec KEYED =
      Spec.parse(
          """
          kind: word
          instances key name {
            name: word
            xs: line [] int
            check min(xs) > 0 "positive"
          }
          """);

  private static final String INPUT = "small\na\n1 2\nb\n0\na\n3\nc\n4\n";

  private static IrisError error(Runnable read) {
    return assertThrows(IrisException.class, read::run).error();
  }

  private static void assertCallerError(ErrorCode code, Runnable read) {
    IrisError error = error(read);
    assertEquals(code, error.code());
    assertEquals(ErrorClass.CALLER, error.errorClass());
    assertNull(error.specSpan());
    assertNull(error.inputSpan());
    assertNull(error.path());
    assertNull(error.instance());
    assertEquals(List.of(), error.context());
  }

  @Test
  void aSelectorFitsExactlyOneInstance() {
    assertEquals("c", KEYED.read(INPUT, Selector.key("c")).root().getString("name"));
    assertEquals("small", KEYED.read(INPUT, Selector.key("c")).root().getString("kind"));
    assertEquals(3, KEYED.read(INPUT, Selector.index(2)).root().getArray("xs").getLong(0));
    assertCallerError(ErrorCode.E_CALL_SELECTION, () -> KEYED.read(INPUT));
    assertCallerError(ErrorCode.E_CALL_SELECTION, () -> KEYED.read(INPUT, Selector.key("a")));
    assertCallerError(ErrorCode.E_CALL_SELECTION, () -> KEYED.read(INPUT, Selector.key("d")));
    assertCallerError(ErrorCode.E_CALL_SELECTION, () -> KEYED.read(INPUT, Selector.index(4)));
    assertCallerError(ErrorCode.E_CALL_SELECTION, () -> KEYED.read("small"));
    assertEquals("positive", error(() -> KEYED.read(INPUT, Selector.key("b"))).message());
    assertEquals("positive", error(() -> KEYED.read("small b\n0")).message());
  }

  @Test
  void aDuplicateKeyIsAmbiguousEvenIfOneInstanceIsRejected() {
    String input = "s\na\n0\na\n1\n";
    assertCallerError(ErrorCode.E_CALL_SELECTION, () -> KEYED.read(input, Selector.key("a")));
    assertCallerError(
        ErrorCode.E_CALL_SELECTION, () -> KEYED.read("s\na\n1\na\n0\n", Selector.key("a")));
    assertEquals(1, KEYED.read(input, Selector.index(1)).root().getArray("xs").getLong(0));
  }

  @Test
  void aSelectorWithoutAMatchingKeyFailsBeforeTheInput() {
    Spec unkeyed = Spec.parse("instances { n: int }\n");
    Spec single = Spec.parse("n: int\n");
    String malformed = "x";
    assertCallerError(ErrorCode.E_CALL_SELECTOR, () -> KEYED.read("s a x", Selector.key(1)));
    assertCallerError(ErrorCode.E_CALL_SELECTOR, () -> unkeyed.read(malformed, Selector.key(1)));
    assertCallerError(ErrorCode.E_CALL_SELECTOR, () -> single.read(malformed, Selector.key("1")));
    assertEquals(
        ErrorCode.E_INPUT_TOKEN, error(() -> single.read(malformed, Selector.index(0))).code());
  }

  @Test
  void theKeySchemaTellsWhichSelectorsFit() {
    assertEquals(Schema.StringSchema.INSTANCE, KEYED.keySchema());
    assertNull(Spec.parse("instances { n: int }\n").keySchema());
    assertNull(Spec.parse("n: int\n").keySchema());
    Spec tenths = Spec.parse("instances key n { n: decimal places 1 }\n");
    assertEquals("{\"type\":\"int\",\"places\":1}", requireNonNull(tenths.keySchema()).toJson());
    assertEquals(366, tenths.read("36.60 1", Selector.key(366)).root().getLong("n"));
    Spec optional =
        Spec.parse(
            """
            instances key n {
              sections until "D" { optional n: "N" int }
            }
            """);
    assertEquals(new Schema.OptionalSchema(Schema.IntSchema.INSTANCE), optional.keySchema());
    assertCallerError(ErrorCode.E_CALL_SELECTION, () -> optional.read("D\n", Selector.key(0)));
  }

  @Test
  void aSpecWithoutInstancesHasOneAtIndexZero() {
    Spec spec = Spec.parse("n: int\ncheck n > 0 \"positive\"\n");
    assertEquals(3, spec.read("3", Selector.index(0)).root().getLong("n"));
    assertCallerError(ErrorCode.E_CALL_SELECTION, () -> spec.read("3", Selector.index(1)));
    assertEquals(1, spec.readAll("3").size());
    IrisError failed = error(() -> spec.read("0", Selector.index(1)));
    assertEquals("positive", failed.message());
    assertNull(failed.instance());
  }

  /** A rejection never hides that the rest of the file is wrong. */
  @Test
  void aTruncatedFileComesBeforeARejection() {
    String truncated = "s\na\n1\nb\n0\nc";
    for (Selector selector : List.of(Selector.index(0), Selector.key("b"), Selector.key("z"))) {
      IrisError error = error(() -> KEYED.read(truncated, selector));
      assertEquals(ErrorCode.E_INPUT_MISSING, error.code());
      assertEquals(2L, error.instance());
    }
    assertEquals(ErrorCode.E_INPUT_MISSING, error(() -> KEYED.readAll(truncated)).code());
    assertEquals(ErrorCode.E_INPUT_MISSING, error(() -> KEYED.catalog(truncated)).code());
  }

  /** After its first failed check an instance reads on, but its later checks do not run. */
  @Test
  void aRejectedInstanceStillReadsAndComputes() {
    Spec spec =
        Spec.parse(
            """
            instances {
              n: int
              check n > 0 "positive"
              xs: [2] { x: int, check x > n "larger" }
              q = 6 / n
            }
            """);
    Catalog catalog = spec.catalog("-1 0 0  1 0 0  2 3 4");
    assertEquals("positive", requireNonNull(catalog.get(0).rejection()).message());
    IrisError larger = requireNonNull(catalog.get(1).rejection());
    assertEquals("larger", larger.message());
    assertEquals("xs[0].x", PathElement.text(requireNonNull(larger.path())));
    assertNull(catalog.get(2).rejection());
    assertEquals(ErrorCode.E_EVAL_DIVISION, error(() -> spec.catalog("0 1 1")).code());
  }

  /** The rest of a rejected instance cannot rely on the check that failed. */
  @Test
  void aRejectionLeavesTheFieldsOfAnotherArmAbsent() {
    Spec spec =
        Spec.parse(
            """
            instances {
              v: choice {
                line "CAP {limit:int}" => cap {}
                line "FREE" => free {}
              }
              check v is cap "a capacity"
              check v.limit > 0 "positive"
              limit = v.limit
            }
            """);
    Catalog catalog = spec.catalog("CAP 3\nFREE\nCAP 0\n");
    assertNull(catalog.get(0).rejection());
    assertEquals("a capacity", requireNonNull(catalog.get(1).rejection()).message());
    assertEquals("positive", requireNonNull(catalog.get(2).rejection()).message());
    Data first = spec.read("CAP 3\nFREE\n", Selector.index(0));
    assertEquals(3, first.root().getLong("limit"));
    assertEquals("cap", first.root().getVariant("v").tag());
  }

  @Test
  void anInstanceNeedsInputOnlyWithoutACount() {
    Spec counted = Spec.parse("instances 3 { n = 1 }\n");
    assertEquals(3, counted.readAll("").size());
    Spec open = Spec.parse("n: int\ninstances { xs: [n] int }\n");
    assertEquals(0, open.readAll("0\n").size());
    IrisError stuck = error(() -> open.readAll("0 1\n"));
    assertEquals(ErrorCode.E_NO_PROGRESS, stuck.code());
    assertEquals(0L, stuck.instance());
  }

  @Test
  void eachInstanceStaysValidByItself() {
    Instances all = KEYED.readAll("s\na\n1 2\nb\n3\n");
    assertEquals(KEYED.schema(), all.schema());
    assertEquals(2, all.asList().size());
    List<String> names = new ArrayList<>();
    all.forEach(data -> names.add(data.root().getString("name")));
    assertEquals(List.of("a", "b"), names);
    assertEquals("s", all.get(1).root().getString("kind"));
    assertEquals(KEYED.read("s\nb\n3\n").toJson(), all.get(1).toJson());
    assertTrue(
        all.toJson()
            .endsWith(
                "\"data\":[{\"kind\":\"s\",\"name\":\"a\",\"xs\":[1,2]},"
                    + "{\"kind\":\"s\",\"name\":\"b\",\"xs\":[3]}]}\n"),
        all.toJson());
    assertThrows(IndexOutOfBoundsException.class, () -> all.get(2));
    assertThrows(UnsupportedOperationException.class, () -> all.asList().removeFirst());
  }

  @Test
  void bigIntegersAndStringsOfOtherInstancesStayApart() {
    Spec spec = Spec.parse("top: bigint\ninstances { b: bigint, w: word, s = b + top }\n");
    String big = "9".repeat(30);
    Instances all = spec.readAll(big + " " + big + " x 1 y -" + big + " z");
    assertEquals("1" + "0".repeat(30), all.get(1).root().getBigInteger("s").toString());
    assertEquals("0", all.get(2).root().getBigInteger("s").toString());
    assertEquals("x", all.get(0).root().getString("w"));
    Data last = spec.read(big + " " + big + " x 1 y -" + big + " z", Selector.index(2));
    assertEquals(all.get(2).toJson(), last.toJson());
  }

  /** Instances that read nothing have no end but the interruption of the caller. */
  @Test
  void anInterruptedCallerStopsTheSelection() throws InterruptedException {
    Spec spec = Spec.parse("n: 0..\ninstances n { x = 1 }\n");
    List<Throwable> thrown = new ArrayList<>();
    AtomicBoolean interrupted = new AtomicBoolean();
    Thread caller =
        new Thread(() -> {
          try {
            spec.read("9223372036854775807", Selector.index(5));
          } catch (CancellationException e) {
            thrown.add(e);
            interrupted.set(Thread.currentThread().isInterrupted());
          }
        });
    caller.start();
    Thread.sleep(50);
    assertTrue(caller.isAlive());
    caller.interrupt();
    caller.join(10_000);
    assertFalse(caller.isAlive());
    assertEquals(1, thrown.size());
    assertTrue(interrupted.get(), "the read cleared the interrupt status");
    assertEquals(1, spec.read("1").root().getLong("x"));
  }

  @Test
  void threadsShareASpec() throws InterruptedException, ExecutionException {
    try (var threads = Executors.newFixedThreadPool(4)) {
      List<Future<Boolean>> results = new ArrayList<>();
      for (int k = 0; k < 40; k++) {
        String name = "n" + k;
        String input = "s\nx\n1\n" + name + "\n1 " + (k + 1) + "\ny\n0\n";
        results.add(
            threads.submit(() -> {
              Data data = KEYED.read(input, Selector.key(name));
              IrisError rejection = KEYED.catalog(input).get(2).rejection();
              return data.root().getString("name").equals(name) && rejection != null;
            }));
      }
      for (Future<Boolean> result : results) {
        assertTrue(result.get());
      }
    }
  }
}
