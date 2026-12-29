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
import java.util.Optional;
import org.junit.jupiter.api.Test;

/** Choices: their variants in the API, copies of variants, and members that an arm lacks. */
class ChoiceBoundariesTest {
  private static final String MOVES =
      """
      moves: [3] choice {
        "turn" => turn { by: int, label: word }
        "go" => walk { by: 0.., label: int, fast: 0..1 }
      }
      """;

  private static IrisError error(String spec, String input) {
    return assertThrows(IrisException.class, () -> Spec.parse(spec).read(input, "in")).error();
  }

  private static String path(IrisError error) {
    return PathElement.text(requireNonNull(error.path()));
  }

  @Test
  void aVariantGivesItsTagAndTheRecordOfItsArm() {
    Data data = Spec.parse(MOVES).read("turn -9 a  go 4 7 1  turn 3 b");
    Value.ArrayValue moves = data.root().getArray("moves");
    Value.VariantValue walk = moves.getVariant(1);
    assertEquals("walk", walk.tag());
    assertEquals(List.of("by", "label", "fast"), walk.record().names());
    assertEquals(7, walk.record().getLong("label"));
    assertEquals("b", moves.getVariant(2).record().getString("label"));
    assertEquals("{\"$tag\":\"walk\",\"by\":4,\"label\":7,\"fast\":1}", walk.toString());
    Schema.VariantSchema schema = walk.schema();
    assertEquals(
        List.of("turn", "walk"), schema.arms().stream().map(Schema.ArmSchema::tag).toList());
    assertEquals(Optional.of(walk.record().schema()), schema.arm("walk"));
    assertEquals(Optional.empty(), schema.arm("go"));
    assertThrows(IllegalStateException.class, () -> moves.getRecord(1));
    assertThrows(IllegalStateException.class, () -> data.root().getVariant("moves"));
  }

  @Test
  void aProjectionPassesThroughTheArms() {
    Data data = Spec.parse(MOVES).read("turn -9 a  go 4 7 1  turn 3 b");
    Value.ArrayValue moves = data.root().getArray("moves");
    assertArrayEquals(new long[] {-9, 4, 3}, moves.project("by").toLongArray());
    Value.ArrayValue fast = moves.project("fast");
    assertFalse(fast.isPresent(0));
    assertInstanceOf(Value.AbsentValue.class, fast.get(0));
    assertEquals(1, fast.getLong(1));
    assertEquals("{\"array\":{\"optional\":\"int\"}}", fast.schema().toJson());
    assertThrows(IllegalArgumentException.class, () -> moves.project("label"));
    assertThrows(IllegalArgumentException.class, () -> moves.project("slow"));
  }

  @Test
  void aCopiedVariantKeepsItsArmAndItsSource() {
    String spec =
        MOVES
            + """
            copies = moves
            last = moves[2]
            check last is turn "no turn"
            by = last.by
            check copies[1] is walk && copies[1].fast == 0 "fast"
            """;
    Data data = Spec.parse(spec).read("turn -9 a  go 4 7 0  turn 3 b");
    assertEquals(3, data.root().getLong("by"));
    assertEquals("walk", data.root().getArray("copies").getVariant(1).tag());
    assertTrue(data.toJson().contains("\"last\":{\"$tag\":\"turn\",\"by\":3,\"label\":\"b\"}"));
    IrisError fast = error(spec, "turn -9 a  go 4 7 1  turn 3 b");
    assertEquals("moves[1].fast", path(fast));
    assertEquals(new Span("in", 18, 19, 1, 19), fast.inputSpan());
    IrisError last = error(spec, "turn -9 a  go 4 7 0  go 3 4 1");
    assertEquals("moves[2]", path(last));
    assertEquals(new Span("in", 21, 21, 1, 22), last.inputSpan());
  }

  @Test
  void aMemberThatTheArmLacksHasAPathAndNoInput() {
    String input = "turn -9 a  go 4 7 0  turn 3 b";
    IrisError demanded = error(MOVES + "x = moves[2].fast + 1\n", input);
    assertEquals(ErrorCode.E_EVAL_ABSENT, demanded.code());
    assertEquals("moves[2].fast", path(demanded));
    assertNull(demanded.inputSpan());
    IrisError tested = error(MOVES + "check present(moves[2].fast) \"m\"\n", input);
    assertEquals(ErrorCode.E_CHECK_FAILED, tested.code());
    assertEquals("moves[2].fast", path(tested));
    assertNull(tested.inputSpan());
  }

  @Test
  void aFallbackReadsFromTheStartOfTheLineThatItWasGiven() {
    Spec spec =
        Spec.parse(
            """
            xs: [2] choice {
              line "p {a:int}" => p {}
              otherwise => rest { first: int, more: line [] int }
            }
            """);
    Data data = spec.read("5\n6 7\n p  3\n");
    Value.ArrayValue xs = data.root().getArray("xs");
    assertEquals(5, xs.getVariant(0).record().getLong("first"));
    assertArrayEquals(new long[] {6, 7}, xs.getVariant(0).record().getArray("more").toLongArray());
    assertEquals(3, xs.getVariant(1).record().getLong("a"));
  }

  @Test
  void aCaptureThatATokenCannotHoldIsReportedAtItsDefinition() {
    IrisError error = error("type R = rest\nx: choice { \"{r:R}\" => a {} }\n", "");
    assertEquals(ErrorCode.E_SOURCE_CONTEXT, error.code());
    assertEquals(new Span(null, 9, 13, 1, 10), error.specSpan());
  }

  @Test
  void aLayoutNeedsOneTableInEveryPossibleArm() {
    String spec =
        """
        x: choice {
          "a" => a { k: layouts { "F" => full, "T" => upper by rows } }
          "b" => b { k: layouts { "F" => full, "T" => upper by rows } }
        }
        m: matrix[2, 2] int layout x.k
        """;
    Data data = Spec.parse(spec).read("b T 5");
    assertArrayEquals(new long[] {0, 5, 5, 0}, data.root().getMatrix("m").toLongArray());
    String differing = spec.replaceFirst("upper", "lower");
    assertEquals(ErrorCode.E_SOURCE_TYPE, error(differing, "").code());
    String tested = differing.replace("m:", "check x is a \"b\"\nm:");
    assertArrayEquals(
        new long[] {0, 5, 5, 0},
        Spec.parse(tested).read("a T 5").root().getMatrix("m").toLongArray());
  }

  @Test
  void aVariantSchemaNeedsArmsWithDifferentTags() {
    var arm = new Schema.ArmSchema("a", new Schema.RecordSchema(List.of()));
    assertEquals(List.of(arm), new Schema.VariantSchema(List.of(arm)).arms());
    assertThrows(IllegalArgumentException.class, () -> new Schema.VariantSchema(List.of()));
    assertThrows(IllegalArgumentException.class, () -> new Schema.VariantSchema(List.of(arm, arm)));
  }
}
