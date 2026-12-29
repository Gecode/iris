package dev.gecode.iris.internal.syntax;

import dev.gecode.iris.IrisException;
import java.math.BigInteger;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * The tree of a reader spec, with the region of each node.
 *
 * <p>A statement where none of its kind may stand becomes a {@link Misplaced} node, which
 * preparation reports in source order.
 */
public final class Ast {
  private Ast() {}

  /**
   * A whole reader spec.
   *
   * @param statements its settings and statements in order
   * @param deferred the first error in a number or pattern, or null
   */
  public record Program(List<Statement> statements, @Nullable Deferred deferred) {}

  /**
   * An error that is no syntax error, which the parser found and preparation reports among its own
   * errors in source order.
   *
   * @param region where it is, for that order
   * @param failure the error
   */
  public record Deferred(Region region, IrisException failure) {}

  /** A statement of a block, or a setting at the top level. */
  public sealed interface Statement
      permits Setting,
          FieldDeclaration,
          Computed,
          Local,
          TypeDefinition,
          Check,
          Expect,
          SkipBlankLines,
          InlinePattern,
          InlineLine,
          LineOf,
          Sections,
          Instances,
          Parameter,
          Misplaced {
    /** {@return the offset of the name or keyword that starts the statement} */
    default int start() {
      return switch (this) {
        case Setting setting -> setting.keyword().start();
        case FieldDeclaration field -> field.name().region().start();
        case Computed computed -> computed.name().region().start();
        case Local local -> local.name().region().start();
        case TypeDefinition type -> type.name().region().start();
        case Check check -> check.keyword().start();
        case Expect expect -> expect.token().region().start();
        case SkipBlankLines skip -> skip.keyword().start();
        case InlinePattern line -> line.keyword().start();
        case InlineLine line -> line.keyword().start();
        case LineOf line -> line.keyword().start();
        case Sections sections -> sections.keyword().start();
        case Instances instances -> instances.keyword().start();
        case Misplaced misplaced -> misplaced.keyword().start();
        case Parameter parameter -> parameter.name().region().start();
      };
    }
  }

  /** A setting, which configures how the whole input is read. */
  public sealed interface Setting extends Statement
      permits Format, Comment, Stop, Separators, IgnoreBlankLines {
    /** {@return the region of the keyword that starts the setting} */
    Region keyword();
  }

  /** A reader: what produces a value from the input. */
  public sealed interface Reader
      permits IntReader,
          BigIntReader,
          RangeReader,
          Adjusted,
          TextReader,
          Characters,
          Vocabulary,
          Block,
          Line,
          PatternLine,
          Repeat,
          Matrix,
          FloatReader,
          DecimalReader,
          LayoutsReader,
          Conditional,
          KeyedRows,
          Choice,
          NamedReader {
    /** {@return the region of the reader} */
    Region region();
  }

  /** An expression. */
  public sealed interface Expression
      permits IntLiteral,
          BigLiteral,
          FloatLiteral,
          StringLiteral,
          BoolLiteral,
          Path,
          Comparison,
          TagTest,
          Arithmetic,
          Logical,
          Negation,
          Not,
          Call,
          Aggregate,
          Grouped {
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
   * A string literal.
   *
   * @param value the decoded value
   * @param region the literal with its quotes
   */
  public record Literal(String value, Region region) {}

  /**
   * The setting {@code format "name"}.
   *
   * @param keyword the keyword {@code format}
   * @param name the format's name
   */
  public record Format(Region keyword, Literal name) implements Setting {}

  /**
   * The setting {@code comment "p"...}.
   *
   * @param keyword the keyword {@code comment}
   * @param prefixes the prefixes of comment lines, at least one
   */
  public record Comment(Region keyword, List<Literal> prefixes) implements Setting {}

  /**
   * The setting {@code stop "p"}.
   *
   * @param keyword the keyword {@code stop}
   * @param prefix the prefix of the line that ends the logical input
   */
  public record Stop(Region keyword, Literal prefix) implements Setting {}

  /**
   * The setting {@code separators "s"}.
   *
   * @param keyword the keyword {@code separators}
   * @param symbols the additional separators, one per Unicode scalar
   */
  public record Separators(Region keyword, Literal symbols) implements Setting {}

  /**
   * The setting {@code ignore blank lines}.
   *
   * @param keyword the keyword {@code ignore}
   */
  public record IgnoreBlankLines(Region keyword) implements Setting {}

  /**
   * A field {@code name: reader}, or a discarded read {@code _: reader}.
   *
   * @param name the field name
   * @param reader its reader
   */
  public record FieldDeclaration(Name name, Reader reader) implements Statement {}

  /**
   * A computed field {@code name = value}.
   *
   * @param name the field name
   * @param value its expression
   */
  public record Computed(Name name, Expression value) implements Statement {}

  /**
   * A local value {@code let name = value}.
   *
   * @param name the local name
   * @param value its expression
   */
  public record Local(Name name, Expression value) implements Statement {}

  /**
   * A named reader {@code type name = reader}.
   *
   * @param name the reader's name
   * @param reader its definition
   */
  public record TypeDefinition(Name name, Reader reader) implements Statement {}

  /**
   * A check {@code check condition "message"} or {@code check condition at path "message"}.
   *
   * @param keyword the region of the keyword {@code check}
   * @param condition the condition
   * @param at the path that locates a failure, or null
   * @param message the decoded message
   */
  public record Check(Region keyword, Expression condition, @Nullable Path at, String message)
      implements Statement {}

  /**
   * The statement {@code expect "token"}.
   *
   * @param token the token it requires
   */
  public record Expect(Literal token) implements Statement {}

  /**
   * The statement {@code skip blank lines}.
   *
   * @param keyword the keyword {@code skip}
   */
  public record SkipBlankLines(Region keyword) implements Statement {}

  /**
   * A standalone {@code line "pattern"}, whose captures are fields of the enclosing record.
   *
   * @param keyword the keyword {@code line}
   * @param pattern the pattern
   */
  public record InlinePattern(Region keyword, Pattern pattern) implements Statement {}

  /**
   * A bare {@code line { ... }}, whose fields are fields of the enclosing record.
   *
   * @param keyword the keyword {@code line}
   * @param block the statements of the line
   */
  public record InlineLine(Region keyword, Block block) implements Statement {}

  /**
   * The statement {@code line of "c"}: a line of one or more copies of one scalar.
   *
   * @param keyword the keyword {@code line}
   * @param symbol the repeated scalar
   */
  public record LineOf(Region keyword, Literal symbol) implements Statement {}

  /**
   * The statement {@code sections until "T" { ... }}.
   *
   * @param keyword the keyword {@code sections}
   * @param until the keyword {@code until}
   * @param terminator the pattern of the terminator line, or null for {@code eof}
   * @param skipOther whether {@code skip other} skips unknown lines
   * @param arms the arms in order
   */
  public record Sections(
      Region keyword, Region until, @Nullable Pattern terminator, boolean skipOther, List<Arm> arms)
      implements Statement {}

  /**
   * The statement {@code instances count key path { ... }}, which reads the instances of a file.
   *
   * @param keyword the keyword {@code instances}
   * @param count the number of instances, or null to read instances up to the logical end
   * @param key the path of an instance's key, or null
   * @param block the statements that read one instance
   */
  public record Instances(
      Region keyword, @Nullable Expression count, @Nullable Path key, Block block)
      implements Statement {}

  /** How often a section can occur, as the word before its arm says. */
  public enum Occurs {
    /** Once, or at most once with a default. */
    ONCE,
    /** {@code optional}: at most once. */
    OPTIONAL,
    /** {@code many}: any number of times. */
    MANY,
    /** {@code required when c}: at most once, and once if the condition holds. */
    REQUIRED_WHEN
  }

  /**
   * An arm of {@code sections}.
   *
   * @param occurs how often the section can occur
   * @param modifier the word that says so, or null for {@link Occurs#ONCE}
   * @param condition the condition of {@code required when}, or null
   * @param name the field name
   * @param labels the labels, at least one
   * @param after whether the arm reads after its header line, as {@code after} says
   * @param keys the key range of a keyed arm, or null
   * @param reader the reader of the section, or of one payload of a keyed arm
   * @param fallback the literal after {@code default}, or null
   */
  public record Arm(
      Occurs occurs,
      @Nullable Region modifier,
      @Nullable Expression condition,
      Name name,
      List<Literal> labels,
      boolean after,
      @Nullable KeyRange keys,
      Reader reader,
      @Nullable Expression fallback) {}

  /**
   * The key range {@code keyed lo..hi} of a keyed arm.
   *
   * @param keyword the keyword {@code keyed}
   * @param low the first key
   * @param high the last key
   */
  public record KeyRange(Region keyword, Expression low, Expression high) {}

  /**
   * The reader {@code int}.
   *
   * @param region the keyword
   */
  public record IntReader(Region region) implements Reader {}

  /**
   * The reader {@code bigint}.
   *
   * @param region the keyword
   */
  public record BigIntReader(Region region) implements Reader {}

  /**
   * A range reader, such as {@code 0..<m}, which reads the numeric type of its bounds.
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
   * An {@code int} or range reader with the adjustment {@code subtract amount}.
   *
   * @param scalar the reader, whose region excludes the adjustment
   * @param subtract the keyword {@code subtract}
   * @param amount the amount to subtract
   * @param region the scalar through the amount
   */
  public record Adjusted(Reader scalar, Region subtract, Expression amount, Region region)
      implements Reader {}

  /**
   * The reader {@code float}.
   *
   * @param region the keyword
   */
  public record FloatReader(Region region) implements Reader {}

  /**
   * An exact decimal reader, such as {@code decimal places 2 >= 0}.
   *
   * @param places the number of decimal places
   * @param low the lower bound in units of the last place, or null if unbounded below
   * @param lowExclusive whether {@code low} is excluded
   * @param high the upper bound in units of the last place, or null if unbounded above
   * @param highExclusive whether {@code high} is excluded
   * @param region the keyword through the last bound
   */
  public record DecimalReader(
      IntLiteral places,
      @Nullable Expression low,
      boolean lowExclusive,
      @Nullable Expression high,
      boolean highExclusive,
      Region region)
      implements Reader {}

  /**
   * The order of the cells of a matrix in the input: every cell row by row, or the cells of one
   * triangle, each of which stands for its mirror image as well.
   *
   * @param full whether it is {@code full}, for which the other components are unused
   * @param lower whether the triangle is below the diagonal
   * @param diagonal whether it includes the diagonal
   * @param byRows whether the cells follow each other by rows rather than by columns
   */
  public record CellOrder(boolean full, boolean lower, boolean diagonal, boolean byRows) {
    /** The order {@code full}. */
    public static final CellOrder FULL = new CellOrder(true, false, false, false);
  }

  /**
   * A word of a {@code layouts} reader and the cell order it names.
   *
   * @param word the word
   * @param order the order
   */
  public record Packing(Literal word, CellOrder order) {}

  /**
   * The reader {@code layouts { "W" => order, ... }}: a word that names a cell order.
   *
   * @param packings the words with their orders
   * @param region the keyword through the closing brace
   */
  public record LayoutsReader(List<Packing> packings, Region region) implements Reader {}

  /**
   * The reader {@code if condition then reader else reader}.
   *
   * @param keyword the keyword {@code if}
   * @param condition the condition
   * @param then the reader that runs if the condition holds
   * @param otherwise the reader that runs if it does not
   * @param region the keyword through the second reader
   */
  public record Conditional(
      Region keyword, Expression condition, Reader then, Reader otherwise, Region region)
      implements Reader {}

  /**
   * The reader {@code keyed count by key from base line { ... }}: one line per record, each placed
   * at its key minus the base.
   *
   * @param keyword the keyword {@code keyed}
   * @param count the number of records
   * @param key the field that holds the key, the first of the block
   * @param base the key of the first record
   * @param line the keyword {@code line}
   * @param block the statements that read a record from its line
   * @param region the keyword {@code keyed} through the block
   */
  public record KeyedRows(
      Region keyword,
      Expression count,
      Name key,
      long base,
      Region line,
      Block block,
      Region region)
      implements Reader {}

  /**
   * The reader {@code choice { ... }}, whose first branch that matches the next item reads it.
   *
   * @param keyword the keyword {@code choice}
   * @param branches the branches in order
   * @param region the keyword through the closing brace
   */
  public record Choice(Region keyword, List<Branch> branches, Region region) implements Reader {}

  /**
   * A branch of a choice.
   *
   * @param line the keyword {@code line} of a pattern for a whole line, or null
   * @param pattern the pattern, or null for the fallback {@code otherwise}
   * @param head what precedes the arrow
   * @param tag the name of the arm
   * @param block the statements that read the rest of the arm's record
   */
  public record Branch(
      @Nullable Region line, @Nullable Pattern pattern, Region head, Name tag, Block block) {}

  /**
   * The parameter {@code param n: reader = fallback}.
   *
   * @param name the name
   * @param reader the reader of its argument
   * @param fallback the value without an argument, or null if the parameter needs one
   */
  public record Parameter(Name name, Reader reader, @Nullable Expression fallback)
      implements Statement {}

  /**
   * A setting, parameter or {@code instances} where it cannot stand.
   *
   * @param keyword its keyword
   * @param problem what is wrong
   */
  public record Misplaced(Region keyword, String problem) implements Statement {}

  /** The readers of text. */
  public enum TextForm {
    /** {@code word}: the next token. */
    WORD,
    /** {@code rest}: the rest of the bounded line, without its outer blanks. */
    REST,
    /** {@code raw}: the whole bounded line as it is. */
    RAW
  }

  /**
   * A reader of text: {@code word}, {@code rest} or {@code raw}.
   *
   * @param form which one
   * @param region the keyword
   */
  public record TextReader(TextForm form, Region region) implements Reader {}

  /**
   * The reader {@code chars}, which reads a whole bounded line as an array of its characters.
   *
   * @param keyword the keyword {@code chars}
   * @param alphabet the characters it accepts, or null for any
   * @param region the keyword through the last part
   */
  public record Characters(Region keyword, @Nullable Alphabet alphabet, Region region)
      implements Reader {}

  /**
   * The alphabet {@code "s"} or {@code "s" as indices from b} of {@code chars}.
   *
   * @param literal the string of symbols
   * @param symbols the symbols in order, each with its spelling inside the string
   * @param base the index of the first symbol if the reader reads indices, or null
   */
  public record Alphabet(Literal literal, List<Literal> symbols, @Nullable IntLiteral base) {}

  /**
   * A closed vocabulary {@code one of "a" | "b"}.
   *
   * @param words the words, at least one
   * @param base the index of the first word if {@code as indices from} reads indices, or null
   * @param conversion the keyword {@code as} if there is one, or null
   * @param region the keyword {@code one} through the last part
   */
  public record Vocabulary(
      List<Literal> words, @Nullable IntLiteral base, @Nullable Region conversion, Region region)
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
   * The reader {@code line "pattern"}, which reads the record of the pattern's captures.
   *
   * @param keyword the region of the keyword {@code line}
   * @param pattern the pattern
   * @param region the keyword through the pattern
   */
  public record PatternLine(Region keyword, Pattern pattern, Region region) implements Reader {}

  /**
   * An array {@code [count] element}.
   *
   * @param count how many elements it reads
   * @param element the reader of each element
   * @param prefix the brackets and what they enclose
   * @param region the opening bracket through the element reader
   */
  public record Repeat(Count count, Reader element, Region prefix, Region region)
      implements Reader {}

  /** How the rows of a matrix relate to physical lines. */
  public enum Rows {
    /** The cells are tokens anywhere. */
    FREE,
    /** {@code strict}: each row is one physical line. */
    STRICT,
    /** {@code wrapped}: each row starts a line and may go on over more lines. */
    WRAPPED
  }

  /**
   * A matrix {@code matrix [rows, columns] cell}.
   *
   * @param rows the number of rows
   * @param columns the number of columns
   * @param cell the reader of each cell
   * @param layout the path of the cell order, or null for full rows
   * @param boundary how rows relate to lines
   * @param keyword the keyword {@code strict} or {@code wrapped}, or null for free rows
   * @param prefix the keyword {@code matrix} through the closing bracket
   * @param region the keyword {@code matrix} through the last part
   */
  public record Matrix(
      Expression rows,
      Expression columns,
      Reader cell,
      @Nullable Layout layout,
      Rows boundary,
      @Nullable Region keyword,
      Region prefix,
      Region region)
      implements Reader {}

  /**
   * The option {@code layout path} of a matrix.
   *
   * @param keyword the keyword {@code layout}
   * @param path the path of a value that a {@code layouts} reader read
   */
  public record Layout(Region keyword, Path path) {}

  /**
   * A use of a named reader.
   *
   * @param name its name
   */
  public record NamedReader(Name name) implements Reader {
    @Override
    public Region region() {
      return name.region();
    }
  }

  /** How many elements an array reads, as its brackets say. */
  public sealed interface Count permits Times, ReadCount, Open, UntilBlank, UntilSentinel {}

  /**
   * {@code [n]} or {@code [n as i]}: a count to evaluate.
   *
   * @param count the count
   * @param index the name of the iteration index, or null
   */
  public record Times(Expression count, @Nullable Name index) implements Count {}

  /**
   * {@code [lo..hi]}: a count to read from the input.
   *
   * @param count the range reader of the count
   */
  public record ReadCount(RangeReader count) implements Count {}

  /**
   * {@code []}: elements up to the end of the current input.
   *
   * @param brackets the empty brackets
   */
  public record Open(Region brackets) implements Count {}

  /**
   * {@code [until blank]} or {@code [until blank or eof]}.
   *
   * @param until the keyword {@code until}
   * @param orEof whether the logical end may also end the array
   */
  public record UntilBlank(Region until, boolean orEof) implements Count {}

  /**
   * {@code [until s]}: elements up to a sentinel token.
   *
   * @param until the keyword {@code until}
   * @param sentinel the sentinel, an int, bigint or string literal
   */
  public record UntilSentinel(Region until, Expression sentinel) implements Count {}

  /**
   * A decoded pattern.
   *
   * @param source the quoted string, with its decoded value
   * @param parts its parts in order
   */
  public record Pattern(Literal source, List<Part> parts) {}

  /** A part of a pattern. */
  public sealed interface Part permits Fixed, Blank, Capture {}

  /**
   * Literal text that must match exactly.
   *
   * @param text the text, without blanks
   */
  public record Fixed(String text) implements Part {}

  /** A run of spaces and tabs, which matches a run of horizontal blanks. */
  public record Blank() implements Part {}

  /**
   * A capture {@code {name:reader}}.
   *
   * @param name the field name, at its place in the source string
   * @param reader the scalar reader, with regions inside the source string
   */
  public record Capture(Name name, Reader reader) implements Part {}

  /**
   * An integer literal, with a sign folded in where a minus sign precedes it directly.
   *
   * @param value the value
   * @param signed whether it has a minus sign
   * @param region the literal, with its sign
   */
  public record IntLiteral(long value, boolean signed, Region region) implements Expression {
    /** Creates a literal without a sign. */
    public IntLiteral(long value, Region region) {
      this(value, false, region);
    }
  }

  /**
   * A big integer literal such as {@code 12n}, with a sign folded in where a minus sign precedes it
   * directly.
   *
   * @param value the value
   * @param signed whether it has a minus sign
   * @param region the literal, with its sign
   */
  public record BigLiteral(BigInteger value, boolean signed, Region region) implements Expression {
    /** Creates a literal without a sign. */
    public BigLiteral(BigInteger value, Region region) {
      this(value, false, region);
    }
  }

  /**
   * A float literal, with a sign folded in where a minus sign precedes it directly.
   *
   * @param text the literal with its sign, as an exact decimal reader takes it
   * @param value the nearest binary64 number
   * @param region the literal, with its sign
   */
  public record FloatLiteral(String text, double value, Region region) implements Expression {}

  /**
   * A string literal.
   *
   * @param value the decoded value
   * @param region the literal with its quotes
   */
  public record StringLiteral(String value, Region region) implements Expression {}

  /**
   * {@code true} or {@code false}.
   *
   * @param value the value
   * @param region the word
   */
  public record BoolLiteral(boolean value, Region region) implements Expression {}

  /**
   * A path such as {@code jobs[0].steps}: a name followed by fields and subscripts.
   *
   * @param head the first name
   * @param selectors the fields and subscripts after it
   * @param region the whole path
   */
  public record Path(Name head, List<Selector> selectors, Region region) implements Expression {}

  /** A field or subscript of a path. */
  public sealed interface Selector permits Member, Subscript {}

  /**
   * {@code .name}.
   *
   * @param name the field name
   */
  public record Member(Name name) implements Selector {}

  /**
   * {@code [index]}.
   *
   * @param index the index
   * @param region the brackets and what they enclose
   */
  public record Subscript(Expression index, Region region) implements Selector {}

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

    /** Returns whether the operator compares by order rather than by equality. */
    public boolean ordered() {
      return this != EQUAL && this != NOT_EQUAL;
    }

    /** Returns whether a comparison whose operands compare as {@code order} holds. */
    public boolean holds(int order) {
      return switch (this) {
        case EQUAL -> order == 0;
        case NOT_EQUAL -> order != 0;
        case LESS -> order < 0;
        case GREATER -> order > 0;
        case LESS_EQUAL -> order <= 0;
        case GREATER_EQUAL -> order >= 0;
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
   * The test {@code operand is tag} of the arm that a choice selected.
   *
   * @param operand the value of the choice
   * @param tag the name of the arm
   * @param region the whole test
   */
  public record TagTest(Expression operand, Name tag, Region region) implements Expression {}

  /** An arithmetic operator. */
  public enum ArithmeticOperator {
    /** {@code +}. */
    ADD,
    /** {@code -}. */
    SUBTRACT,
    /** {@code *}. */
    MULTIPLY,
    /** {@code /}. */
    DIVIDE,
    /** {@code %}. */
    REMAINDER
  }

  /**
   * An arithmetic operation {@code left op right}.
   *
   * @param left the left operand
   * @param operator the operator
   * @param operatorRegion where the operator is written
   * @param right the right operand
   * @param region the whole operation
   */
  public record Arithmetic(
      Expression left,
      ArithmeticOperator operator,
      Region operatorRegion,
      Expression right,
      Region region)
      implements Expression {}

  /**
   * {@code left && right} or {@code left || right}.
   *
   * @param left the left operand
   * @param and whether the operator is {@code &&}
   * @param operatorRegion where the operator is written
   * @param right the right operand
   * @param region the whole operation
   */
  public record Logical(
      Expression left, boolean and, Region operatorRegion, Expression right, Region region)
      implements Expression {}

  /**
   * A unary minus that is not part of a literal.
   *
   * @param operatorRegion the minus sign
   * @param operand the negated expression
   * @param region the whole operation
   */
  public record Negation(Region operatorRegion, Expression operand, Region region)
      implements Expression {}

  /**
   * {@code !operand}.
   *
   * @param operatorRegion the exclamation mark
   * @param operand the negated condition
   * @param region the whole operation
   */
  public record Not(Region operatorRegion, Expression operand, Region region)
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
   * An aggregate over a binder, such as {@code sum(x in xs where x > 0: x)}.
   *
   * @param function the function name
   * @param binder the name bound to each element
   * @param collection the array the binder ranges over
   * @param filter the condition an element must satisfy, or null
   * @param body the expression for each element
   * @param region the whole call
   */
  public record Aggregate(
      Name function,
      Name binder,
      Expression collection,
      @Nullable Expression filter,
      Expression body,
      Region region)
      implements Expression {}

  /**
   * A parenthesized expression.
   *
   * @param inner the enclosed expression
   * @param region the parentheses and what they enclose
   */
  public record Grouped(Expression inner, Region region) implements Expression {}
}
