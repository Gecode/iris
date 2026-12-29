package dev.gecode.iris.build;

import java.math.BigInteger;
import java.util.List;
import org.jspecify.annotations.Nullable;

/** One operation of an expression, which is a list of them in postfix order. */
sealed interface Op {
  record IntLiteral(long value) implements Op {}

  record BigIntLiteral(BigInteger value) implements Op {}

  record FloatLiteral(double value) implements Op {}

  record StringLiteral(String value) implements Op {}

  record BoolLiteral(boolean value) implements Op {}

  /** A field, named where the expression is used. */
  record Ref(List<String> path) implements Op {}

  /** A local or an index, which one builder defines. */
  record Local(State.Definition definition) implements Op {}

  /** A parameter, by its name. */
  record Parameter(String name) implements Op {}

  /** The binder of a comprehension, and the field it runs over if its domain names one. */
  record Binder(Object identity, @Nullable List<String> domain) implements Op {}

  /** A name, or a path of names, as given. */
  record Name(String name) implements Op {}

  /** {@code -} or {@code !} before the operand. */
  record Unary(Prefix prefix) implements Op {}

  record Binary(Operator operator) implements Op {}

  /** {@code is tag} after the operand. */
  record Is(String tag) implements Op {}

  /** {@code .name} after the operand. */
  record Member(String name) implements Op {}

  /** The path from the record that the operand is to a field. */
  record Select(List<String> path) implements Op {}

  /** Pops the index and then the array. */
  record At() implements Op {}

  record Call(String function) implements Op {}

  /** Pops the body, the filter if there is one, and the domain. */
  record Comprehension(String function, Object identity, @Nullable String name, boolean filtered)
      implements Op {}

  /** A prefix operator. */
  enum Prefix {
    NEGATE("-"),
    NOT("!");

    final String text;

    Prefix(String text) {
      this.text = text;
    }
  }

  /** A binary operator with its precedence. */
  enum Operator {
    OR("||", 1),
    AND("&&", 2),
    EQUAL("==", 3),
    NOT_EQUAL("!=", 3),
    LESS("<", 3),
    AT_MOST("<=", 3),
    GREATER(">", 3),
    AT_LEAST(">=", 3),
    ADD("+", 4),
    SUBTRACT("-", 4),
    MULTIPLY("*", 5),
    DIVIDE("/", 5),
    REMAINDER("%", 5);

    final String text;
    final int precedence;

    Operator(String text, int precedence) {
      this.text = text;
      this.precedence = precedence;
    }
  }
}
