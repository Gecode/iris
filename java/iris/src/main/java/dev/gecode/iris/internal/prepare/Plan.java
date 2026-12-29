package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.Region;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * The immutable plan of a prepared reader spec: what each statement reads, where it stores the
 * values, and the expressions of its counts, bounds, values and checks, all resolved and typed
 * once.
 *
 * <p>Each block reads a record at a depth: the root at depth 0, and a block nested in another one
 * level deeper. While a block runs, the reader keeps the row of its record and the length of its
 * result path at that depth, which is all a reference to one of its fields needs. Local values,
 * iteration indices and expression binders live in slots, which hold an int, bool or string scalar,
 * or the shape and row of a record or array.
 */
@SuppressWarnings("ArrayRecordComponent") // The plan is immutable once prepared; no one copies it.
public final class Plan {
  private Plan() {}

  /** Returns the type of {@code expression}. */
  public static Type type(Expr expression) {
    return switch (expression) {
      case Const constant -> constant.type();
      case Load load -> load.type();
      case Compare compare -> Type.Scalar.BOOL;
      case Arith arith -> Type.Scalar.INT;
      case Negate negate -> Type.Scalar.INT;
      case Logic logic -> Type.Scalar.BOOL;
      case Not not -> Type.Scalar.BOOL;
      case Size size -> Type.Scalar.INT;
      case Distinct distinct -> Type.Scalar.BOOL;
      case Sum sum -> Type.Scalar.INT;
      case Extremum extremum -> extremum.type();
      case Fold fold -> fold.kind() == FoldKind.SUM ? Type.Scalar.INT : Type.Scalar.BOOL;
    };
  }

  /** Returns the scalar type of {@code expression}, or null for a record or array. */
  public static Type.@Nullable Scalar scalar(Expr expression) {
    return type(expression).scalar();
  }

  /** A statement of a block. */
  public sealed interface Action
      permits ReadField, Compute, Local, Check, Expect, LineOf, SkipBlankLines, Run {}

  /**
   * Reads a field into the current record, or a value to discard.
   *
   * @param name the field name, or null for {@code _}, which adds nothing to a result path
   * @param reader its reader
   */
  public record ReadField(@Nullable String name, Reader reader) implements Action {}

  /**
   * Computes a scalar field of the current record.
   *
   * @param name the field name
   * @param value its expression
   * @param column the column of its values
   */
  public record Compute(String name, Expr value, int column) implements Action {}

  /**
   * Computes a local value.
   *
   * @param name the local name, which evaluation errors name
   * @param value its expression
   * @param slot the slot of its value
   */
  public record Local(String name, Expr value, int slot) implements Action {}

  /**
   * Checks a condition.
   *
   * @param keyword the region of the keyword {@code check}
   * @param condition the condition, a bool
   * @param at the path that locates a failure, or null for the witness of the condition
   * @param message the message of a failure
   */
  public record Check(Region keyword, Expr condition, @Nullable Load at, String message)
      implements Action {}

  /**
   * Consumes one token equal to {@code token}.
   *
   * @param literal the region of the quoted string
   * @param token the token's UTF-8 bytes
   */
  public record Expect(Region literal, byte[] token) implements Action {}

  /**
   * Reads one line of one or more copies of one scalar.
   *
   * @param keyword the keyword {@code line}
   * @param literal the region of the quoted scalar
   * @param symbol the scalar's UTF-8 bytes
   */
  public record LineOf(Region keyword, Region literal, byte[] symbol) implements Action {}

  /**
   * Consumes the blank lines at the next line boundary.
   *
   * @param keyword the keyword {@code skip}
   */
  public record SkipBlankLines(Region keyword) implements Action {}

  /**
   * Runs a reader whose fields belong to the current record: a standalone pattern or bare line
   * block.
   *
   * @param reader the reader
   */
  public record Run(Reader reader) implements Action {}

  /** A reader. */
  public sealed interface Reader permits Scalar, Block, Line, PatternLine, Repeat, Matrix {}

  /** What a scalar reader converts. */
  public enum ScalarKind {
    /** An int token. */
    INT,
    /** Any token, as a string. */
    WORD,
    /** The rest of the bounded line, without its outer spaces and tabs. */
    REST,
    /** The whole bounded line. */
    RAW
  }

  /**
   * Reads a scalar.
   *
   * @param kind what it converts
   * @param column the column of its values, or -1 for a count, which is not stored
   * @param low the least int, or null if unbounded below
   * @param high the upper bound, or null if unbounded above
   * @param highExclusive whether {@code high} is excluded
   * @param adjustment what to subtract from the value, or null
   * @param region the region of the scalar reader, which input errors report
   */
  public record Scalar(
      ScalarKind kind,
      int column,
      @Nullable Expr low,
      @Nullable Expr high,
      boolean highExclusive,
      @Nullable Adjustment adjustment,
      Region region)
      implements Reader {
    /** {@return whether it reads the whole bounded line, or the rest of it} */
    public boolean readsLine() {
      return kind == ScalarKind.REST || kind == ScalarKind.RAW;
    }
  }

  /**
   * An int to subtract from each value of an int reader.
   *
   * @param amount the int
   * @param keyword the keyword {@code subtract}, which an overflow reports
   */
  public record Adjustment(Expr amount, Region keyword) {}

  /**
   * Reads a record by running statements.
   *
   * @param actions the statements
   * @param depth the depth of the record
   * @param starts the start column of the record, or -1 for a bare line block's
   */
  public record Block(List<Action> actions, int depth, int starts) implements Reader {}

  /**
   * Reads its body from one physical line.
   *
   * @param keyword the region of the keyword {@code line}
   * @param body the reader of the line's content
   */
  public record Line(Region keyword, Reader body) implements Reader {}

  /**
   * Reads one physical line by a pattern, storing its captures as fields of a record.
   *
   * @param keyword the region of the keyword {@code line}
   * @param literal the region of the quoted pattern
   * @param parts the parts of the pattern
   * @param depth the depth of the record of the captures
   * @param starts the start column of that record, or -1 for a standalone pattern
   */
  public record PatternLine(Region keyword, Region literal, List<Part> parts, int depth, int starts)
      implements Reader {}

  /** A part of a pattern. */
  public sealed interface Part permits Fixed, Blank, Capture {}

  /**
   * Literal text.
   *
   * @param text its UTF-8 bytes
   */
  public record Fixed(byte[] text) implements Part {}

  /**
   * A run of blanks in the pattern, which matches one or more horizontal blanks.
   *
   * @param optional whether zero blanks also match, beside a literal colon
   * @param beforeRest whether a final {@code rest} capture follows, before which zero blanks match
   *     at the end of the line
   */
  public record Blank(boolean optional, boolean beforeRest) implements Part {}

  /**
   * A capture.
   *
   * @param name the field name, or null for {@code _}
   * @param reader its scalar reader
   * @param delimiter the UTF-8 bytes of the scalar that ends the capture's token besides a blank,
   *     or null
   */
  public record Capture(@Nullable String name, Scalar reader, byte @Nullable [] delimiter)
      implements Part {}

  /**
   * Reads an array.
   *
   * @param count how many elements it reads
   * @param offsets the column of the array's offsets
   * @param element the reader of each element
   * @param index the slot of the iteration index, or -1
   * @param starts the start column of the array, or -1
   */
  public record Repeat(Count count, int offsets, Reader element, int index, int starts)
      implements Reader {}

  /**
   * Reads a matrix.
   *
   * @param rows the number of rows, an int
   * @param columns the number of columns, an int
   * @param boundary how rows relate to physical lines
   * @param keyword the keyword {@code strict} or {@code wrapped}, or null for free rows
   * @param cell the reader of each cell
   * @param shape where the matrix is stored
   */
  public record Matrix(
      Times rows,
      Times columns,
      Ast.Rows boundary,
      @Nullable Region keyword,
      Scalar cell,
      Shape.MatrixShape shape)
      implements Reader {}

  /** How many elements an array reads. */
  public sealed interface Count permits Times, ReadCount, Open, UntilBlank, UntilSentinel {}

  /**
   * A count to evaluate.
   *
   * @param count the count, an int
   * @param region the count expression
   */
  public record Times(Expr count, Region region) implements Count {}

  /**
   * A count to read.
   *
   * @param count the reader of the count, which stores nothing
   */
  public record ReadCount(Scalar count) implements Count {}

  /**
   * Elements up to the end of the current input.
   *
   * @param brackets the empty brackets
   * @param line the keyword that starts the line of each element, or null if elements start with a
   *     token
   */
  public record Open(Region brackets, @Nullable Region line) implements Count {}

  /**
   * Whole-line elements up to a blank line.
   *
   * @param until the keyword {@code until}
   * @param orEof whether the logical end also ends the array
   */
  public record UntilBlank(Region until, boolean orEof) implements Count {}

  /**
   * Scalar elements up to a sentinel token.
   *
   * @param until the keyword {@code until}
   * @param value the int sentinel, for an int element
   * @param text the UTF-8 bytes of the string sentinel, for a word element, or null
   */
  public record UntilSentinel(Region until, long value, byte @Nullable [] text) implements Count {}

  /** A typed expression. */
  public sealed interface Expr
      permits Const,
          Load,
          Compare,
          Arith,
          Negate,
          Logic,
          Not,
          Size,
          Distinct,
          Sum,
          Extremum,
          Fold {}

  /**
   * A constant scalar.
   *
   * @param value the int, the bool as 0 or 1, or the index of the string among the literals
   * @param type its type
   */
  public record Const(long value, Type.Scalar type) implements Expr {}

  /**
   * The value at a path.
   *
   * @param root where the path starts
   * @param selectors the fields and subscripts after it
   * @param type the type of the value: a shape, or a scalar type for some scalar slots
   */
  public record Load(Root root, List<Selector> selectors, Type type) implements Expr {}

  /** Where a path starts. */
  public sealed interface Root permits FieldRoot, SlotRoot {}

  /**
   * A field of the record that a block depth is reading or has read.
   *
   * @param depth the depth of the block
   * @param name the field name
   * @param shape the field's shape
   */
  public record FieldRoot(int depth, String name, Shape shape) implements Root {}

  /**
   * A local value, iteration index or binder.
   *
   * @param slot its slot
   * @param type its type: a scalar type or a scalar shape for a slot that holds a scalar value,
   *     whichever {@link Type#scalar()} names; a record or array shape for a slot that holds a
   *     record or array
   */
  public record SlotRoot(int slot, Type type) implements Root {}

  /** A step of a path. */
  public sealed interface Selector permits Member, Subscript {}

  /**
   * A field, projected through arrays.
   *
   * @param name the field name
   * @param shape the shape after selecting it
   */
  public record Member(String name, Shape shape) implements Selector {}

  /**
   * An element of an array.
   *
   * @param index the zero-based index, an int
   * @param region the brackets
   */
  public record Subscript(Expr index, Region region) implements Selector {}

  /**
   * A comparison of two scalars of one type.
   *
   * @param left the left operand
   * @param operator the operator
   * @param right the right operand
   * @param type the operands' type
   */
  public record Compare(Expr left, Ast.Operator operator, Expr right, Type.Scalar type)
      implements Expr {}

  /**
   * Checked int arithmetic.
   *
   * @param operator the operator
   * @param left the left operand
   * @param right the right operand
   * @param region the operator, which evaluation errors report
   */
  public record Arith(Ast.ArithmeticOperator operator, Expr left, Expr right, Region region)
      implements Expr {}

  /**
   * Checked int negation.
   *
   * @param operand the operand
   * @param region the minus sign
   */
  public record Negate(Expr operand, Region region) implements Expr {}

  /**
   * {@code &&} or {@code ||}, short-circuiting.
   *
   * @param and whether the operator is {@code &&}
   * @param left the left operand
   * @param right the right operand
   */
  public record Logic(boolean and, Expr left, Expr right) implements Expr {}

  /**
   * Boolean negation.
   *
   * @param operand the operand
   */
  public record Not(Expr operand) implements Expr {}

  /**
   * The number of elements of an array, or of Unicode scalars of a string.
   *
   * @param target the array or string
   */
  public record Size(Expr target) implements Expr {}

  /**
   * Whether the scalars of an array are distinct.
   *
   * @param target the array
   */
  public record Distinct(Expr target) implements Expr {}

  /**
   * The checked sum of an array of ints.
   *
   * @param target the array
   * @param region the function name
   */
  public record Sum(Expr target, Region region) implements Expr {}

  /**
   * The first least or greatest element of an array of ints or strings.
   *
   * @param max whether the greatest is selected
   * @param target the array
   * @param type the elements' type
   * @param region the function name
   */
  public record Extremum(boolean max, Expr target, Type.Scalar type, Region region)
      implements Expr {}

  /** The function of an aggregate over a binder. */
  public enum FoldKind {
    /** {@code sum}. */
    SUM,
    /** {@code all}. */
    ALL,
    /** {@code any}. */
    ANY
  }

  /**
   * An aggregate over a binder, such as {@code sum(x in xs where x > 0: x)}.
   *
   * @param kind the function
   * @param slot the binder's slot
   * @param collection the array the binder ranges over
   * @param filter the filter, a bool, or null
   * @param body the expression for each element
   * @param region the function name
   */
  public record Fold(
      FoldKind kind, int slot, Expr collection, @Nullable Expr filter, Expr body, Region region)
      implements Expr {}
}
