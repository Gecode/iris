package dev.gecode.iris.build;

import java.util.List;

/** One piece of the text that a builder writes. */
sealed interface Token {
  /** A new statement on a line of its own, which the call at {@code site} made. */
  record Statement(StackTraceElement site) implements Token {}

  record Text(String text) implements Token {}

  /** An expression whose references are resolved, printed at {@code level}. */
  record Expression(List<Op> ops, Level level) implements Token {}

  /** The start of a block, after which statements are indented once more. */
  record Open() implements Token {}

  /** The end of a block. An empty block takes no line of its own. */
  record Close() implements Token {}

  /**
   * The start or the end of the reader of a capture. It stands inside a pattern string, so its text
   * is escaped once more.
   */
  record InString(boolean inside) implements Token {}

  /** How tightly the operators of an expression must bind at its place. */
  enum Level {
    /** Any expression. */
    ANY(1),
    /** A sum or tighter, as the bounds of a range. */
    SUM(4),
    /** An atom. */
    ATOM(7),
    /** The count of {@code instances}: an atom that does not start with the word {@code key}. */
    COUNT(7);

    final int precedence;

    Level(int precedence) {
      this.precedence = precedence;
    }
  }
}
