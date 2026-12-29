package dev.gecode.iris.build;

/**
 * An expression in a reader spec. Handles, parameters, locals, indices and binders are expressions.
 *
 * <p>Its Java type gives the value type, so that an integer never meets a float, and no more: an
 * array of integers is an {@link IntExpr} too. The language checks the rest when {@link
 * Builder#build} parses the text.
 *
 * @param <S> the type of the expression, such as {@link IntExpr}
 */
public sealed interface Expr<S> extends Operand
    permits OrderedExpr, BoolExpr, RecordExpr, FieldExpr, Terms.Term {
  /**
   * {@return {@code this[index]}: an element of an array, a row of a matrix or an instance of a
   * repeated record}
   *
   * @param index the index, counted from 0
   */
  default S at(IntOperand index) {
    return Terms.at(this, Terms.ops(index));
  }

  /**
   * {@return {@code this[index]}: an element of an array, a row of a matrix or an instance of a
   * repeated record}
   *
   * @param index the index, counted from 0
   */
  default S at(long index) {
    return Terms.at(this, Terms.ops(Terms.literal(index)));
  }

  /** {@return the same expression with its value type left open} */
  default DynExpr dynamic() {
    return Terms.dynamic(this);
  }
}
