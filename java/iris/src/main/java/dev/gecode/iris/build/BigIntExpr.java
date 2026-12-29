package dev.gecode.iris.build;

import java.math.BigInteger;

/** An expression of integers of any size. A {@code long} operand is written as a big integer. */
public sealed interface BigIntExpr extends NumericExpr<BigIntExpr>, BigIntOperand
    permits BigIntField, BigIntMatrixField, BigIntParam, Terms.BigIntTerm {
  /**
   * {@return {@code this + other}}
   *
   * @param other the right operand
   */
  default BigIntExpr plus(BigIntOperand other) {
    return Terms.like(this, other, Op.Operator.ADD);
  }

  /**
   * {@return {@code this + other}}
   *
   * @param other the right operand
   */
  default BigIntExpr plus(BigInteger other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.ADD);
  }

  /**
   * {@return {@code this + other}}
   *
   * @param other the right operand
   */
  default BigIntExpr plus(long other) {
    return Terms.like(this, Terms.literal(BigInteger.valueOf(other)), Op.Operator.ADD);
  }

  /**
   * {@return {@code this - other}}
   *
   * @param other the right operand
   */
  default BigIntExpr minus(BigIntOperand other) {
    return Terms.like(this, other, Op.Operator.SUBTRACT);
  }

  /**
   * {@return {@code this - other}}
   *
   * @param other the right operand
   */
  default BigIntExpr minus(BigInteger other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.SUBTRACT);
  }

  /**
   * {@return {@code this - other}}
   *
   * @param other the right operand
   */
  default BigIntExpr minus(long other) {
    return Terms.like(this, Terms.literal(BigInteger.valueOf(other)), Op.Operator.SUBTRACT);
  }

  /**
   * {@return {@code this < other}}
   *
   * @param other the right operand
   */
  default BoolExpr lt(BigIntOperand other) {
    return Terms.test(this, other, Op.Operator.LESS);
  }

  /**
   * {@return {@code this < other}}
   *
   * @param other the right operand
   */
  default BoolExpr lt(BigInteger other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.LESS);
  }

  /**
   * {@return {@code this < other}}
   *
   * @param other the right operand
   */
  default BoolExpr lt(long other) {
    return Terms.test(this, Terms.literal(BigInteger.valueOf(other)), Op.Operator.LESS);
  }

  /**
   * {@return {@code this <= other}}
   *
   * @param other the right operand
   */
  default BoolExpr le(BigIntOperand other) {
    return Terms.test(this, other, Op.Operator.AT_MOST);
  }

  /**
   * {@return {@code this <= other}}
   *
   * @param other the right operand
   */
  default BoolExpr le(BigInteger other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.AT_MOST);
  }

  /**
   * {@return {@code this <= other}}
   *
   * @param other the right operand
   */
  default BoolExpr le(long other) {
    return Terms.test(this, Terms.literal(BigInteger.valueOf(other)), Op.Operator.AT_MOST);
  }

  /**
   * {@return {@code this > other}}
   *
   * @param other the right operand
   */
  default BoolExpr gt(BigIntOperand other) {
    return Terms.test(this, other, Op.Operator.GREATER);
  }

  /**
   * {@return {@code this > other}}
   *
   * @param other the right operand
   */
  default BoolExpr gt(BigInteger other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.GREATER);
  }

  /**
   * {@return {@code this > other}}
   *
   * @param other the right operand
   */
  default BoolExpr gt(long other) {
    return Terms.test(this, Terms.literal(BigInteger.valueOf(other)), Op.Operator.GREATER);
  }

  /**
   * {@return {@code this >= other}}
   *
   * @param other the right operand
   */
  default BoolExpr ge(BigIntOperand other) {
    return Terms.test(this, other, Op.Operator.AT_LEAST);
  }

  /**
   * {@return {@code this >= other}}
   *
   * @param other the right operand
   */
  default BoolExpr ge(BigInteger other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.AT_LEAST);
  }

  /**
   * {@return {@code this >= other}}
   *
   * @param other the right operand
   */
  default BoolExpr ge(long other) {
    return Terms.test(this, Terms.literal(BigInteger.valueOf(other)), Op.Operator.AT_LEAST);
  }

  /**
   * {@return {@code this == other}}
   *
   * @param other the right operand
   */
  default BoolExpr eq(BigIntOperand other) {
    return Terms.test(this, other, Op.Operator.EQUAL);
  }

  /**
   * {@return {@code this == other}}
   *
   * @param other the right operand
   */
  default BoolExpr eq(BigInteger other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.EQUAL);
  }

  /**
   * {@return {@code this == other}}
   *
   * @param other the right operand
   */
  default BoolExpr eq(long other) {
    return Terms.test(this, Terms.literal(BigInteger.valueOf(other)), Op.Operator.EQUAL);
  }

  /**
   * {@return {@code this != other}}
   *
   * @param other the right operand
   */
  default BoolExpr ne(BigIntOperand other) {
    return Terms.test(this, other, Op.Operator.NOT_EQUAL);
  }

  /**
   * {@return {@code this != other}}
   *
   * @param other the right operand
   */
  default BoolExpr ne(BigInteger other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.NOT_EQUAL);
  }

  /**
   * {@return {@code this != other}}
   *
   * @param other the right operand
   */
  default BoolExpr ne(long other) {
    return Terms.test(this, Terms.literal(BigInteger.valueOf(other)), Op.Operator.NOT_EQUAL);
  }

  /** {@return {@code -this}} */
  default BigIntExpr neg() {
    return Terms.unary(this, Op.Prefix.NEGATE);
  }
}
