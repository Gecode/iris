package dev.gecode.iris.build;

/** An expression of strings. */
public sealed interface StringExpr extends OrderedExpr<StringExpr>, StringOperand
    permits StringField, StringParam, Terms.StringTerm {
  /**
   * {@return {@code this < other}}
   *
   * @param other the right operand
   */
  default BoolExpr lt(StringOperand other) {
    return Terms.test(this, other, Op.Operator.LESS);
  }

  /**
   * {@return {@code this < other}}
   *
   * @param other the right operand
   */
  default BoolExpr lt(String other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.LESS);
  }

  /**
   * {@return {@code this <= other}}
   *
   * @param other the right operand
   */
  default BoolExpr le(StringOperand other) {
    return Terms.test(this, other, Op.Operator.AT_MOST);
  }

  /**
   * {@return {@code this <= other}}
   *
   * @param other the right operand
   */
  default BoolExpr le(String other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.AT_MOST);
  }

  /**
   * {@return {@code this > other}}
   *
   * @param other the right operand
   */
  default BoolExpr gt(StringOperand other) {
    return Terms.test(this, other, Op.Operator.GREATER);
  }

  /**
   * {@return {@code this > other}}
   *
   * @param other the right operand
   */
  default BoolExpr gt(String other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.GREATER);
  }

  /**
   * {@return {@code this >= other}}
   *
   * @param other the right operand
   */
  default BoolExpr ge(StringOperand other) {
    return Terms.test(this, other, Op.Operator.AT_LEAST);
  }

  /**
   * {@return {@code this >= other}}
   *
   * @param other the right operand
   */
  default BoolExpr ge(String other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.AT_LEAST);
  }

  /**
   * {@return {@code this == other}}
   *
   * @param other the right operand
   */
  default BoolExpr eq(StringOperand other) {
    return Terms.test(this, other, Op.Operator.EQUAL);
  }

  /**
   * {@return {@code this == other}}
   *
   * @param other the right operand
   */
  default BoolExpr eq(String other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.EQUAL);
  }

  /**
   * {@return {@code this != other}}
   *
   * @param other the right operand
   */
  default BoolExpr ne(StringOperand other) {
    return Terms.test(this, other, Op.Operator.NOT_EQUAL);
  }

  /**
   * {@return {@code this != other}}
   *
   * @param other the right operand
   */
  default BoolExpr ne(String other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.NOT_EQUAL);
  }
}
