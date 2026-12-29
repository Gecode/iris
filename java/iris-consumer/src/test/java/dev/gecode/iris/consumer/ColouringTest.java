package dev.gecode.iris.consumer;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import dev.gecode.iris.Data;
import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.Schema;
import dev.gecode.iris.Span;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import java.util.List;
import java.util.Objects;
import org.junit.jupiter.api.Test;

/** Reads the Specification's DIMACS colouring examples through the public module. */
class ColouringTest {
  private static final Example COLOURING = Example.load("formats--format-col");
  private static final Example OUTSIDE = Example.load("cases--format-col-outside");

  private static IrisError error(Example example, String input) {
    return assertThrows(IrisException.class, () -> example.spec().read(input, "g.col")).error();
  }

  @Test
  void aNodeWithoutAWeightLineHasTheDefaultWeight() {
    Colouring instance = Colouring.of(COLOURING.spec().read(COLOURING.input(), "g.col"));
    assertEquals(4, instance.nodes());
    assertEquals(8, instance.edges().size());
    assertEquals(new Colouring.Edge(4, 3), instance.edges().getLast());
    assertEquals(List.of(2L, 3L, 1L, 2L), instance.weights());
  }

  @Test
  void withoutADefaultTheMissingWeightIsAbsent() {
    Spec spec =
        Spec.parse(
            """
            comment "c"
            line "p edge {nodes:0..} {n:0..}"
            sections until eof {
              many edges: "e" { u: 1..nodes, v: 1..nodes }
              weights: "n" keyed 1..nodes of 1..
            }
            """);
    Data data = spec.read(new String(COLOURING.input(), UTF_8).replace("edges", "edge"), "g.col");
    Value.ArrayValue weights = data.root().getArray("weights");
    assertEquals(
        new Schema.ArraySchema(new Schema.OptionalSchema(Schema.IntSchema.INSTANCE)),
        weights.schema());
    assertEquals(4, weights.size());
    assertTrue(weights.isPresent(3));
    assertFalse(weights.isPresent(2));
    assertThrows(IllegalStateException.class, () -> weights.getLong(2));
    assertThrows(IllegalStateException.class, weights::toLongArray);
    assertTrue(data.toJson().endsWith("\"weights\":[2,3,null,2]}}\n"), data.toJson());
  }

  @Test
  void aRepeatedNodeIsReportedBeforeItsMalformedWeight() {
    IrisError error = error(COLOURING, "p edge 2 0\nn 1 2\nn 1 x\n");
    assertEquals(ErrorCode.E_STRUCTURE_KEY, error.code());
    assertEquals(new Span("g.col", 19, 20, 3, 3), error.inputSpan());
    assertEquals("weights", PathElement.text(Objects.requireNonNull(error.path())));
  }

  @Test
  void anEdgeToANodeOutsideTheGraphIsLocatedAtItsNode() {
    IrisError error = error(OUTSIDE, new String(OUTSIDE.input(), UTF_8));
    assertEquals(ErrorCode.E_INPUT_BOUNDS, error.code());
    assertEquals(new Span("g.col", 74, 75, 5, 5), error.inputSpan());
    assertEquals("edges[2].v", PathElement.text(Objects.requireNonNull(error.path())));
  }
}
