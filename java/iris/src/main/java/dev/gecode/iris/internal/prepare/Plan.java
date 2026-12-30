package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.Region;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * The immutable plan of a prepared reader spec: what each statement reads, where it stores the
 * values, and the expressions of its counts, bounds, values and checks, all resolved and typed
 * once.
 *
 * <p>Each block reads a record at a depth: the root at depth 0, and a block nested in another one
 * level deeper. While a block runs, the reader keeps the row of its record and the length of its
 * result path at that depth, which is all a reference to one of its fields needs. Local values,
 * iteration indices and expression binders live in slots, which hold a scalar, or the shape and row
 * of any other value.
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
      case Arith arith -> arith.type();
      case Negate negate -> negate.type();
      case Logic logic -> Type.Scalar.BOOL;
      case Not not -> Type.Scalar.BOOL;
      case TagTest test -> Type.Scalar.BOOL;
      case Size size -> Type.Scalar.INT;
      case Present present -> Type.Scalar.BOOL;
      case Flatten flatten -> flatten.shape();
      case Distinct distinct -> Type.Scalar.BOOL;
      case Sum sum -> sum.type();
      case Extremum extremum -> extremum.type();
      case Fold fold -> fold.type();
      case Round round -> Type.Scalar.INT;
    };
  }

  /** Returns the region that reports that the value of {@code expression} is absent. */
  public static Region region(Expr expression) {
    return switch (expression) {
      case Load load -> load.region();
      case Flatten flatten -> flatten.region();
      default -> throw new IllegalStateException("never absent: " + expression);
    };
  }

  /** Returns the scalar type of {@code expression}, or null for a record or array. */
  public static Type.@Nullable Scalar scalar(Expr expression) {
    return type(expression).scalar();
  }

  /** A statement of a block. */
  public sealed interface Action
      permits ReadField,
          Compute,
          Local,
          Check,
          Expect,
          LineOf,
          SkipBlankLines,
          Run,
          Sections,
          Instances {}

  /**
   * Reads a field into the current record, or a value to discard.
   *
   * @param name the field name, or null for {@code _}, which adds nothing to a result path
   * @param reader its reader
   */
  public record ReadField(@Nullable String name, Reader reader) implements Action {}

  /**
   * Computes a field of the current record, which copies a value that is stored already.
   *
   * @param name the field name
   * @param value its expression
   * @param shape where its value is stored, in columns of its own
   * @param starts the start column of the record, whose start locates a value that selects no input
   */
  public record Compute(String name, Expr value, Shape shape, int starts) implements Action {}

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

  /**
   * Reads sections, whose arms and terminator store fields of the current record.
   *
   * @param keyword the keyword {@code sections}
   * @param until the keyword {@code until}
   * @param arms the arms in order
   * @param headers the labels of the arms
   * @param skipOther whether a line that no label matches is skipped
   * @param terminator the terminator line, or null if the sections end with the input
   * @param depth the depth of the current record
   */
  public record Sections(
      Region keyword,
      Region until,
      List<Arm> arms,
      Headers headers,
      boolean skipOther,
      @Nullable Terminator terminator,
      int depth)
      implements Action {}

  /**
   * Reads the instances of a file, as the last statement of the root block. The statements before
   * it are the prefix, whose fields every instance shares.
   *
   * @param keyword the keyword {@code instances}
   * @param count the number of instances, or null to read them up to the logical end
   * @param line the keyword that starts the line of an uncounted instance, or null if it starts
   *     with a token
   * @param body the reader of an instance, whose fields belong to the root record
   * @param key the key of an instance, or null
   * @param starts the start column of the instance, whose record starts apart from the prefix
   * @param prefix the numbers of columns and counters before those of the body
   */
  public record Instances(
      Region keyword,
      @Nullable Times count,
      @Nullable Region line,
      Block body,
      @Nullable Load key,
      int starts,
      Prepared.Counts prefix)
      implements Action {
    /** {@return whether the key, if there is one, is an int rather than a string} */
    public boolean hasIntKey() {
      return key != null && type(key).scalar() == Type.Scalar.INT;
    }
  }

  /**
   * The line that ends sections.
   *
   * @param line the pattern that reads it
   * @param word the UTF-8 bytes of the word that a line starting with them commits to, or null if
   *     an int commits to the terminator
   */
  public record Terminator(PatternLine line, byte @Nullable [] word) {}

  /**
   * An arm of sections.
   *
   * @param name the field name, or null for {@code _}
   * @param labels the labels, at least one
   * @param after whether the section is read after its header line
   * @param occurrence how often it occurs, and where its value is stored
   * @param prerequisites the earlier arms that its reader uses, in order
   * @param reader the reader of a section, or of the payload of a keyed one
   * @param payload the number of the counter of its rows, if it stores a value at the next row of
   *     its own columns; -1 if it stores one at the row of the record
   */
  public record Arm(
      @Nullable String name,
      List<Label> labels,
      boolean after,
      Occurrence occurrence,
      int[] prerequisites,
      Reader reader,
      int payload) {}

  /**
   * A label of an arm.
   *
   * @param text its UTF-8 bytes, with a single space for each run of blanks and none beside a colon
   * @param region the quoted string
   */
  public record Label(byte[] text, Region region) {}

  /**
   * The labels of all arms, among which a read finds those that a line starts with.
   *
   * @param texts their texts
   * @param labels the labels in the order of the reader spec, which are the places of the texts
   */
  public record Headers(Prefixes texts, List<Header> labels) {}

  /**
   * A label and its arm.
   *
   * @param arm the number of the arm
   * @param label the label
   */
  public record Header(int arm, Label label) {}

  /** How often an arm occurs, and where its value is stored. */
  public sealed interface Occurrence permits Required, Default, Optional, Many, Keyed {}

  /** Exactly once. */
  public record Required() implements Occurrence {}

  /**
   * At most once, with a value for a section that does not occur.
   *
   * @param value the scalar
   * @param region its literal
   */
  public record Default(long value, Region region) implements Occurrence {}

  /**
   * At most once.
   *
   * @param condition the condition under which the section must occur, or null
   * @param index the column that holds the row of the value, or -1 if the section does not occur
   */
  public record Optional(@Nullable Expr condition, int index) implements Occurrence {}

  /**
   * Any number of times, giving an array.
   *
   * @param offsets the column of the array's offsets
   * @param starts the start column of the array
   */
  public record Many(int offsets, int starts) implements Occurrence {}

  /**
   * At most once for each key of a range, giving an array with a slot for each key.
   *
   * @param keyword the keyword {@code keyed}
   * @param low the first key, an int
   * @param high the last key, an int
   * @param offsets the column of the array's offsets
   * @param starts the start column of the array
   * @param index without a default, the column that holds the row of each slot's value, or -1 for a
   *     key that does not occur
   * @param fallback the value of a slot whose key does not occur, or null
   */
  public record Keyed(
      Region keyword,
      Expr low,
      Expr high,
      int offsets,
      int starts,
      int index,
      @Nullable Default fallback)
      implements Occurrence {}

  /** A reader. */
  public sealed interface Reader
      permits Scalar,
          Characters,
          Block,
          Line,
          PatternLine,
          Repeat,
          KeyedRows,
          Matrix,
          Conditional,
          Choice {}

  /** What a scalar reader converts. */
  public enum ScalarKind {
    /** An int token. */
    INT,
    /** An int token of any size. */
    BIGINT,
    /** A float token. */
    FLOAT,
    /** A decimal token, as an int in units of its last decimal place. */
    DECIMAL,
    /** Any token, as a string. */
    WORD,
    /** The rest of the bounded line, without its outer spaces and tabs. */
    REST,
    /** The whole bounded line. */
    RAW,
    /** A token that is a word of a closed vocabulary, as a string. */
    CHOICE,
    /** A token that is a word of a closed vocabulary, as the index of the word. */
    INDEX
  }

  /**
   * Reads a scalar.
   *
   * @param kind what it converts
   * @param column the column of its values, or -1 for a count, which is not stored
   * @param places the decimal places of an exact decimal, or -1
   * @param range the bounds of a number, or null
   * @param adjustment what to subtract from the value, or null
   * @param words the value of each word of a vocabulary, or null for another reader
   * @param region the region of the scalar reader, which input errors report
   */
  public record Scalar(
      ScalarKind kind,
      int column,
      int places,
      @Nullable Range range,
      @Nullable Adjustment adjustment,
      @Nullable Map<String, Long> words,
      Region region)
      implements Reader {
    /** A reader of any value of {@code kind}. */
    public Scalar(ScalarKind kind, int column, Region region) {
      this(kind, column, null, region);
    }

    /** A reader of the values of {@code kind} in {@code range}, if there is one. */
    public Scalar(ScalarKind kind, int column, @Nullable Range range, Region region) {
      this(kind, column, -1, range, null, null, region);
    }

    /** {@return the type of the values} */
    public Type.Scalar type() {
      return switch (kind) {
        case INT, DECIMAL, INDEX -> Type.Scalar.INT;
        case BIGINT -> Type.Scalar.BIGINT;
        case FLOAT -> Type.Scalar.FLOAT;
        case WORD, REST, RAW, CHOICE -> Type.Scalar.STRING;
      };
    }

    /** {@return whether it reads the whole bounded line, or the rest of it} */
    public boolean readsLine() {
      return kind == ScalarKind.REST || kind == ScalarKind.RAW;
    }
  }

  /**
   * Reads the whole bounded line as an array of its characters.
   *
   * @param keyword the keyword {@code chars}
   * @param element the reader of a character, which accepts any, as a word, or those of a
   *     vocabulary; its region is that of the whole reader
   * @param offsets the column of the array's offsets
   * @param starts the start column of the array
   */
  public record Characters(Region keyword, Scalar element, int offsets, int starts)
      implements Reader {}

  /**
   * The bounds of a number, of its type.
   *
   * @param low the lower bound, or null if unbounded below
   * @param lowExclusive whether {@code low} is excluded
   * @param high the upper bound, or null if unbounded above
   * @param highExclusive whether {@code high} is excluded
   */
  public record Range(
      @Nullable Expr low, boolean lowExclusive, @Nullable Expr high, boolean highExclusive) {}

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
   * Reads one of two values, each into columns of its own.
   *
   * @param condition the condition, a bool, evaluated once before any input is read
   * @param index the value column that tells which value was read, and its row
   * @param then the reader if the condition holds
   * @param thenPayload the number of the counter of the rows of its values
   * @param otherwise the reader if the condition does not hold
   * @param otherwisePayload the number of the counter of the rows of its values
   */
  public record Conditional(
      Expr condition,
      int index,
      Reader then,
      int thenPayload,
      Reader otherwise,
      int otherwisePayload)
      implements Reader {}

  /**
   * Reads the record of the first branch that matches the next item: a token, or a whole line.
   *
   * @param keyword the keyword {@code choice}, which reports a missing or unknown item
   * @param lines whether the patterns match whole lines
   * @param branches the branches in order
   * @param leading the literal text with which the pattern of each branch starts, or null if there
   *     are so few branches that a read tries each of them
   * @param index the value column that tells which branch was selected, and the row of its record
   * @param starts the start column of the variant
   */
  public record Choice(
      Region keyword,
      boolean lines,
      List<Branch> branches,
      @Nullable Prefixes leading,
      int index,
      int starts)
      implements Reader {}

  /**
   * A branch of a choice.
   *
   * @param parts the parts of its pattern, whose captures are the first fields of its record, or
   *     null for the fallback
   * @param block the reader of the record after the item
   * @param payload the number of the counter of the rows of its records
   */
  public record Branch(@Nullable List<Part> parts, Block block, int payload) {}

  /**
   * Reads one record from each of a number of lines into the slot of an array that the record's key
   * names.
   *
   * @param keyword the keyword {@code keyed}, which reports a bad key
   * @param count the number of records, an int
   * @param base the key of the first slot
   * @param line the keyword {@code line}
   * @param key the first statement of a record, which reads its key, an int
   * @param rest the reader of the rest of a record
   * @param offsets the column of the array's offsets
   * @param index the column that holds the row of the record of each slot
   * @param payload the number of the counter of the rows of the records
   * @param starts the start column of the array
   */
  public record KeyedRows(
      Region keyword,
      Times count,
      long base,
      Region line,
      ReadField key,
      Block rest,
      int offsets,
      int index,
      int payload,
      int starts)
      implements Reader {}

  /**
   * Reads a matrix.
   *
   * @param rows the number of rows, an int
   * @param columns the number of columns, an int
   * @param packed the layout of a matrix whose cell order a value names, or null for full rows
   * @param boundary how rows relate to physical lines
   * @param keyword the keyword {@code strict} or {@code wrapped}, or null for free rows
   * @param cell the reader of each cell
   * @param shape where the matrix is stored
   */
  public record Matrix(
      Times rows,
      Times columns,
      @Nullable Packed packed,
      Ast.Rows boundary,
      @Nullable Region keyword,
      Scalar cell,
      Shape.MatrixShape shape)
      implements Reader {}

  /**
   * The layout of a matrix.
   *
   * @param word the word that names the cell order, a string
   * @param orders the cell order of each word
   * @param keyword the keyword {@code layout}
   */
  public record Packed(Expr word, Map<String, Ast.CellOrder> orders, Region keyword) {}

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
   * @param value the int sentinel, or the index of the big integer among the literals, for an
   *     element of its type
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
          TagTest,
          Size,
          Present,
          Flatten,
          Distinct,
          Sum,
          Extremum,
          Fold,
          Round {}

  /**
   * A constant scalar.
   *
   * @param value the int, the bits of the float, the bool as 0 or 1, or the index of the string or
   *     big integer among the literals
   * @param type its type
   */
  public record Const(long value, Type.Scalar type) implements Expr {}

  /**
   * The value at a path.
   *
   * @param root where the path starts
   * @param selectors the fields and subscripts after it
   * @param type the type of the value: a shape, or a scalar type for some scalar slots
   * @param region the path, which reports an absent value
   */
  public record Load(Root root, List<Selector> selectors, Type type, Region region)
      implements Expr {}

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
   * @param type its type, which says whether the slot holds the value or its place
   */
  public record SlotRoot(int slot, Type type) implements Root {}

  /** A step of a path. */
  public sealed interface Selector permits Member, Subscript {}

  /**
   * A field, projected through arrays.
   *
   * @param name the field name
   * @param base the shape before selecting it
   * @param shape the shape after selecting it
   */
  public record Member(String name, Shape base, Shape shape) implements Selector {}

  /**
   * An element of an array.
   *
   * @param index the zero-based index, an int
   * @param base the path before the brackets, which reports an absent array
   * @param region the brackets
   */
  public record Subscript(Expr index, Region base, Region region) implements Selector {}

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
   * Checked arithmetic on two numbers of one type.
   *
   * @param operator the operator
   * @param left the left operand
   * @param right the right operand
   * @param type the type of the operands and the result
   * @param region the operator, which evaluation errors report
   */
  public record Arith(
      Ast.ArithmeticOperator operator, Expr left, Expr right, Type.Scalar type, Region region)
      implements Expr {}

  /**
   * Checked negation.
   *
   * @param operand the operand
   * @param type the type of the operand and the result
   * @param region the minus sign
   */
  public record Negate(Expr operand, Type.Scalar type, Region region) implements Expr {}

  /** How a float becomes an int. */
  public enum Rounding {
    /** {@code floor}: down. */
    FLOOR,
    /** {@code ceil}: up. */
    CEIL,
    /** {@code round}: to the nearest int, and away from zero from halfway between two. */
    ROUND
  }

  /**
   * The checked conversion of a float to an int.
   *
   * @param rounding how it rounds
   * @param operand the float
   * @param region the function name
   */
  public record Round(Rounding rounding, Expr operand, Region region) implements Expr {}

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
   * Whether a variant has the arm of a tag.
   *
   * @param target the variant
   * @param arm the number of the arm
   * @param tag its tag
   */
  public record TagTest(Expr target, int arm, String tag) implements Expr {}

  /**
   * The number of elements of an array, or of Unicode scalars of a string.
   *
   * @param target the array or string
   */
  public record Size(Expr target) implements Expr {}

  /**
   * Whether a value is present.
   *
   * @param target the value
   */
  public record Present(Expr target) implements Expr {}

  /**
   * The elements of an array or matrix without one layer: the present elements of an array of
   * optional values, or the elements of the inner arrays or rows, one after the other.
   *
   * @param target the array or matrix
   * @param shape where the elements are gathered
   * @param gathered the shape of a gathered element, whose column names its stored element
   * @param region the whole call
   */
  public record Flatten(
      Expr target, Shape.FlatShape shape, Shape.ChosenShape gathered, Region region)
      implements Expr {}

  /**
   * Whether the scalars of an array are distinct.
   *
   * @param target the array
   */
  public record Distinct(Expr target) implements Expr {}

  /**
   * The checked sum of an array of numbers.
   *
   * @param target the array
   * @param type the elements' type
   * @param region the function name
   */
  public record Sum(Expr target, Type.Scalar type, Region region) implements Expr {}

  /**
   * The first least or greatest element of an array of numbers or strings.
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
   * @param element the shape of the elements, which says whether the slot holds an element or its
   *     place
   * @param filter the filter, a bool, or null
   * @param body the expression for each element
   * @param type the type of the body and the result
   * @param region the function name
   */
  public record Fold(
      FoldKind kind,
      int slot,
      Expr collection,
      Shape element,
      @Nullable Expr filter,
      Expr body,
      Type.Scalar type,
      Region region)
      implements Expr {}
}
