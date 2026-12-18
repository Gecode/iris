package dev.gecode.iris.internal.syntax;

import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * The tree of a reader spec, with the region of each node.
 *
 * <p>The parser recognizes the whole grammar. The forms that the Java reader cannot prepare yet
 * become {@link Pending} nodes, which name the feature and the step that implements it; preparation
 * refuses the first one in source order.
 */
public final class Ast {
  private Ast() {}

  /**
   * A whole reader spec.
   *
   * @param statements its settings and statements in order
   */
  public record Program(List<Statement> statements) {}

  /** A statement of a block, or a setting at the top level. */
  public sealed interface Statement permits FieldDeclaration, Check, Pending {}

  /** A reader: what produces a value from the input. */
  public sealed interface Reader permits IntReader, RangeReader, Block, Line, Counted, Pending {
    /** {@return the region of the reader} */
    Region region();
  }

  /** An expression. */
  public sealed interface Expression
      permits IntLiteral, PathExpression, Comparison, Call, Grouped, Pending {
    /** {@return the region of the expression} */
    Region region();
  }

  /**
   * A name as written.
   *
   * @param text the name
   * @param region where it is written
   */
  public record Name(String text, Region region) {}

  /**
   * A field {@code name: reader}.
   *
   * @param name the field name
   * @param reader its reader
   */
  public record FieldDeclaration(Name name, Reader reader) implements Statement {}

  /**
   * A check {@code check condition "message"}.
   *
   * @param keyword the region of the keyword {@code check}
   * @param condition the condition
   * @param message the decoded message
   */
  public record Check(Region keyword, Expression condition, String message) implements Statement {}

  /**
   * The reader {@code int}.
   *
   * @param region the keyword
   */
  public record IntReader(Region region) implements Reader {}

  /**
   * An integer range reader, such as {@code 0..<m}.
   *
   * @param low the least value, or null if unbounded below
   * @param high the upper bound, or null if unbounded above
   * @param highExclusive whether {@code high} is excluded, as {@code ..<} writes it
   * @param region the first token through the last bound
   */
  public record RangeReader(
      @Nullable Expression low, @Nullable Expression high, boolean highExclusive, Region region)
      implements Reader {}

  /**
   * A block of statements, which reads a record.
   *
   * @param statements the statements
   * @param region the braces and what they enclose
   */
  public record Block(List<Statement> statements, Region region) implements Reader {}

  /**
   * The reader {@code line body}, which reads its body from one whole physical line.
   *
   * @param keyword the region of the keyword {@code line}
   * @param body the reader of the line's content
   * @param region the keyword through the body
   */
  public record Line(Region keyword, Reader body, Region region) implements Reader {}

  /**
   * A counted array {@code [count] element}.
   *
   * @param count the number of elements
   * @param element the reader of each element
   * @param region the opening bracket through the element reader
   */
  public record Counted(Expression count, Reader element, Region region) implements Reader {}

  /**
   * An integer literal, with a sign folded in where a minus sign precedes it directly.
   *
   * @param value the value
   * @param region the literal, with its sign
   */
  public record IntLiteral(long value, Region region) implements Expression {}

  /**
   * A dotted path such as {@code steps.machine}.
   *
   * @param names its names, at least one
   * @param region the whole path
   */
  public record PathExpression(List<Name> names, Region region) implements Expression {}

  /** A comparison operator. */
  public enum Operator {
    /** {@code ==}. */
    EQUAL,
    /** {@code !=}. */
    NOT_EQUAL,
    /** {@code <}. */
    LESS,
    /** {@code >}. */
    GREATER,
    /** {@code <=}. */
    LESS_EQUAL,
    /** {@code >=}. */
    GREATER_EQUAL;

    /** Returns whether {@code left} and {@code right} compare as the operator requires. */
    public boolean holds(long left, long right) {
      return switch (this) {
        case EQUAL -> left == right;
        case NOT_EQUAL -> left != right;
        case LESS -> left < right;
        case GREATER -> left > right;
        case LESS_EQUAL -> left <= right;
        case GREATER_EQUAL -> left >= right;
      };
    }
  }

  /**
   * A comparison {@code left op right}.
   *
   * @param left the left operand
   * @param operator the operator
   * @param operatorRegion where the operator is written
   * @param right the right operand
   * @param region the whole comparison
   */
  public record Comparison(
      Expression left, Operator operator, Region operatorRegion, Expression right, Region region)
      implements Expression {}

  /**
   * A call of a function with arguments, such as {@code distinct(xs)}.
   *
   * @param function the function name
   * @param arguments the arguments, at least one
   * @param region the whole call
   */
  public record Call(Name function, List<Expression> arguments, Region region)
      implements Expression {}

  /**
   * A parenthesized expression.
   *
   * @param inner the enclosed expression
   * @param region the parentheses and what they enclose
   */
  public record Grouped(Expression inner, Region region) implements Expression {}

  /**
   * A form that the parser recognizes but the Java reader cannot prepare yet.
   *
   * @param feature a description of the form, for the refusal
   * @param step the step that implements it
   * @param region the whole form
   */
  public record Pending(String feature, Step step, Region region)
      implements Statement, Reader, Expression {
    /** {@return the exception that refuses the form} */
    public UnsupportedOperationException refusal() {
      return step.refuse(feature);
    }
  }
}
