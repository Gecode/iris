package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.Region;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * The immutable plan of a prepared reader spec: what each statement reads, where it stores the
 * values, and the operands of its counts, bounds and checks, all resolved once.
 *
 * <p>Each block reads a record at a depth: the root at depth 0, and a block nested in another one
 * level deeper. While a block runs, the reader keeps the row of its record and the length of its
 * result path at that depth, which is all a reference to one of its fields needs.
 */
public final class Plan {
  private Plan() {}

  /** A statement of a block. */
  public sealed interface Action permits ReadField, Check {}

  /**
   * Reads a field into the current record.
   *
   * @param name the field name
   * @param reader its reader
   */
  public record ReadField(String name, Reader reader) implements Action {}

  /**
   * Checks a condition.
   *
   * @param keyword the region of the keyword {@code check}
   * @param condition the condition
   * @param message the message of a failure
   */
  public record Check(Region keyword, Condition condition, String message) implements Action {}

  /** A reader. */
  public sealed interface Reader permits Scalar, Block, Line, Counted {}

  /**
   * Reads an int token.
   *
   * @param column the column of its values
   * @param low the least value, or null if unbounded below
   * @param high the upper bound, or null if unbounded above
   * @param highExclusive whether {@code high} is excluded
   * @param region the region of the scalar reader, which input errors report
   */
  public record Scalar(
      int column,
      @Nullable Operand low,
      @Nullable Operand high,
      boolean highExclusive,
      Region region)
      implements Reader {}

  /**
   * Reads a record by running statements.
   *
   * @param actions the statements
   * @param depth the depth of the record
   */
  public record Block(List<Action> actions, int depth) implements Reader {}

  /**
   * Reads its body from one physical line.
   *
   * @param keyword the region of the keyword {@code line}
   * @param body the reader of the line's content
   */
  public record Line(Region keyword, Reader body) implements Reader {}

  /**
   * Reads a counted array.
   *
   * @param count the number of elements
   * @param countRegion the region of the count expression
   * @param offsets the column of the array's offsets
   * @param element the reader of each element
   */
  public record Counted(Operand count, Region countRegion, int offsets, Reader element)
      implements Reader {}

  /** An int operand of a count, bound or comparison. */
  public sealed interface Operand permits Constant, FieldValue {}

  /**
   * A literal.
   *
   * @param value the value
   */
  public record Constant(long value) implements Operand {}

  /**
   * The value of an int field of a record that is being read or was read.
   *
   * @param depth the depth of the block whose record holds the path's first name
   * @param names the path from that record to the field
   * @param column the column of the field's values
   */
  public record FieldValue(int depth, List<String> names, int column) implements Operand {}

  /** A boolean condition. */
  public sealed interface Condition permits Comparison, Distinct {}

  /**
   * A comparison of two ints.
   *
   * @param left the left operand
   * @param operator the operator
   * @param right the right operand
   */
  public record Comparison(Operand left, Ast.Operator operator, Operand right)
      implements Condition {}

  /**
   * Whether the ints of an array, or of a field projected through one array, are distinct.
   *
   * @param depth the depth of the block whose record holds the path's first name
   * @param before the names from that record to the array
   * @param offsets the column of the array's offsets
   * @param after the names from an element to the int field, empty for an array of ints
   * @param column the column of the ints
   */
  public record Distinct(
      int depth, List<String> before, int offsets, List<String> after, int column)
      implements Condition {}
}
