package dev.gecode.iris.internal.syntax;

import dev.gecode.iris.ResourceStopException;
import dev.gecode.iris.internal.syntax.Ast.Expression;

/**
 * The bound on how deep a reader spec nests, which the readers of every language share: no reader
 * and no expression stands inside more than {@link #MAX} levels.
 *
 * <p>A level is a reader, a branch, an arm of {@code sections}, or the block of a {@code line}
 * statement, of {@code keyed} rows and of {@code instances}, and in an expression each pair of
 * parentheses, operator, call, field access and subscript. {@code conformance/README.md} has the
 * whole list. The parser counts the levels of the text, and preparation counts those around each
 * use of a named reader too. Deeper nesting is a resource stop, so that no work on the tree
 * recurses deeper.
 */
public final class Nesting {
  /** The most levels around a reader or expression. */
  public static final int MAX = 256;

  private Nesting() {}

  /** Stops if a reader or an expression without operands may not stand inside {@code levels}. */
  public static void check(int levels) {
    check(levels, 1);
  }

  /** Stops if an expression of {@code height} may not stand inside {@code levels}. */
  public static void check(int levels, int height) {
    if (levels + height > MAX + 1) {
      throw new ResourceStopException(
          "the reader spec nests too deeply, beyond " + MAX + " levels");
    }
  }

  /**
   * Returns the height of {@code expression}, which is 1 for a name or a literal without a sign and
   * otherwise one more than that of its highest operand.
   */
  public static int height(Expression expression) {
    return switch (expression) {
      case Ast.IntLiteral(long value, boolean signed, var region) -> signed ? 2 : 1;
      case Ast.BigLiteral(var value, boolean signed, var region) -> signed ? 2 : 1;
      case Ast.FloatLiteral(String text, double value, var region) -> text.startsWith("-") ? 2 : 1;
      case Ast.StringLiteral string -> 1;
      case Ast.BoolLiteral bool -> 1;
      case Ast.Path path -> height(path);
      case Ast.Comparison comparison -> above(comparison.left(), comparison.right());
      case Ast.TagTest test -> height(test.operand()) + 1;
      case Ast.Arithmetic arithmetic -> above(arithmetic.left(), arithmetic.right());
      case Ast.Logical logical -> above(logical.left(), logical.right());
      case Ast.Negation negation -> height(negation.operand()) + 1;
      case Ast.Not not -> height(not.operand()) + 1;
      case Ast.Call call -> {
        int highest = 0;
        for (Expression argument : call.arguments()) {
          highest = Math.max(highest, height(argument));
        }
        yield highest + 1;
      }
      case Ast.Aggregate aggregate -> {
        int height = above(aggregate.collection(), aggregate.body());
        Expression filter = aggregate.filter();
        yield filter == null ? height : Math.max(height, height(filter) + 1);
      }
      case Ast.Grouped grouped -> height(grouped.inner()) + 1;
    };
  }

  private static int above(Expression left, Expression right) {
    return Math.max(height(left), height(right)) + 1;
  }

  /** Returns the height of {@code path}, in which each selector stands around those before it. */
  private static int height(Ast.Path path) {
    int height = 1;
    for (Ast.Selector selector : path.selectors()) {
      height++;
      if (selector instanceof Ast.Subscript subscript) {
        height = Math.max(height, height(subscript.index()) + 1);
      }
    }
    return height;
  }
}
