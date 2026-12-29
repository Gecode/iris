package dev.gecode.iris.consumer;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.Span;
import java.math.BigInteger;
import java.util.List;
import java.util.Objects;
import org.junit.jupiter.api.Test;

/** Reads the Specification's WCNF example and other inputs through the public module. */
class WcnfTest {
  private static final Example WCNF = Example.load("formats--format-wcnf");

  private static Wcnf read(String input) {
    return Wcnf.of(WCNF.spec().read(input, "f.wcnf"));
  }

  private static IrisError error(String input) {
    return assertThrows(IrisException.class, () -> read(input)).error();
  }

  @Test
  void weightsBeyond64BitsAddUpExactly() {
    Wcnf formula = read(new String(WCNF.input(), UTF_8));
    assertEquals(List.of(), formula.hard());
    BigInteger weight = new BigInteger("9223372036854775807");
    assertEquals(
        List.of(new Wcnf.Soft(weight, List.of(-1L)), new Wcnf.Soft(weight, List.of(-2L))),
        formula.soft());
    assertEquals(new BigInteger("18446744073709551614"), formula.worstCost());
  }

  @Test
  void bothFormsGiveOneInstance() {
    Wcnf expected =
        new Wcnf(
            List.of(List.of(2L)),
            List.of(
                new Wcnf.Soft(BigInteger.valueOf(7), List.of(1L)),
                new Wcnf.Soft(BigInteger.TWO, List.of(3L, -1L))));
    assertEquals(expected, read("p wcnf 3 3 10\n7 1 0\n10 2 0\n2 3 -1 0\n"));
    assertEquals(expected, read("c no header\n7 1 0\nh 2 0\n2 3 -1 0\n"));
    assertEquals(new Wcnf(List.of(), List.of()), read("p wcnf 0 0 1\n"));
  }

  @Test
  void aWeightOutOfBoundsIsLocatedInItsClause() {
    IrisError error = error("h 1 2 0\n9223372036854775808 -1 0\n");
    assertEquals(ErrorCode.E_INPUT_BOUNDS, error.code());
    assertEquals(new Span("f.wcnf", 8, 27, 2, 1), error.inputSpan());
    assertEquals(
        "formula.clauses[1].cost.weight", PathElement.text(Objects.requireNonNull(error.path())));
  }

  @Test
  void aHeaderThatStartsLikeTheFirstFormIsNotReadAsTheSecond() {
    IrisError error = error("p cnf 3 3\n");
    assertEquals(ErrorCode.E_INPUT_LITERAL, error.code());
    assertEquals(new Span("f.wcnf", 2, 5, 1, 3), error.inputSpan());
    assertEquals("formula", PathElement.text(Objects.requireNonNull(error.path())));
  }
}
