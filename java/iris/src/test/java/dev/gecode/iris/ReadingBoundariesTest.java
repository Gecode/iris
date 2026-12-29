package dev.gecode.iris;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.util.stream.Collectors;
import java.util.stream.IntStream;
import org.junit.jupiter.api.Test;

/**
 * Boundaries of settings, line patterns, open repetitions and strings that the Specification's
 * examples do not reach.
 */
class ReadingBoundariesTest {
  @Test
  void separatorsAndCommentLinesSitBetweenWrappedTokens() {
    Spec spec = Spec.parse("separators \",\"\ncomment \"#\"\nxs: [3] int\n");
    Data data = spec.read("1,\n# a comment\n,2\n\n3\n");
    assertArrayEquals(new long[] {1, 2, 3}, data.root().getArray("xs").toLongArray());
  }

  @Test
  void aFailedCaptureSpansItsOwnText() {
    Spec bounded = Spec.parse("line \"a {x:1..3} b\"\n");
    var bounds = assertThrows(IrisException.class, () -> bounded.read("a 5 b\n", "in"));
    assertEquals(ErrorCode.E_INPUT_BOUNDS, bounds.code());
    assertEquals(new Span(null, 11, 15, 1, 12), bounds.error().specSpan());
    assertEquals(new Span("in", 2, 3, 1, 3), bounds.error().inputSpan());

    Spec glued = Spec.parse("line \"a{x:int}\"\n");
    var token = assertThrows(IrisException.class, () -> glued.read("a12x\n", "in"));
    assertEquals(ErrorCode.E_INPUT_TOKEN, token.code());
    assertEquals(new Span("in", 1, 4, 1, 2), token.error().inputSpan());
  }

  @Test
  void anOpenRepetitionReadsALongInput() {
    int count = 200_000;
    String row =
        IntStream.range(0, count).mapToObj(Integer::toString).collect(Collectors.joining(" "));
    String rows = IntStream.range(0, count).mapToObj(k -> k + "\n").collect(Collectors.joining(""));
    Spec spec = Spec.parse("row: line [] int\nrows: [] line int\n");
    Data data = spec.read(row + "\n" + rows);
    assertEquals(count, data.root().getArray("row").size());
    assertEquals(count - 1, data.root().getArray("rows").getLong(count - 1));
  }

  @Test
  void theInputAfterAStopLineMustStillBeUtf8() {
    var input = new ByteArrayOutputStream();
    input.writeBytes("1\n%\n".getBytes(UTF_8));
    input.write(0xff);
    Spec spec = Spec.parse("stop \"%\"\nn: int\n");
    var failure = assertThrows(IrisException.class, () -> spec.read(input.toByteArray(), "in"));
    assertEquals(ErrorCode.E_INPUT_UTF8, failure.code());
    assertEquals(new Span("in", 4, 5, 3, 1), failure.error().inputSpan());
    assertEquals(1, spec.read("1\n%\nnot read\n").root().getLong("n"));
  }

  @Test
  void aStringOutsideTheBasicPlaneKeepsItsScalars() {
    Data data = Spec.parse("w: word\nr: line rest\n").read("a😀\n😀 \\ \"q\"\n");
    assertEquals("a😀", data.root().getString("w"));
    assertTrue(
        data.toJson().endsWith("\"data\":{\"w\":\"a😀\",\"r\":\"😀 \\\\ \\\"q\\\"\"}}\n"),
        data.toJson());
  }

  @Test
  void anEmptyFinalRestNeedsNoBlankBeforeIt() {
    Spec spec = Spec.parse("line \"v {s:rest}\"\n");
    assertEquals("", spec.read("v\n").root().getString("s"));
    assertEquals("", spec.read("v  \n").root().getString("s"));
    assertEquals("a b", spec.read("v  a b \n").root().getString("s"));
    assertEquals(
        ErrorCode.E_INPUT_LITERAL,
        assertThrows(IrisException.class, () -> spec.read("va\n")).code());
  }

  @Test
  void localNamesAndDiscardedReadsStayOutOfTheData() {
    Spec spec =
        Spec.parse(
            """
            type Pair = { a: int, _: int }
            _: int
            let two = 2
            ps: [two as i] {
              p: Pair
              check p.a > i "large"
            }
            """);
    assertTrue(
        spec.read("9\n5 6\n7 8\n")
            .toJson()
            .endsWith("\"data\":{\"ps\":[{\"p\":{\"a\":5}},{\"p\":{\"a\":7}}]}}\n"));
  }

  @Test
  void aBoundedRowEndsWhereItsLineDoes() {
    Spec counted = Spec.parse("rows: [2] line { n: 0.., xs: [n] int }\n");
    IrisError missing =
        assertThrows(IrisException.class, () -> counted.read("2 1\n1 2\n", "in")).error();
    assertEquals(ErrorCode.E_INPUT_MISSING, missing.code());
    assertEquals(new Span("in", 3, 3, 1, 4), missing.inputSpan());

    Spec wrapped = Spec.parse("rows: [2] [until 0] int\n");
    String json = wrapped.read("1\n-3 2 0 4\n\n0\n").toJson();
    assertTrue(json.endsWith("\"data\":{\"rows\":[[1,-3,2],[4]]}}\n"), json);
  }
}
