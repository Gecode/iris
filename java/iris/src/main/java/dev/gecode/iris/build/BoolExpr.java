package dev.gecode.iris.build;

/** An expression of booleans. */
public sealed interface BoolExpr extends Expr<BoolExpr>, BoolOperand
    permits BoolField, Terms.BoolTerm {
  /**
   * {@return {@code this && other}}
   *
   * @param other the right operand
   */
  default BoolExpr and(BoolOperand other) {
    return Terms.like(this, other, Op.Operator.AND);
  }

  /**
   * {@return {@code this || other}}
   *
   * @param other the right operand
   */
  default BoolExpr or(BoolOperand other) {
    return Terms.like(this, other, Op.Operator.OR);
  }

  /**
   * {@return {@code this == other}}
   *
   * @param other the right operand
   */
  default BoolExpr eq(BoolOperand other) {
    return Terms.like(this, other, Op.Operator.EQUAL);
  }

  /**
   * {@return {@code this != other}}
   *
   * @param other the right operand
   */
  default BoolExpr ne(BoolOperand other) {
    return Terms.like(this, other, Op.Operator.NOT_EQUAL);
  }

  /** {@return {@code !this}} */
  default BoolExpr not() {
    return Terms.unary(this, Op.Prefix.NOT);
  }
}
