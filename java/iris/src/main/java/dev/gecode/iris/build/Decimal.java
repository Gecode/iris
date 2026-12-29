package dev.gecode.iris.build;

import dev.gecode.iris.build.Token.Level;
import java.util.List;

/**
 * A reader of exact decimals, {@code decimal places p}: it reads {@code 1.5} with two places as the
 * integer 150. The bounds are integers in the same units.
 */
public final class Decimal extends Scalar<ValueKind.Int> {
  Decimal(int places) {
    super(HandleType.INT, (block, place, site) -> block.text("decimal places " + places));
  }

  /**
   * {@return a reader of the decimals {@code < bound}}
   *
   * @param bound the bound, in units of the last place
   */
  public Scalar<ValueKind.Int> lt(IntOperand bound) {
    return bounded("<", bound);
  }

  /**
   * {@return a reader of the decimals {@code < bound}}
   *
   * @param bound the bound, in units of the last place
   */
  public Scalar<ValueKind.Int> lt(long bound) {
    return bounded("<", Terms.literal(bound));
  }

  /**
   * {@return a reader of the decimals {@code <= bound}}
   *
   * @param bound the bound, in units of the last place
   */
  public Scalar<ValueKind.Int> le(IntOperand bound) {
    return bounded("<=", bound);
  }

  /**
   * {@return a reader of the decimals {@code <= bound}}
   *
   * @param bound the bound, in units of the last place
   */
  public Scalar<ValueKind.Int> le(long bound) {
    return bounded("<=", Terms.literal(bound));
  }

  /**
   * {@return a reader of the decimals {@code > bound}}
   *
   * @param bound the bound, in units of the last place
   */
  public Scalar<ValueKind.Int> gt(IntOperand bound) {
    return bounded(">", bound);
  }

  /**
   * {@return a reader of the decimals {@code > bound}}
   *
   * @param bound the bound, in units of the last place
   */
  public Scalar<ValueKind.Int> gt(long bound) {
    return bounded(">", Terms.literal(bound));
  }

  /**
   * {@return a reader of the decimals {@code >= bound}}
   *
   * @param bound the bound, in units of the last place
   */
  public Scalar<ValueKind.Int> ge(IntOperand bound) {
    return bounded(">=", bound);
  }

  /**
   * {@return a reader of the decimals {@code >= bound}}
   *
   * @param bound the bound, in units of the last place
   */
  public Scalar<ValueKind.Int> ge(long bound) {
    return bounded(">=", Terms.literal(bound));
  }

  /**
   * {@return a reader of the decimals in a range, {@code in low..high}}
   *
   * @param range the range, with both its bounds
   * @throws IllegalArgumentException if a bound is missing
   */
  public Scalar<ValueKind.Int> within(IntRange range) {
    if (range.bounds.low() == null || range.bounds.high() == null) {
      throw new IllegalArgumentException("a decimal in a range needs both bounds");
    }
    return new Scalar<>(
        HandleType.INT,
        (block, place, site) -> {
          body.write(block, place, site);
          block.text(" in ");
          range.bounds.write(block, place, site);
        });
  }

  private Scalar<ValueKind.Int> bounded(String operator, IntOperand bound) {
    List<Op> ops = Terms.ops(bound);
    return new Scalar<>(
        HandleType.INT,
        (block, place, site) -> {
          body.write(block, place, site);
          block.text(" " + operator + " ");
          block.expression(ops, Level.SUM, site);
        });
  }
}
