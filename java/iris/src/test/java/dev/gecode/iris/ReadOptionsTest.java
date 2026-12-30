package dev.gecode.iris;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.OptionalLong;
import java.util.concurrent.CompletableFuture;
import java.util.function.Consumer;
import java.util.stream.IntStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;
import org.junit.jupiter.params.provider.ValueSource;

/** The parameters of an operation and the most work it may do. */
class ReadOptionsTest {
  private static final Spec LIMITED =
      Spec.parse(
          """
          param low: int
          param high: low.. = low + 2
          param mode: one of "fast" | "safe" = "safe"
          x: low..high
          y = mode
          """,
          "s");

  private static ReadOptions params(String... namesAndValues) {
    Params params = Params.of();
    for (int k = 0; k < namesAndValues.length; k += 2) {
      params = params.with(namesAndValues[k], namesAndValues[k + 1]);
    }
    return ReadOptions.of().withParams(params);
  }

  private static IrisError refusal(Spec spec, String... namesAndValues) {
    // Bytes that are not UTF-8, which only a read that starts would report.
    byte[] input = {(byte) 0xff};
    IrisError error =
        assertThrows(IrisException.class, () -> spec.read(input, "in", params(namesAndValues)))
            .error();
    assertNull(error.inputSpan());
    return error;
  }

  private static ResourceStopException stop(Runnable work) {
    return assertThrows(ResourceStopException.class, work::run);
  }

  @Test
  void aDefaultSeesEarlierParameters() {
    byte[] input = "7\n".getBytes(UTF_8);
    Value.RecordValue root = LIMITED.read(input, "in", params("low", "0005")).root();
    assertEquals(List.of("x", "y"), List.copyOf(root.names()));
    assertEquals("safe", root.getString("y"));
    var failure =
        assertThrows(
            IrisException.class,
            () -> LIMITED.read(input, "in", params("mode", "fast", "low", "1", "high", "6")));
    assertEquals(ErrorCode.E_INPUT_BOUNDS, failure.code());
  }

  @Test
  void refusesArgumentsInTheirOrder() {
    IrisError unknown = refusal(LIMITED, "z", "1", "a", "2", "low", "x");
    assertEquals(ErrorCode.E_CALL_PARAMETER, unknown.code());
    assertTrue(unknown.message().contains("'z'"), unknown.message());
    assertNull(unknown.specSpan());
    IrisError missing = refusal(LIMITED, "mode", "slow");
    assertEquals(ErrorCode.E_CALL_PARAMETER, missing.code());
    assertEquals(new Span("s", 6, 9, 1, 7), missing.specSpan());
    assertNull(missing.path());
    IrisError bound = refusal(LIMITED, "low", "1", "high", "0");
    assertEquals(new Span("s", 21, 25, 2, 7), bound.specSpan());
    IrisError word = refusal(LIMITED, "low", "1", "mode", "slow");
    assertEquals(ErrorCode.E_CALL_PARAMETER, word.code());
  }

  @ParameterizedTest
  @CsvSource({
    "int, ''",
    "int, ' 1'",
    "int, '1 '",
    "int, 1.0",
    "int, 9223372036854775808",
    "bigint, 1n",
    "float, inf",
    "float, 1e999",
    "word, 'a b'",
    "word, ''",
    "word, 'a\tb'",
    "word, 'a\nb'",
  })
  void anArgumentIsOneCompleteToken(String reader, String value) {
    Spec spec = Spec.parse("param p: " + reader + "\nx = p\n");
    assertEquals(ErrorCode.E_CALL_PARAMETER, refusal(spec, "p", value).code());
  }

  @Test
  void anArgumentConvertsAsATokenOfTheInput() {
    Spec spec =
        Spec.parse(
            """
            param i: int, param b: bigint, param f: float, param w: word
            x = i
            y = b
            z = f
            v = w
            """);
    String big = "123456789012345678901234567890";
    ReadOptions options = params("w", "å😀", "f", "1e2", "b", "-000" + big, "i", "-07");
    String document = spec.read(new byte[0], "in", options).toJson();
    assertTrue(
        document.endsWith(
            "\"data\":{\"x\":-7,\"y\":\"-" + big + "\",\"z\":100.0,\"v\":\"å😀\"}}\n"),
        document);
  }

  @Test
  void aDefaultIsEvaluatedOnlyWhenItIsNeeded() {
    Spec spec = Spec.parse("param d: int = 0\nparam n: 0.. = 6 / d\nxs: [n] int\n");
    IrisError division = refusal(spec);
    assertEquals(ErrorCode.E_EVAL_DIVISION, division.code());
    assertEquals(List.of(new PathElement.Name("n")), division.path());
    assertEquals(
        1, spec.read(new byte[] {'8'}, "in", params("n", "1")).root().getArray("xs").size());
  }

  /** The unknown arguments come before the selector, and that before the values. */
  @Test
  void theSelectorComesBetweenTheNamesAndTheValues() {
    Spec spec = Spec.parse("param n: int\ninstances { x: int }\n");
    Selector key = Selector.key(1);
    byte[] input = {(byte) 0xff};
    for (var expected :
        List.of(
            new Object[] {"a", ErrorCode.E_CALL_PARAMETER},
            new Object[] {"n", ErrorCode.E_CALL_SELECTOR})) {
      var failure =
          assertThrows(
              IrisException.class,
              () -> spec.read(input, "in", key, params((String) expected[0], "x")));
      assertEquals(expected[1], failure.code());
    }
  }

  @Test
  void theArgumentsAreCheckedBeforeTheFileIsOpened(@TempDir Path directory) throws IOException {
    Path missing = directory.resolve("missing");
    ReadOptions given = params("low", "1");
    List<Consumer<ReadOptions>> operations =
        List.of(
            options -> LIMITED.read(missing, options),
            options -> LIMITED.read(missing, Selector.index(0), options),
            options -> LIMITED.readAll(missing, options),
            options -> LIMITED.catalog(missing, options));
    for (Consumer<ReadOptions> operation : operations) {
      var failure = assertThrows(IrisException.class, () -> operation.accept(ReadOptions.of()));
      assertEquals(ErrorCode.E_CALL_PARAMETER, failure.code());
      assertThrows(UncheckedIOException.class, () -> operation.accept(given));
    }
    Path present = Files.writeString(directory.resolve("present"), "2\n");
    assertEquals(2, LIMITED.read(present, given).root().getLong("x"));
    assertEquals(1, LIMITED.readAll(present, given).size());
    assertEquals(1, LIMITED.catalog(present, given).size());
  }

  @Test
  void optionsKeepWhatTheyAreGiven() {
    ReadOptions options = params("a", "1").withMaxWork(0);
    assertEquals(OptionalLong.of(0), options.maxWork());
    assertEquals("1", options.withMaxWork(5).params().values().get("a"));
    assertEquals(OptionalLong.empty(), ReadOptions.of().maxWork());
    assertThrows(IllegalArgumentException.class, () -> options.withMaxWork(-1));
  }

  /** Inputs of a few bytes whose instances or elements read nothing. */
  @ParameterizedTest
  @ValueSource(
      strings = {
        "n: int\nxs: [n] { a = 1 }\n",
        "n: int\ninstances n { a = 1 }\n",
        "n: int\ninstances n { a = 1\ncheck a == 2 \"never\" }\n",
        "n: int\ninstances n key k { k = 1 }\n",
      })
  void aHugeCountOfNothingStops(String source) {
    Spec spec = Spec.parse(source);
    byte[] input = "9000000000000000000\n".getBytes(UTF_8);
    ReadOptions options = ReadOptions.of().withMaxWork(100_000);
    stop(() -> spec.read(input, "in", options));
    stop(() -> spec.read(input, "in", Selector.index(3), options));
    stop(() -> spec.readAll(input, "in", options));
    stop(() -> spec.catalog(input, "in", options));
  }

  /** Every operation fits in the work that reads the file, less a rendering of its result. */
  @Test
  void theWorkCoversTheWholeOperation() {
    Spec spec = Spec.parse("comment \"#\"\ninstances { n: int, xs: [n] int }\n");
    byte[] input = ("# " + "c".repeat(5000) + "\n" + "3 1 2 3\n".repeat(200)).getBytes(UTF_8);
    ReadOptions few = ReadOptions.of().withMaxWork(input.length - 1);
    stop(() -> spec.catalog(input, "in", few));
    long selected = least(units -> spec.read(input, "in", Selector.index(0), max(units)));
    long all = least(units -> spec.readAll(input, "in", max(units)));
    // The instances after the selected one count, although nothing of them is kept.
    assertTrue(selected > input.length + 200 * 4, "selected " + selected);
    assertTrue(all >= selected, all + " for all, " + selected + " for one");
  }

  @Test
  void aRenderingGoesOnFromTheWorkLeft() {
    Spec spec = Spec.parse("n: int\nxs: [n] int\n");
    byte[] input = ("500 " + "7 ".repeat(500)).getBytes(UTF_8);
    long read = least(units -> spec.read(input, "in", max(units)));
    Data data = spec.read(input, "in", max(read));
    stop(data::toJson);
    stop(data::toDzn);
    Data more = spec.read(input, "in", max(read + 2000));
    // Each rendering starts from the same work, so the second is no different from the first.
    assertEquals(more.toJson(), more.toJson());
    assertEquals(more.toDzn(), spec.read(input).toDzn());
    Instances instances = spec.readAll(input, "in", max(read + 100));
    stop(instances::toJson);
    // Printing a value for a person has no limit.
    assertTrue(data.root().toString().startsWith("{\"n\":500,"));
    assertEquals(data.root().toString(), data.toString());
  }

  @Test
  void aStopLeavesTheSpecToOtherThreads() {
    Spec spec = Spec.parse("param k: int\nn: int\nxs: [n] { a = k }\n");
    byte[] huge = "4000000000000000000\n".getBytes(UTF_8);
    byte[] small = "3\n".getBytes(UTF_8);
    List<CompletableFuture<Void>> reads =
        IntStream.range(0, 32)
            .mapToObj(k ->
                CompletableFuture.runAsync(
                    () -> {
                      ReadOptions options = params("k", Integer.toString(k)).withMaxWork(50_000);
                      if (k % 2 == 0) {
                        stop(() -> spec.read(huge, "in", options));
                      }
                      Data data = spec.read(small, "in", options);
                      assertEquals(k, data.root().getArray("xs").getRecord(2).getLong("a"));
                    },
                    task -> Thread.ofPlatform().start(task)))
            .toList();
    CompletableFuture.allOf(reads.toArray(CompletableFuture[]::new)).join();
  }

  private static ReadOptions max(long units) {
    return ReadOptions.of().withMaxWork(units);
  }

  /** Returns the fewest units with which {@code work} does not stop. */
  private static long least(Consumer<Long> work) {
    long low = 0;
    long high = 1_000_000;
    work.accept(high);
    while (low < high) {
      long middle = (low + high) / 2;
      try {
        work.accept(middle);
        high = middle;
      } catch (ResourceStopException e) {
        low = middle + 1;
      }
    }
    return low;
  }
}
