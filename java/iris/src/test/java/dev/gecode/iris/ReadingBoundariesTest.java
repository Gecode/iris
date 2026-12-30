package dev.gecode.iris;

import static java.nio.charset.StandardCharsets.UTF_8;
import static java.util.Objects.requireNonNull;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.util.stream.Collectors;
import java.util.stream.IntStream;
import org.junit.jupiter.api.Test;

/**
 * Boundaries of settings, line patterns, open repetitions, matrices and strings that the
 * Specification's examples do not reach.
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

  private static ErrorCode boundsOf(String spec, String input) {
    return assertThrows(IrisException.class, () -> Spec.parse(spec).read(input)).code();
  }

  @Test
  void theBoundsOfAnElementCanNameItsIndex() {
    // Elements share the bounds that no index changes.
    Spec indexed = Spec.parse("xs: [3 as i] 0..i\n");
    Data data = indexed.read("0 1 2");
    assertArrayEquals(new long[] {0, 1, 2}, data.root().getArray("xs").toLongArray());
    assertEquals(ErrorCode.E_INPUT_BOUNDS, boundsOf("xs: [3 as i] 0..i\n", "0 2 2"));
    assertEquals(ErrorCode.E_INPUT_BOUNDS, boundsOf("n: int\nxs: [] 0..n\n", "3 1 2 3 4"));
    // Each inner array has bounds of its own.
    Spec nested = Spec.parse("rows: [3 as i] line [] 0..i\n");
    assertEquals(3, nested.read("0 0\n0 1\n2 2\n").root().getArray("rows").size());
    assertEquals(
        ErrorCode.E_INPUT_BOUNDS, boundsOf("rows: [3 as i] line [] 0..i\n", "0 0\n0 2\n2 2\n"));
    assertEquals(ErrorCode.E_INPUT_BOUNDS, boundsOf("n: int\nm: matrix[2, 2] 0..n\n", "3 1 2 3 4"));
  }

  @Test
  void aStringIsEscapedFromItsFirstSpecialCharacter() {
    Data data =
        Spec.parse("a: line rest\nb: line rest\nc: line rest\n").read("plå in\nx\"y\\z\n😀\n");
    assertEquals("{\"a\":\"plå in\",\"b\":\"x\\\"y\\\\z\",\"c\":\"😀\"}", data.toString());
    assertTrue(data.toDzn().startsWith("a = \"plå in\";\nb = \"x\\\"y\\\\z\";\n"));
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

  @Test
  void aMatrixReadsByRowsAndCells() {
    Data data =
        Spec.parse("n: int\nm: matrix[2, n] 1.. subtract 1\nms: [2 as i] matrix[i, 2] int\n")
            .read("3  1 2 3 4\n5 6  7 8\n");
    Value.MatrixValue matrix = data.root().getMatrix("m");
    assertEquals(2, matrix.rows());
    assertEquals(3, matrix.columns());
    assertArrayEquals(new long[] {0, 1, 2, 3, 4, 5}, matrix.toLongArray());
    assertArrayEquals(new long[] {3, 4, 5}, matrix.row(1).toLongArray());
    assertEquals(5, matrix.getLong(1, 2));
    assertThrows(IndexOutOfBoundsException.class, () -> matrix.row(2));
    assertThrows(IndexOutOfBoundsException.class, () -> matrix.getLong(0, 3));
    assertThrows(IllegalStateException.class, () -> data.root().getArray("m"));
    assertThrows(IllegalStateException.class, () -> data.root().getMatrix("n"));
    int cells = 0;
    for (Value.ArrayValue row : matrix) {
      cells += row.size();
    }
    assertEquals(6, cells);

    Value.ArrayValue matrices = data.root().getArray("ms");
    assertEquals(0, matrices.getMatrix(0).rows());
    assertEquals(2, matrices.getMatrix(0).columns());
    assertEquals("{\"shape\":[1,2],\"rows\":[[7,8]]}", matrices.getMatrix(1).toString());
  }

  @Test
  void aMatrixWithoutRowsKeepsAWidthBeyondAnInt() {
    Value.MatrixValue matrix =
        Spec.parse("n: 0..\nm: matrix[0, n] int\n")
            .read("9223372036854775807")
            .root()
            .getMatrix("m");
    assertEquals(Long.MAX_VALUE, matrix.columns());
    assertEquals(0, matrix.toLongArray().length);
  }

  @Test
  void aRecordStartsAtTheFirstTokenItReads() {
    Spec spec =
        Spec.parse(
            """
            r: {
              expect "row"
              _: int
              m: matrix[0, 2] int
              n: int
              next = n + 1
              check next > 5 "small"
            }
            """);
    IrisError error = assertThrows(IrisException.class, () -> spec.read("row 7 3\n", "in")).error();
    assertEquals("r.next", PathElement.text(requireNonNull(error.path())));
    assertEquals(new Span("in", 0, 0, 1, 1), error.inputSpan());
  }

  @Test
  void anInstanceStartsAtItsOwnFirstToken() {
    Spec spec =
        Spec.parse(
            """
            n: int
            instances n key k {
              expect "I"
              k: int
              next = k + 1
              check next > 9 "small"
              check n > 9 "few"
            }
            """);
    IrisError error =
        assertThrows(IrisException.class, () -> spec.readAll("2\n I 9\n I 1\n", "in")).error();
    assertEquals("n", PathElement.text(requireNonNull(error.path())));
    assertEquals(new Span("in", 0, 1, 1, 1), error.inputSpan());
    IrisError small =
        assertThrows(IrisException.class, () -> spec.readAll("2\n I 1\n I 1\n", "in")).error();
    assertEquals("next", PathElement.text(requireNonNull(small.path())));
    assertEquals(new Span("in", 3, 3, 2, 2), small.inputSpan());
  }

  private static IrisError failure(Spec spec, String input) {
    return assertThrows(IrisException.class, () -> spec.read(input, "in")).error();
  }

  @Test
  void aRowOfCharactersKeepsEveryScalarOfItsLine() {
    Spec spec = Spec.parse("comment \"#\"\nrows: [3] line chars\n");
    assertTrue(
        spec.read(" a#\n\n😀å\r\n")
            .toJson()
            .endsWith("\"data\":{\"rows\":[[\" \",\"a\",\"#\"],[],[\"😀\",\"å\"]]}}\n"));
  }

  @Test
  void aCharacterOfAnAlphabetIsLocatedByItsScalar() {
    Spec spec = Spec.parse("rows: [2] line chars \".😀\\u{e5}\" as indices from 5\n");
    Data data = spec.read(".å\n😀\n");
    assertArrayEquals(new long[] {5, 7}, data.root().getArray("rows").getArray(0).toLongArray());
    assertEquals(6, data.root().getArray("rows").getArray(1).getLong(0));

    IrisError symbol = failure(spec, ".\n😀b.\n");
    assertEquals(ErrorCode.E_INPUT_SYMBOL, symbol.code());
    assertEquals(new Span("in", 6, 7, 2, 5), symbol.inputSpan());
    assertEquals("rows[1][1]", PathElement.text(requireNonNull(symbol.path())));
  }

  @Test
  void aCharacterIsTheWitnessOfACheck() {
    Spec spec =
        Spec.parse(
            """
            rows: [2] line chars
            check all(row in rows: distinct(row)) "twice"
            same = rows[0][1] == rows[1][0]
            """);
    assertTrue(spec.read("aå\nåb\n").root().getBoolean("same"));
    IrisError twice = failure(spec, "ab\nåxå\n");
    assertEquals(new Span("in", 6, 8, 2, 4), twice.inputSpan());
    assertEquals("rows[1][2]", PathElement.text(requireNonNull(twice.path())));
  }
}
