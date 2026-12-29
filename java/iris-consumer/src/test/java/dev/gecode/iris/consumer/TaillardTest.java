package dev.gecode.iris.consumer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import dev.gecode.iris.Catalog;
import dev.gecode.iris.CatalogEntry;
import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.InstanceKey;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Span;
import dev.gecode.iris.Spec;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import org.junit.jupiter.api.Test;

/** Reads files of Taillard's instances, whose headers have different matrix layouts. */
class TaillardTest {
  private static final Example CATALOG = Example.format("taillard", "job-shop-catalog");
  private static final Spec SPEC = CATALOG.spec();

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
    return assertThrows(IrisException.class, () -> SPEC.read(input)).error();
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
            1234,
            15,
            20,
            List.of(List.of(1L, 3L, 5L), List.of(2L, 4L, 6L)),
            List.of(List.of(0L, 1L, 2L), List.of(0L, 1L, 2L))),
        Taillard.of(SPEC.read(FLOW)));
  }

  @Test
  void aJobShopListsItsTimesByJob() {
    assertEquals(
        new Taillard(
            4321,
            11,
            14,
            List.of(List.of(3L, 2L, 4L), List.of(2L, 5L, 1L)),
            List.of(List.of(0L, 1L, 2L), List.of(1L, 2L, 0L))),
        Taillard.of(SPEC.read(JOB)));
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
  void aFileCanMixTheTwoShops() {
    List<Taillard> shops = new ArrayList<>();
    SPEC.readAll(FLOW + JOB).forEach(data -> shops.add(Taillard.of(data)));
    assertEquals(List.of(1234L, 4321L), shops.stream().map(Taillard::seed).toList());
    assertEquals(shops.getLast(), Taillard.of(SPEC.read(FLOW + JOB, Selector.key(4321))));
    assertEquals(shops.getFirst(), Taillard.of(SPEC.read(FLOW + JOB, Selector.index(0))));
  }

  @Test
  void aCatalogKeepsTheRejectedInstancesWithTheirSeeds() {
    Catalog catalog = SPEC.catalog(CATALOG.input(), "tai");
    assertEquals(3, catalog.size());
    assertEquals(
        List.of(
            new InstanceKey.IntKey(1111),
            new InstanceKey.IntKey(3333),
            new InstanceKey.IntKey(5555)),
        catalog.asList().stream().map(CatalogEntry::key).toList());
    assertNull(catalog.get(0).rejection());

    IrisError machine = Objects.requireNonNull(catalog.get(1).rejection());
    assertEquals("machine repeated", machine.message());
    assertInput(machine, ErrorCode.E_CHECK_FAILED, "shop.order[0][1]", 377, 378);
    assertEquals(1L, machine.instance());
    assertEquals(
        List.of(
            new IrisError.Witness(
                List.of(
                    new PathElement.Name("shop"),
                    new PathElement.Name("order"),
                    new PathElement.Index(0)),
                new Span("tai", 374, 374, 15, 3))),
        machine.context());

    IrisError bounds = Objects.requireNonNull(catalog.get(2).rejection());
    assertInput(bounds, ErrorCode.E_CHECK_FAILED, "shop.lower", 534, 535);
    assertEquals(List.of(), bounds.context());
  }

  @Test
  void aRejectedInstanceStopsOnlyTheReadsThatNeedIt() {
    byte[] input = CATALOG.input();
    assertEquals(
        List.of(List.of(0L, 1L), List.of(1L, 0L)),
        Taillard.of(SPEC.read(input, Selector.key(1111))).machines());
    IrisError selected =
        assertThrows(IrisException.class, () -> SPEC.read(input, Selector.key(5555))).error();
    assertEquals(2L, selected.instance());
    IrisError first = assertThrows(IrisException.class, () -> SPEC.readAll(input)).error();
    assertEquals(1L, first.instance());
  }

  @Test
  void aSeedIsNoIndex() {
    assertThrows(IllegalArgumentException.class, () -> Selector.index(-1));
    for (Selector selector : List.of(Selector.key(0), Selector.index(4321), Selector.index(2))) {
      var failure = assertThrows(IrisException.class, () -> SPEC.read(FLOW + JOB, selector));
      assertEquals(ErrorCode.E_CALL_SELECTION, failure.code());
    }
  }

  @Test
  void anUnknownHeaderIsReportedWhole() {
    assertInput(error("  Jobs 3 \n2 3\n"), ErrorCode.E_STRUCTURE_UNKNOWN, "shop", 2, 8);
  }
}
