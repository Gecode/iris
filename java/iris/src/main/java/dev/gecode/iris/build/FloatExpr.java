package dev.gecode.iris.build;

/** An expression of binary64 numbers. */
public sealed interface FloatExpr extends NumericExpr<FloatExpr>, FloatOperand
    permits FloatField, FloatMatrixField, FloatParam, Terms.FloatTerm {
  /**
   * {@return {@code this + other}}
   *
   * @param other the right operand
   */
  default FloatExpr plus(FloatOperand other) {
    return Terms.like(this, other, Op.Operator.ADD);
  }

  /**
   * {@return {@code this + other}}
   *
   * @param other the right operand
   */
  default FloatExpr plus(double other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.ADD);
  }

  /**
   * {@return {@code this - other}}
   *
   * @param other the right operand
   */
  default FloatExpr minus(FloatOperand other) {
    return Terms.like(this, other, Op.Operator.SUBTRACT);
  }

  /**
   * {@return {@code this - other}}
   *
   * @param other the right operand
   */
  default FloatExpr minus(double other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.SUBTRACT);
  }

  /**
   * {@return {@code this * other}}
   *
   * @param other the right operand
   */
  default FloatExpr times(FloatOperand other) {
    return Terms.like(this, other, Op.Operator.MULTIPLY);
  }

  /**
   * {@return {@code this * other}}
   *
   * @param other the right operand
   */
  default FloatExpr times(double other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.MULTIPLY);
  }

  /**
   * {@return {@code this / other}}
   *
   * @param other the right operand
   */
  default FloatExpr div(FloatOperand other) {
    return Terms.like(this, other, Op.Operator.DIVIDE);
  }

  /**
   * {@return {@code this / other}}
   *
   * @param other the right operand
   */
  default FloatExpr div(double other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.DIVIDE);
  }

  /**
   * {@return {@code this < other}}
   *
   * @param other the right operand
   */
  default BoolExpr lt(FloatOperand other) {
    return Terms.test(this, other, Op.Operator.LESS);
  }

  /**
   * {@return {@code this < other}}
   *
   * @param other the right operand
   */
  default BoolExpr lt(double other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.LESS);
  }

  /**
   * {@return {@code this <= other}}
   *
   * @param other the right operand
   */
  default BoolExpr le(FloatOperand other) {
    return Terms.test(this, other, Op.Operator.AT_MOST);
  }

  /**
   * {@return {@code this <= other}}
   *
   * @param other the right operand
   */
  default BoolExpr le(double other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.AT_MOST);
  }

  /**
   * {@return {@code this > other}}
   *
   * @param other the right operand
   */
  default BoolExpr gt(FloatOperand other) {
    return Terms.test(this, other, Op.Operator.GREATER);
  }

  /**
   * {@return {@code this > other}}
   *
   * @param other the right operand
   */
  default BoolExpr gt(double other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.GREATER);
  }

  /**
   * {@return {@code this >= other}}
   *
   * @param other the right operand
   */
  default BoolExpr ge(FloatOperand other) {
    return Terms.test(this, other, Op.Operator.AT_LEAST);
  }

  /**
   * {@return {@code this >= other}}
   *
   * @param other the right operand
   */
  default BoolExpr ge(double other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.AT_LEAST);
  }

  /**
   * {@return {@code this == other}}
   *
   * @param other the right operand
   */
  default BoolExpr eq(FloatOperand other) {
    return Terms.test(this, other, Op.Operator.EQUAL);
  }

  /**
   * {@return {@code this == other}}
   *
   * @param other the right operand
   */
  default BoolExpr eq(double other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.EQUAL);
  }

  /**
   * {@return {@code this != other}}
   *
   * @param other the right operand
   */
  default BoolExpr ne(FloatOperand other) {
    return Terms.test(this, other, Op.Operator.NOT_EQUAL);
  }

  /**
   * {@return {@code this != other}}
   *
   * @param other the right operand
   */
  default BoolExpr ne(double other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.NOT_EQUAL);
  }

  /** {@return {@code -this}} */
  default FloatExpr neg() {
    return Terms.unary(this, Op.Prefix.NEGATE);
  }
}
