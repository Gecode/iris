package dev.gecode.iris;

import static java.util.Objects.requireNonNull;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/**
 * Boundaries of sections, defaults, sparse arrays and absent values that the Specification's
 * examples do not reach.
 */
class SectionBoundariesTest {
  /** A sparse array and a default, with a copy of each. */
  private static final String COPIES =
      """
      sections until eof {
        a: "A" keyed 1..3 of int
        n: "N" int default 7
      }
      b = a
      c = n
      """;

  private static IrisError error(String spec, String input) {
    return assertThrows(IrisException.class, () -> Spec.parse(spec).read(input, "in")).error();
  }

  /** Reads {@code input} with a check that must fail, and checks its witness. */
  private static void assertWitness(
      String path, @Nullable Integer start, String spec, String input) {
    IrisError error = error(spec, input);
    assertEquals(ErrorCode.E_CHECK_FAILED, error.code(), spec);
    assertEquals(path, PathElement.text(requireNonNull(error.path())), spec);
    Span span = error.inputSpan();
    assertEquals(start, span == null ? null : Integer.valueOf((int) span.start()), spec);
  }

  @Test
  void aCopyOfAnAbsentOrDefaultedValueHasItsOwnPath() {
    assertWitness("b[1]", null, COPIES + "check present(b[1]) \"m\"\n", "A 1 4\n");
    assertWitness("c", 4, COPIES + "check c < 5 \"m\"\n", "A 1 4\n");
  }

  @Test
  void aCopyOfAValueThatWasReadKeepsThePathOfTheValue() {
    assertWitness("a[2]", 10, COPIES + "check max(flatten(b)) < 5 \"m\"\n", "A 1 4\nA 3 9\n");
    assertWitness(
        "a[1].v",
        10,
        """
        sections until eof { many a: "A" { k: int, v: int } }
        b = a.v
        check b[1] == 3 "m"
        """,
        "A 1 4\nA 3 9\n");
  }

  @Test
  void aLocalConditionKeepsTheSubscriptsOfItsWitness() {
    String spec =
        """
        m: matrix[2, 2] int
        i: int
        let positive = m[i][0] > 0
        """;
    String input = "1 2 0 4 1";
    IrisError error = error(spec + "check positive \"m\"\n", input);
    assertEquals("m[1][0]", PathElement.text(requireNonNull(error.path())));
    assertEquals(
        List.of(
            new IrisError.Witness(List.of(new PathElement.Name("i")), new Span("in", 8, 9, 1, 9))),
        error.context());
    // A comparison has the subscripts of its own operands only.
    assertEquals(List.of(), error(spec + "check positive == true \"m\"\n", input).context());
  }

  @Test
  void absentValuesAreLeftOutOrNull() {
    Data data =
        Spec.parse(
                """
                r: [2] {
                  sections until "END" {
                    optional a: "A" int
                    k: "K" keyed 0..1 of int
                  }
                }
                s = r.k
                t = flatten(r.a)
                """)
            .read("A 1\nEND\nK 0 2\nEND\n");
    assertTrue(
        data.toJson()
            .endsWith(
                "\"data\":{\"r\":[{\"a\":1,\"k\":[null,null]},{\"k\":[2,null]}],"
                    + "\"s\":[[null,null],[2,null]],\"t\":[1]}}\n"),
        data.toJson());
    Value.ArrayValue records = data.root().getArray("r");
    assertTrue(records.getRecord(0).isPresent("a"));
    Value.RecordValue second = records.getRecord(1);
    assertFalse(second.isPresent("a"));
    var absent = assertInstanceOf(Value.AbsentValue.class, second.get("a"));
    assertEquals(new Schema.OptionalSchema(Schema.IntSchema.INSTANCE), absent.schema());
    var failure = assertThrows(IllegalStateException.class, () -> second.getLong("a"));
    assertEquals("a is absent", failure.getMessage());
    assertThrows(IllegalArgumentException.class, () -> second.isPresent("b"));
    // A projection keeps the absent positions, and flatten drops them.
    assertInstanceOf(Value.AbsentValue.class, records.project("a").get(1));
    assertArrayEquals(new long[] {1}, data.root().getArray("t").toLongArray());
  }

  @Test
  void aCheckMakesTheValueItNamesRequired() {
    Schema.RecordSchema schema =
        Spec.parse(
                """
                sections until eof { optional a: "A" int }
                b = a
                check present(b) "m"
                c = b + 1
                """)
            .schema();
    assertEquals(
        "{\"record\":[[\"a\",\"int\"],[\"b\",{\"optional\":\"int\"}],[\"c\",\"int\"]]}",
        schema.toJson());
  }

  @Test
  void aKeyRangeIsCheckedBeforeItsSlotsAreStored() {
    String arm = "sections until eof { a: \"A\" keyed %s of int }\n";
    IrisError error = error(arm.formatted("-9223372036854775808..9223372036854775807"), "A 2 3\n");
    assertEquals(ErrorCode.E_EVAL_COUNT, error.code());
    assertNull(error.inputSpan());
    Spec huge = Spec.parse(arm.formatted("0..9223372036854775807"));
    assertThrows(IllegalStateException.class, () -> huge.read("A 2 3\n"));
    Spec reversed = Spec.parse(arm.formatted("3..2"));
    assertEquals(0, reversed.read("").root().getArray("a").size());
  }

  @Test
  void anInlineArmReadsAScalarOrABlock() {
    var failure =
        assertThrows(
            IrisException.class, () -> Spec.parse("sections until eof { a: \"A\" [2] int }\n"));
    assertEquals(ErrorCode.E_SOURCE_SYNTAX, failure.code());
    assertEquals(new Span(null, 28, 29, 1, 29), failure.error().specSpan());
  }
}
