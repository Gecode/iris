package dev.gecode.iris.build;

import dev.gecode.iris.build.Token.Level;
import java.util.List;

/** A reader of integers written as digits: {@code int}, or a range. */
public sealed class IntScalar extends Scalar<ValueKind.Int> permits IntRange {
  IntScalar(Body body) {
    super(HandleType.INT, body);
  }

  /**
   * {@return a reader of the integer less {@code offset}, {@code int subtract offset}}
   *
   * @param offset what to subtract, such as 1 for indices that a file counts from 1
   */
  public Scalar<ValueKind.Int> subtract(IntOperand offset) {
    List<Op> ops = Terms.ops(offset);
    return new Scalar<>(
        HandleType.INT,
        (block, place, site) -> {
          body.write(block, place, site);
          block.text(" subtract ");
          block.expression(ops, Level.ATOM, site);
        });
  }

  /**
   * {@return a reader of the integer less {@code offset}, {@code int subtract offset}}
   *
   * @param offset what to subtract, such as 1 for indices that a file counts from 1
   */
  public Scalar<ValueKind.Int> subtract(long offset) {
    return subtract(Terms.literal(offset));
  }
}
