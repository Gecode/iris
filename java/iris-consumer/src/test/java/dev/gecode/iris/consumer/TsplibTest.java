package dev.gecode.iris.consumer;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;

import dev.gecode.iris.Data;
import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.Schema;
import dev.gecode.iris.Span;
import java.util.List;
import java.util.Objects;
import org.junit.jupiter.api.Test;

/** Reads the Specification's TSPLIB examples through the public module. */
class TsplibTest {
  private static final Example TSPLIB = Example.load("formats--format-tsplib");
  private static final Example MISSING = Example.load("cases--format-tsplib-missing");

  private static IrisError error(Example example, String input) {
    return assertThrows(IrisException.class, () -> example.spec().read(input, "t.tsp")).error();
  }

  @Test
  void coordinatesGiveRoundedDistances() {
    Data data = TSPLIB.spec().read(TSPLIB.input(), "t.tsp");
    assertFalse(data.root().isPresent("weights"));
    assertEquals(1.5, data.root().getArray("nodes").getRecord(4).getDouble("x"));
    Tsplib instance = Tsplib.of(data);
    assertEquals(List.of(0L, 3L, 5L, 4L, 3L), instance.distance().getFirst());
    assertEquals(16, instance.length(List.of(0, 1, 2, 3, 4)));
  }

  @Test
  void theUpperTriangleByColumnsIsMirrored() {
    String input =
        """
        DIMENSION : 3
        EDGE_WEIGHT_FORMAT : UPPER_DIAG_COL
        EDGE_WEIGHT_SECTION
        0 1 0
        2 3 0
        EOF
        """;
    Data data = TSPLIB.spec().read(input, "t.tsp");
    assertEquals(
        new Schema.OptionalSchema(new Schema.MatrixSchema(Schema.IntSchema.INSTANCE)),
        data.schema().field("weights").orElseThrow());
    assertEquals(
        List.of(List.of(0L, 1L, 2L), List.of(1L, 0L, 3L), List.of(2L, 3L, 0L)),
        Tsplib.of(data).distance());
  }

  @Test
  void aFormatAfterTheMatrixItDescribesComesTooLate() {
    IrisError error =
        error(
            TSPLIB,
            "DIMENSION : 2\nEDGE_WEIGHT_SECTION\n0 1 1 0\nEDGE_WEIGHT_FORMAT : LOWER_ROW\nEOF\n");
    assertEquals(ErrorCode.E_STRUCTURE_REPEATED, error.code());
    assertEquals(new Span("t.tsp", 42, 62, 4, 1), error.inputSpan());
    assertEquals("packing", PathElement.text(Objects.requireNonNull(error.path())));
  }

  @Test
  void explicitDistancesNeedTheirMatrix() {
    IrisError error = error(MISSING, new String(MISSING.input(), UTF_8));
    assertEquals(ErrorCode.E_STRUCTURE_MISSING, error.code());
    assertEquals(new Span("t.tsp", 85, 88, 5, 1), error.inputSpan());
    assertEquals("weights", PathElement.text(Objects.requireNonNull(error.path())));
  }
}
