package dev.gecode.iris;

import static java.util.Objects.requireNonNull;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

/**
 * Values whose place in the storage depends on the input: the arms of a conditional reader, the
 * rows of a keyed array and the cells of a packed matrix.
 */
class ChosenReadersTest {
  /** Two records whose field {@code a} has one or two elements, as {@code n} says. */
  private static final String RECORDS =
      """
      n: int
      xs: [2] { k: int, r: if k > n then { a: [1] int } else { a: [2] 0..5 } }
      """;

  private static IrisError error(String spec, String input) {
    return assertThrows(IrisException.class, () -> Spec.parse(spec).read(input, "in")).error();
  }

  @Test
  void bothArmsOfAConditionalReadThroughOnePath() {
    Data data =
        Spec.parse(
                RECORDS
                    + """
                    last = xs[1].r.a[size(xs[1].r.a) - 1]
                    all = xs.r.a
                    copy = xs.r
                    total = sum(x in xs: sum(x.r.a))
                    """)
            .read("3  4 -9  2 1 5");
    Value.RecordValue root = data.root();
    assertEquals(5, root.getLong("last"));
    assertEquals(-3, root.getLong("total"));
    assertArrayEquals(new long[] {-9}, root.getArray("all").getArray(0).toLongArray());
    assertArrayEquals(new long[] {1, 5}, root.getArray("all").getArray(1).toLongArray());
    assertArrayEquals(
        new long[] {1, 5}, root.getArray("copy").getRecord(1).getArray("a").toLongArray());
    assertTrue(data.toJson().contains("\"copy\":[{\"a\":[-9]},{\"a\":[1,5]}]"), data.toJson());
  }

  @Test
  void aWitnessInAnArmHasThePathOfTheConditional() {
    IrisError error = error(RECORDS + "check all(x in xs: x.r.a[0] > 0) \"m\"\n", "3  2 1 5  4 -9");
    assertEquals(ErrorCode.E_CHECK_FAILED, error.code());
    assertEquals("xs[1].r.a[0]", PathElement.text(requireNonNull(error.path())));
    assertEquals(new Span("in", 12, 14, 1, 13), error.inputSpan());
    IrisError.Witness element = error.context().getFirst();
    assertEquals("xs[1]", PathElement.text(element.path()));
    assertEquals(new Span("in", 10, 10, 1, 11), element.inputSpan());
  }

  @Test
  void keyedRowsKeepTheirInputPlaces() {
    String spec =
        """
        rows: keyed 3 by id from 5 line { id: int, v: [0..] int }
        order = rows.id
        firsts = rows.v
        check all(r in rows: size(r.v) < 3) "m"
        """;
    Data data = Spec.parse(spec).read("7 1 1\n5 2 2 3\n6 1 4\n");
    assertArrayEquals(new long[] {5, 6, 7}, data.root().getArray("order").toLongArray());
    assertArrayEquals(new long[] {2, 3}, data.root().getArray("firsts").getArray(0).toLongArray());
    IrisError error = error(spec, "7 1 1\n5 1 2\n6 3 4 5 6\n");
    assertEquals(new Span("in", 12, 12, 3, 1), error.inputSpan());
    assertEquals("rows[1]", PathElement.text(requireNonNull(error.path())));
  }

  @Test
  void aPackedCellIsLocatedAtTheNumberThatGaveIt() {
    String spec =
        """
        w: layouts { "LOW" => lower by rows, "UP" => upper diagonal by columns }
        m: matrix[3, 3] int layout w
        check m[2][1] < 4 "m"
        """;
    Data data = Spec.parse(spec).read("LOW 1 2 3");
    assertArrayEquals(
        new long[] {0, 1, 2, 1, 0, 3, 2, 3, 0}, data.root().getMatrix("m").toLongArray());
    // Row 2 and column 1 are below the diagonal, which the layout by columns mirrors.
    IrisError error = error(spec, "UP 0 1 2 3 9 5");
    assertEquals("m[2][1]", PathElement.text(requireNonNull(error.path())));
    assertEquals(new Span("in", 11, 12, 1, 12), error.inputSpan());
    // No input gave a diagonal that the layout omits, so the check itself is the place.
    IrisError diagonal = error(spec.replace("m[2][1] < 4", "m[1][1] > 0"), "LOW 1 2 3");
    assertEquals("", PathElement.text(requireNonNull(diagonal.path())));
    assertEquals(new Span("in", 0, 0, 1, 1), diagonal.inputSpan());
  }
}
