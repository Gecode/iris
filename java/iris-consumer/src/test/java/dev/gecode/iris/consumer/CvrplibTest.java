package dev.gecode.iris.consumer;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.Span;
import java.util.List;
import java.util.Objects;
import org.junit.jupiter.api.Test;

/** Reads the Specification's CVRPLIB examples through the public module. */
class CvrplibTest {
  private static final Example CVRPLIB = Example.load("formats--format-cvrplib");
  private static final Example DEPOT = Example.load("cases--format-cvrplib-depot");

  /** The demand rows of both examples, but for the demand of node 1. */
  private static final String REST = "2 60 \n3 30 \n4 50\n";

  private static IrisError error(String input) {
    return assertThrows(IrisException.class, () -> DEPOT.spec().read(input, "h.vrp")).error();
  }

  @Test
  void demandsFollowTheirNodesInAnyOrder() {
    String reversed =
        new String(CVRPLIB.input(), UTF_8).replace("1 0\n" + REST, "4 50\n3 30\n2 60\n1 0\n");
    Cvrplib expected =
        new Cvrplib(
            100,
            List.of(
                List.of(0L, 12L, 15L, 20L),
                List.of(12L, 0L, 9L, 14L),
                List.of(15L, 9L, 0L, 11L),
                List.of(20L, 14L, 11L, 0L)),
            List.of(0L, 60L, 30L, 50L),
            List.of(1L));
    assertEquals(expected, Cvrplib.of(CVRPLIB.spec().read(CVRPLIB.input(), "h.vrp")));
    assertEquals(expected, Cvrplib.of(CVRPLIB.spec().read(reversed, "h.vrp")));
  }

  @Test
  void theDemandOfADepotIsLocatedWhereItWasRead() {
    String reversed =
        new String(DEPOT.input(), UTF_8).replace("1 2\n" + REST, "4 50\n3 30\n2 60\n1 2\n");
    IrisError error = error(reversed);
    assertEquals(ErrorCode.E_CHECK_FAILED, error.code());
    int start = reversed.indexOf("1 2\nDEPOT") + 2;
    assertEquals(new Span("h.vrp", start, start + 1, 15, 3), error.inputSpan());
    assertEquals("demands[0].amount", PathElement.text(Objects.requireNonNull(error.path())));
    IrisError.Witness depot = error.context().getFirst();
    assertEquals("depots[0]", PathElement.text(depot.path()));
    int one = reversed.indexOf("SECTION\n1\n") + 8;
    assertEquals(new Span("h.vrp", one, one + 1, 17, 1), depot.inputSpan());
  }

  @Test
  void aNodeWithTwoDemandsIsReportedAtTheSecond() {
    String twice = new String(CVRPLIB.input(), UTF_8).replace("4 50\n", "2 x\n");
    IrisError error = error(twice);
    assertEquals(ErrorCode.E_STRUCTURE_KEY, error.code());
    int start = twice.indexOf("2 x\n");
    assertEquals(new Span("h.vrp", start, start + 1, 15, 1), error.inputSpan());
    assertEquals("demands", PathElement.text(Objects.requireNonNull(error.path())));
  }
}
