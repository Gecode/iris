package dev.gecode.iris.consumer;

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

/** Reads both headers of Taillard's instances, each with its own matrix layout. */
class TaillardTest {
  private static final String FLOW =
      """
      number of jobs, number of machines, initial seed, upper bound and lower bound :
                 2           3        1234          20          15
      processing times :
       1 2
       3 4
       5 6
      """;

  private static final String JOB =
      """
      Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound
                2           3        4321        8765          14          11
      Times
        3  2  4
        2  5  1
      Machines
        1  2  3
        2  3  1
      """;

  private static IrisError error(String input) {
    return assertThrows(IrisException.class, () -> Taillard.read(input)).error();
  }

  private static void assertInput(
      IrisError error, ErrorCode code, String path, int start, int end) {
    assertEquals(code, error.code());
    assertEquals(path, PathElement.text(Objects.requireNonNull(error.path())));
    Span span = Objects.requireNonNull(error.inputSpan());
    assertEquals(start, span.start());
    assertEquals(end, span.end());
  }

  @Test
  void aFlowShopListsItsTimesByMachine() {
    assertEquals(
        new Taillard(
            15,
            20,
            List.of(List.of(1L, 3L, 5L), List.of(2L, 4L, 6L)),
            List.of(List.of(0L, 1L, 2L), List.of(0L, 1L, 2L))),
        Taillard.read(FLOW));
  }

  @Test
  void aJobShopListsItsTimesByJob() {
    assertEquals(
        new Taillard(
            11,
            14,
            List.of(List.of(3L, 2L, 4L), List.of(2L, 5L, 1L)),
            List.of(List.of(0L, 1L, 2L), List.of(1L, 2L, 0L))),
        Taillard.read(JOB));
  }

  @Test
  void aBadCountAfterTheHeaderTriesNoOtherHeader() {
    String input = FLOW.replace("  2           3", "  0           3");
    int zero = input.indexOf("0           3");
    assertInput(error(input), ErrorCode.E_INPUT_BOUNDS, "shop.jobs", zero, zero + 1);
  }

  @Test
  void theOtherAxisDoesNotFitAStrictMatrix() {
    String input = FLOW.replace(" 1 2\n 3 4\n 5 6\n", " 1 3 5\n 2 4 6\n");
    int extra = input.indexOf("5\n 2");
    assertInput(
        error(input),
        ErrorCode.E_INPUT_LINE_EXTRA,
        "shop.duration_by_machine[0]",
        extra,
        extra + 1);
  }

  @Test
  void aRepeatedMachineIsLocatedInItsRow() {
    String input = JOB.replace("2  3  1", "2  3  2");
    int repeated = input.lastIndexOf("2");
    assertInput(error(input), ErrorCode.E_CHECK_FAILED, "shop.order[1][2]", repeated, repeated + 1);
  }

  @Test
  void anUnknownHeaderIsReportedWhole() {
    assertInput(error("  Jobs 3 \n2 3\n"), ErrorCode.E_STRUCTURE_UNKNOWN, "shop", 2, 8);
  }
}
