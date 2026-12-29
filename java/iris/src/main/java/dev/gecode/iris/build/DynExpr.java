package dev.gecode.iris.build;

/**
 * An expression whose value type is open: the language checks it, and not the Java compiler. Every
 * operand accepts one.
 */
public sealed interface DynExpr
    extends NumericExpr<DynExpr>,
        IntOperand,
        BigIntOperand,
        FloatOperand,
        StringOperand,
        BoolOperand
    permits DynField, Terms.DynTerm {
  /**
   * {@return {@code this is tag}: whether a variant has this tag}
   *
   * @param tag the tag of an arm
   */
  default BoolExpr is(String tag) {
    return Terms.is(this, tag);
  }

  /**
   * Selects the field of a handle from this record. The text has the path from this record to the
   * field, so {@code job.get(machine)} is {@code job.steps.machine} if {@code job} is an element of
   * {@code jobs} and {@code machine} is {@code jobs.steps.machine}.
   *
   * @param <S> the type of the field's expressions
   * @param field the handle of a field below this record
   * @return the field, or an array of it if there are arrays on the way
   */
  default <S> S get(FieldExpr<S> field) {
    return Terms.select(this, field);
  }

  /**
   * Selects a field that has no handle here.
   *
   * @param name the name of the field, or a path of names with points between them
   * @return the field
   */
  default DynExpr member(String name) {
    return Terms.member(this, name);
  }

  /** {@return this expression as one of integers, which the language checks} */
  default IntExpr asInt() {
    return Terms.asInt(this);
  }

  /** {@return this expression as one of big integers, which the language checks} */
  default BigIntExpr asBigInt() {
    return Terms.asBigInt(this);
  }

  /** {@return this expression as one of floats, which the language checks} */
  default FloatExpr asFloat() {
    return Terms.asFloat(this);
  }

  /** {@return this expression as one of booleans, which the language checks} */
  default BoolExpr asBool() {
    return Terms.asBool(this);
  }

  /** {@return this expression as one of strings, which the language checks} */
  default StringExpr asString() {
    return Terms.asString(this);
  }

  /** {@return this expression as one of records or variants, which the language checks} */
  default RecordExpr asRecord() {
    return Terms.asRecord(this);
  }

  /**
   * {@return {@code this + other}}
   *
   * @param other the right operand
   */
  default DynExpr plus(Expr<?> other) {
    return Terms.like(this, other, Op.Operator.ADD);
  }

  /**
   * {@return {@code this + other}}
   *
   * @param other the right operand
   */
  default DynExpr plus(long other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.ADD);
  }

  /**
   * {@return {@code this + other}}
   *
   * @param other the right operand
   */
  default DynExpr plus(double other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.ADD);
  }

  /**
   * {@return {@code this - other}}
   *
   * @param other the right operand
   */
  default DynExpr minus(Expr<?> other) {
    return Terms.like(this, other, Op.Operator.SUBTRACT);
  }

  /**
   * {@return {@code this - other}}
   *
   * @param other the right operand
   */
  default DynExpr minus(long other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.SUBTRACT);
  }

  /**
   * {@return {@code this - other}}
   *
   * @param other the right operand
   */
  default DynExpr minus(double other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.SUBTRACT);
  }

  /**
   * {@return {@code this * other}}
   *
   * @param other the right operand
   */
  default DynExpr times(Expr<?> other) {
    return Terms.like(this, other, Op.Operator.MULTIPLY);
  }

  /**
   * {@return {@code this * other}}
   *
   * @param other the right operand
   */
  default DynExpr times(long other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.MULTIPLY);
  }

  /**
   * {@return {@code this * other}}
   *
   * @param other the right operand
   */
  default DynExpr times(double other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.MULTIPLY);
  }

  /**
   * {@return {@code this / other}}
   *
   * @param other the right operand
   */
  default DynExpr div(Expr<?> other) {
    return Terms.like(this, other, Op.Operator.DIVIDE);
  }

  /**
   * {@return {@code this / other}}
   *
   * @param other the right operand
   */
  default DynExpr div(long other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.DIVIDE);
  }

  /**
   * {@return {@code this / other}}
   *
   * @param other the right operand
   */
  default DynExpr div(double other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.DIVIDE);
  }

  /**
   * {@return {@code this % other}}
   *
   * @param other the right operand
   */
  default DynExpr rem(Expr<?> other) {
    return Terms.like(this, other, Op.Operator.REMAINDER);
  }

  /**
   * {@return {@code this % other}}
   *
   * @param other the right operand
   */
  default DynExpr rem(long other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.REMAINDER);
  }

  /**
   * {@return {@code this % other}}
   *
   * @param other the right operand
   */
  default DynExpr rem(double other) {
    return Terms.like(this, Terms.literal(other), Op.Operator.REMAINDER);
  }

  /**
   * {@return {@code this < other}}
   *
   * @param other the right operand
   */
  default BoolExpr lt(Expr<?> other) {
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
   * {@return {@code this < other}}
   *
   * @param other the right operand
   */
  default BoolExpr lt(double other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.LESS);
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
  default BoolExpr le(Expr<?> other) {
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
   * {@return {@code this <= other}}
   *
   * @param other the right operand
   */
  default BoolExpr le(double other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.AT_MOST);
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
  default BoolExpr gt(Expr<?> other) {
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
   * {@return {@code this > other}}
   *
   * @param other the right operand
   */
  default BoolExpr gt(double other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.GREATER);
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
  default BoolExpr ge(Expr<?> other) {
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
   * {@return {@code this >= other}}
   *
   * @param other the right operand
   */
  default BoolExpr ge(double other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.AT_LEAST);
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
  default BoolExpr eq(Expr<?> other) {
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
   * {@return {@code this == other}}
   *
   * @param other the right operand
   */
  default BoolExpr eq(double other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.EQUAL);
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
   * {@return {@code this == other}}
   *
   * @param other the right operand
   */
  default BoolExpr eq(boolean other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.EQUAL);
  }

  /**
   * {@return {@code this != other}}
   *
   * @param other the right operand
   */
  default BoolExpr ne(Expr<?> other) {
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

  /**
   * {@return {@code this != other}}
   *
   * @param other the right operand
   */
  default BoolExpr ne(double other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.NOT_EQUAL);
  }

  /**
   * {@return {@code this != other}}
   *
   * @param other the right operand
   */
  default BoolExpr ne(String other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.NOT_EQUAL);
  }

  /**
   * {@return {@code this != other}}
   *
   * @param other the right operand
   */
  default BoolExpr ne(boolean other) {
    return Terms.test(this, Terms.literal(other), Op.Operator.NOT_EQUAL);
  }

  /**
   * {@return {@code this && other}}
   *
   * @param other the right operand
   */
  default DynExpr and(Expr<?> other) {
    return Terms.like(this, other, Op.Operator.AND);
  }

  /**
   * {@return {@code this || other}}
   *
   * @param other the right operand
   */
  default DynExpr or(Expr<?> other) {
    return Terms.like(this, other, Op.Operator.OR);
  }

  /** {@return {@code -this}} */
  default DynExpr neg() {
    return Terms.unary(this, Op.Prefix.NEGATE);
  }

  /** {@return {@code !this}} */
  default DynExpr not() {
    return Terms.unary(this, Op.Prefix.NOT);
  }
}
