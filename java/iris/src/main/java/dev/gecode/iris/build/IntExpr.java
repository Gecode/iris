package dev.gecode.iris.build;

/** An expression of signed 64-bit integers. */
public sealed interface IntExpr extends NumericExpr<IntExpr>, IntOperand
    permits IntField, IntMatrixField, IntParam, Terms.IntTerm {
  /**
   * {@return {@code this + other}}
   *
   * @param other the right operand
   */
  default IntExpr plus(IntOperand other) {
    return Terms.like(this, other, Op.Operator.ADD);
  }

  /**
   * {@return {@code this + other}}
   *
   * @param other the right operand
   */
  default IntExpr plus(long other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.ADD);
  }

  /**
   * {@return {@code this - other}}
   *
   * @param other the right operand
   */
  default IntExpr minus(IntOperand other) {
    return Terms.like(this, other, Op.Operator.SUBTRACT);
  }

  /**
   * {@return {@code this - other}}
   *
   * @param other the right operand
   */
  default IntExpr minus(long other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.SUBTRACT);
  }

  /**
   * {@return {@code this * other}}
   *
   * @param other the right operand
   */
  default IntExpr times(IntOperand other) {
    return Terms.like(this, other, Op.Operator.MULTIPLY);
  }

  /**
   * {@return {@code this * other}}
   *
   * @param other the right operand
   */
  default IntExpr times(long other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.MULTIPLY);
  }

  /**
   * {@return {@code this / other}}
   *
   * @param other the right operand
   */
  default IntExpr div(IntOperand other) {
    return Terms.like(this, other, Op.Operator.DIVIDE);
  }

  /**
   * {@return {@code this / other}}
   *
   * @param other the right operand
   */
  default IntExpr div(long other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.DIVIDE);
  }

  /**
   * {@return {@code this % other}}
   *
   * @param other the right operand
   */
  default IntExpr rem(IntOperand other) {
    return Terms.like(this, other, Op.Operator.REMAINDER);
  }

  /**
   * {@return {@code this % other}}
   *
   * @param other the right operand
   */
  default IntExpr rem(long other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.REMAINDER);
  }

  /**
   * {@return {@code this < other}}
   *
   * @param other the right operand
   */
  default BoolExpr lt(IntOperand other) {
    return Terms.test(this, other, Op.Operator.LESS);
  }

  /**
   * {@return {@code this < other}}
   *
   * @param other the right operand
   */
  default BoolExpr lt(long other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.LESS);
  }

  /**
   * {@return {@code this <= other}}
   *
   * @param other the right operand
   */
  default BoolExpr le(IntOperand other) {
    return Terms.test(this, other, Op.Operator.AT_MOST);
  }

  /**
   * {@return {@code this <= other}}
   *
   * @param other the right operand
   */
  default BoolExpr le(long other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.AT_MOST);
  }

  /**
   * {@return {@code this > other}}
   *
   * @param other the right operand
   */
  default BoolExpr gt(IntOperand other) {
    return Terms.test(this, other, Op.Operator.GREATER);
  }

  /**
   * {@return {@code this > other}}
   *
   * @param other the right operand
   */
  default BoolExpr gt(long other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.GREATER);
  }

  /**
   * {@return {@code this >= other}}
   *
   * @param other the right operand
   */
  default BoolExpr ge(IntOperand other) {
    return Terms.test(this, other, Op.Operator.AT_LEAST);
  }

  /**
   * {@return {@code this >= other}}
   *
   * @param other the right operand
   */
  default BoolExpr ge(long other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.AT_LEAST);
  }

  /**
   * {@return {@code this == other}}
   *
   * @param other the right operand
   */
  default BoolExpr eq(IntOperand other) {
    return Terms.test(this, other, Op.Operator.EQUAL);
  }

  /**
   * {@return {@code this == other}}
   *
   * @param other the right operand
   */
  default BoolExpr eq(long other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.EQUAL);
  }

  /**
   * {@return {@code this != other}}
   *
   * @param other the right operand
   */
  default BoolExpr ne(IntOperand other) {
    return Terms.test(this, other, Op.Operator.NOT_EQUAL);
  }

  /**
   * {@return {@code this != other}}
   *
   * @param other the right operand
   */
  default BoolExpr ne(long other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.NOT_EQUAL);
  }

  /** {@return {@code -this}} */
  default IntExpr neg() {
    return Terms.unary(this, Op.Prefix.NEGATE);
  }
}
