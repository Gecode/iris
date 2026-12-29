package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Span;
import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.Ast.Expression;
import dev.gecode.iris.internal.syntax.LargeStack;
import dev.gecode.iris.internal.syntax.Parser;
import dev.gecode.iris.internal.syntax.Refusal;
import dev.gecode.iris.internal.syntax.Region;
import dev.gecode.iris.internal.syntax.Step;
import dev.gecode.iris.internal.syntax.Text;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * Prepares a parsed reader spec once, before any input: checks its settings, binds names in lexical
 * scopes, expands named readers, resolves and types every expression, checks reader contexts in
 * source order, and allocates the columns and slots of a read.
 *
 * <p>A named reader is checked where it is defined, in a context that allows both line and token
 * reading, and prepared again at each use, in the use's context and depth, with the names its
 * definition sees. A form that the parser recognizes but this reader cannot prepare yet is refused
 * when preparation reaches it, with an {@link UnsupportedOperationException} that names its task.
 */
public final class Preparer {
  /**
   * The boolean literals, {@code until} and the words that start a statement, setting or reader.
   */
  private static final Set<String> RESERVED =
      Set.of(
          "true",
          "false",
          "until",
          "let",
          "type",
          "check",
          "expect",
          "skip",
          "line",
          "sections",
          "format",
          "comment",
          "stop",
          "ignore",
          "separators",
          "param",
          "instances",
          "if",
          "raw",
          "chars",
          "keyed",
          "matrix",
          "choice",
          "int",
          "float",
          "bigint",
          "decimal",
          "word",
          "rest",
          "one",
          "layouts");

  /** The most readers that the uses of named readers may expand to. */
  private static final int MAX_READERS = 1 << 18;

  /** Where a reader runs: in token mode, inside a bounded line, or in a named reader's body. */
  private enum Context {
    TOKENS,
    LINE,
    EITHER
  }

  /** How a reader's first input operation starts, for open repetition. */
  private enum Start {
    /** It reads nothing. */
    NONE,
    /** It reads a token first. */
    TOKEN,
    /** It starts at a line boundary. */
    LINE,
    /** It reads a whole bounded line. */
    RAW
  }

  private final Text spec;
  private final Expressions expressions = new Expressions(this);
  private final Settings.Builder settings;
  private Set<Integer> spannedColumns = new HashSet<>();
  private final List<String> literals = new ArrayList<>();
  private final Map<String, Integer> literalIndices = new HashMap<>();
  private int valueColumns;
  private int offsetColumns;
  private int startColumns;
  private int slots;
  private int depths = 1;
  private boolean checks;

  /** The nesting of the reader being prepared, with the definitions of named readers. */
  private int nesting;

  /** The number of named readers around the reader being prepared. */
  private int expansions;

  /** The number of readers prepared so far inside uses of named readers. */
  private int expanded;

  private Preparer(Text spec) {
    this.spec = spec;
    this.settings = new Settings.Builder(spec);
  }

  /**
   * Prepares {@code program}, the tree of {@code spec}.
   *
   * @throws IrisException for the first source error in source order, among those that preparation
   *     finds and the one that the parser kept
   * @throws Refusal for the first form, in source order, that a later task implements
   * @throws IllegalStateException for a resource stop, when the reader spec nests too deeply or
   *     expands to too many readers
   */
  public static Prepared prepare(Text spec, Ast.Program program) {
    var preparer = new Preparer(spec);
    Ast.Deferred deferred = program.deferred();
    if (deferred == null) {
      return preparer.root(program);
    }
    int start = deferred.region().start();
    try {
      preparer.root(program);
    } catch (IrisException e) {
      Span span = e.error().specSpan();
      if (span != null && span.start() < start) {
        throw e;
      }
    } catch (Refusal e) {
      if (e.region().start() < start) {
        throw e;
      }
    }
    throw deferred.failure();
  }

  private Prepared root(Ast.Program program) {
    Scope.Fields record = new Scope.Fields(startColumns++);
    Scope scope = Scope.block(null, 0, record);
    Statements root = statements(program.statements(), scope, Context.TOKENS);
    return new Prepared(
        spec,
        record.shape(),
        new Plan.Block(root.actions(), 0, record.starts),
        settings.build(),
        new Prepared.Counts(valueColumns, offsetColumns, startColumns, slots, depths),
        checks ? spannedColumns : Set.of(),
        checks,
        literals);
  }

  IrisException error(ErrorCode code, String message, Region region) {
    return spec.sourceError(code, message, region);
  }

  /** Returns the index of string literal {@code value} among the literals of a read. */
  int literal(String value) {
    Integer index = literalIndices.get(value);
    if (index == null) {
      index = literals.size();
      literals.add(value);
      literalIndices.put(value, index);
    }
    return index;
  }

  /** Allocates a slot. */
  int slot() {
    return slots++;
  }

  /** Keeps the input span of every scalar of {@code shape}, which a check can select. */
  void span(Shape shape) {
    switch (shape) {
      case Shape.ScalarShape scalar -> spannedColumns.add(scalar.column());
      case Shape.Rows rows -> span(rows.element());
      case Shape.RecordShape record -> record.fields().forEach(this::span);
    }
  }

  /** The actions of a block and how its first input operation starts. */
  private record Statements(List<Plan.Action> actions, Start start) {}

  /** The plan of a reader, the shape of its result and how it starts. */
  private record Readied(Plan.Reader plan, Shape shape, Start start) {}

  private static Start first(Start current, Start next) {
    return current == Start.NONE ? next : current;
  }

  private Statements statements(List<Ast.Statement> statements, Scope scope, Context context) {
    List<Plan.Action> actions = new ArrayList<>();
    Start start = Start.NONE;
    boolean executable = false;
    boolean first = true;
    for (Ast.Statement statement : statements) {
      LargeStack.stopIfInterrupted();
      boolean late = executable;
      boolean leading = first;
      first = false;
      executable |= !(statement instanceof Ast.Setting || statement instanceof Ast.TypeDefinition);
      switch (statement) {
        case Ast.Pending pending -> throw pending.refusal();
        case Ast.Misplaced(Region keyword, String problem) ->
            throw error(ErrorCode.E_SOURCE_CONTEXT, problem, keyword);
        case Ast.Setting setting -> settings.add(setting, leading, late);
        case Ast.FieldDeclaration(Ast.Name name, Ast.Reader reader) -> {
          boolean discarded = name.text().equals("_");
          if (!discarded) {
            declare(name, scope);
          }
          Readied readied = reader(reader, scope, context);
          if (!discarded) {
            scope.addField(name.text(), readied.shape());
          }
          actions.add(new Plan.ReadField(discarded ? null : name.text(), readied.plan()));
          start = first(start, readied.start());
        }
        case Ast.Computed(Ast.Name name, Expression value) -> {
          checkLocalName(name);
          declare(name, scope);
          Plan.Expr prepared = expressions.expression(value, scope);
          Type.Scalar type = Expressions.scalar(prepared);
          if (type == null) {
            throw Step.SEVEN.refuse("a computed record or array field", name.region());
          }
          int column = valueColumns++;
          scope.addField(name.text(), new Shape.ScalarShape(column, type, scope.record().starts));
          actions.add(new Plan.Compute(name.text(), prepared, column));
        }
        case Ast.Local(Ast.Name name, Expression value) -> {
          declareLocal(name, scope);
          Plan.Expr prepared = expressions.expression(value, scope);
          int slot = slot();
          scope.bind(name.text(), new Scope.Slot(slot, Expressions.type(prepared)));
          actions.add(new Plan.Local(name.text(), prepared, slot));
        }
        case Ast.TypeDefinition(Ast.Name name, Ast.Reader reader) -> {
          declareLocal(name, scope);
          Scope view = scope.view();
          checkDefinition(reader, view);
          scope.bind(name.text(), new Scope.TypeName(reader, view));
        }
        case Ast.Check(Region keyword, Expression condition, Ast.Path at, String message) -> {
          checks = true;
          Plan.Expr prepared = expressions.condition(condition, scope);
          Plan.Load location = at == null ? null : expressions.location(at, scope);
          actions.add(new Plan.Check(keyword, prepared, location, message));
        }
        case Ast.Expect(Ast.Literal token) -> {
          actions.add(
              new Plan.Expect(token.region(), token.value().getBytes(StandardCharsets.UTF_8)));
          start = first(start, Start.TOKEN);
        }
        case Ast.SkipBlankLines(Region keyword) -> {
          startsLine(keyword, context);
          actions.add(new Plan.SkipBlankLines(keyword));
          start = first(start, Start.LINE);
        }
        case Ast.InlinePattern(Region keyword, Ast.Pattern pattern) -> {
          startsLine(keyword, context);
          List<Plan.Part> parts = pattern(pattern, scope);
          actions.add(
              new Plan.Run(
                  new Plan.PatternLine(
                      keyword, pattern.source().region(), parts, scope.depth(), -1)));
          start = first(start, Start.LINE);
        }
        case Ast.InlineLine(Region keyword, Ast.Block block) -> {
          startsLine(keyword, context);
          enter();
          Statements inner = statements(block.statements(), scope.inner(), Context.LINE);
          nesting--;
          actions.add(
              new Plan.Run(
                  new Plan.Line(keyword, new Plan.Block(inner.actions(), scope.depth(), -1))));
          start = first(start, Start.LINE);
        }
        case Ast.LineOf(Region keyword, Ast.Literal symbol) -> {
          startsLine(keyword, context);
          if (symbol.value().codePointCount(0, symbol.value().length()) != 1
              || symbol.value().equals(" ")
              || symbol.value().equals("\t")) {
            throw error(
                ErrorCode.E_SOURCE_PATTERN,
                "line of needs one character that is no space or tab",
                symbol.region());
          }
          actions.add(
              new Plan.LineOf(
                  keyword, symbol.region(), symbol.value().getBytes(StandardCharsets.UTF_8)));
          start = first(start, Start.LINE);
        }
      }
    }
    return new Statements(List.copyOf(actions), start);
  }

  /**
   * Checks a named reader's definition where it stands, in a context that allows both line and
   * token reading, without keeping the columns and slots it allocates.
   */
  private void checkDefinition(Ast.Reader reader, Scope view) {
    int values = valueColumns;
    int offsets = offsetColumns;
    int starts = startColumns;
    int savedSlots = slots;
    Set<Integer> spanned = new HashSet<>(spannedColumns);
    reader(reader, view, Context.EITHER);
    valueColumns = values;
    offsetColumns = offsets;
    startColumns = starts;
    slots = savedSlots;
    spannedColumns = spanned;
  }

  /** Requires that a construct that starts a physical line is not inside a bounded line. */
  private void startsLine(Region keyword, Context context) {
    if (context == Context.LINE) {
      throw error(
          ErrorCode.E_SOURCE_CONTEXT, "this cannot start a new line inside a line reader", keyword);
    }
  }

  /** Checks that {@code name} can be declared as a field in {@code scope}. */
  private void declare(Ast.Name name, Scope scope) {
    String text = name.text();
    if (RESERVED.contains(text)) {
      throw error(
          ErrorCode.E_SOURCE_NAME,
          "'" + text + "' is reserved and cannot name a field",
          name.region());
    }
    if (scope.declares(text)) {
      throw error(
          ErrorCode.E_SOURCE_DUPLICATE,
          "'" + text + "' is already declared in this block",
          name.region());
    }
  }

  /** Checks that {@code name} can be declared as a local value or named reader in {@code scope}. */
  private void declareLocal(Ast.Name name, Scope scope) {
    checkLocalName(name);
    declare(name, scope);
  }

  /** Checks that {@code name} can name a local value, index, binder or named reader. */
  void checkLocalName(Ast.Name name) {
    if (name.text().equals("_") || RESERVED.contains(name.text())) {
      throw error(ErrorCode.E_SOURCE_NAME, "'" + name.text() + "' is reserved here", name.region());
    }
  }

  /** Enters the preparation of a reader, or stops if it nests too deeply or there are too many. */
  private void enter() {
    LargeStack.stopIfInterrupted();
    Parser.checkNesting(++nesting);
    if (expansions > 0 && ++expanded > MAX_READERS) {
      throw new IllegalStateException(
          "resource stop: the named readers expand to more than " + MAX_READERS + " readers");
    }
  }

  private Readied reader(Ast.Reader reader, Scope scope, Context context) {
    enter();
    Readied readied = readied(reader, scope, context);
    nesting--;
    return readied;
  }

  private Readied readied(Ast.Reader reader, Scope scope, Context context) {
    return switch (reader) {
      case Ast.Pending pending -> throw pending.refusal();
      case Ast.IntReader(Region region) ->
          scalar(new Plan.Scalar(Plan.ScalarKind.INT, column(), null, null, false, null, region));
      case Ast.RangeReader range -> scalar(range(range, scope, column()));
      case Ast.Adjusted(Ast.Reader inner, Region subtract, Expression amount, Region region) -> {
        Plan.Scalar scalar = (Plan.Scalar) readied(inner, scope, context).plan();
        Plan.Expr prepared =
            expressions.typed(
                amount, scope, Type.Scalar.INT, "an adjustment must be an int", subtract);
        yield scalar(
            new Plan.Scalar(
                scalar.kind(),
                scalar.column(),
                scalar.low(),
                scalar.high(),
                scalar.highExclusive(),
                new Plan.Adjustment(prepared, subtract),
                scalar.region()));
      }
      case Ast.TextReader(Ast.TextForm form, Region region) -> text(form, region, context);
      case Ast.Block(List<Ast.Statement> statements, Region region) -> {
        int depth = scope.depth() + 1;
        depths = Math.max(depths, depth + 1);
        Scope.Fields record = new Scope.Fields(startColumns++);
        Statements prepared = statements(statements, Scope.block(scope, depth, record), context);
        yield new Readied(
            new Plan.Block(prepared.actions(), depth, record.starts),
            record.shape(),
            prepared.start());
      }
      case Ast.Line(Region keyword, Ast.Reader body, Region region) -> {
        startsLine(keyword, context);
        Readied readied = reader(body, scope, Context.LINE);
        yield new Readied(new Plan.Line(keyword, readied.plan()), readied.shape(), Start.LINE);
      }
      case Ast.PatternLine(Region keyword, Ast.Pattern pattern, Region region) -> {
        startsLine(keyword, context);
        int depth = scope.depth() + 1;
        depths = Math.max(depths, depth + 1);
        Scope.Fields record = new Scope.Fields(startColumns++);
        List<Plan.Part> parts = pattern(pattern, Scope.block(scope, depth, record));
        yield new Readied(
            new Plan.PatternLine(keyword, pattern.source().region(), parts, depth, record.starts),
            record.shape(),
            Start.LINE);
      }
      case Ast.Repeat repeat -> repeat(repeat, scope, context);
      case Ast.Matrix matrix -> matrix(matrix, scope, context);
      case Ast.NamedReader(Ast.Name name) -> {
        Scope.Binding binding = scope.lookup(name.text());
        if (binding == null) {
          throw error(
              ErrorCode.E_SOURCE_NAME, "unknown reader '" + name.text() + "'", name.region());
        }
        if (!(binding instanceof Scope.TypeName(Ast.Reader definition, Scope view))) {
          throw error(ErrorCode.E_SOURCE_TYPE, "a value is not a reader", name.region());
        }
        expansions++;
        Readied readied = reader(definition, view.at(scope), context);
        expansions--;
        yield readied;
      }
    };
  }

  private int column() {
    return valueColumns++;
  }

  private static Readied scalar(Plan.Scalar scalar) {
    Type.Scalar type = scalar.kind() == Plan.ScalarKind.INT ? Type.Scalar.INT : Type.Scalar.STRING;
    Start start = scalar.kind() == Plan.ScalarKind.RAW ? Start.RAW : Start.TOKEN;
    return new Readied(scalar, new Shape.ScalarShape(scalar.column(), type, -1), start);
  }

  private Plan.Scalar range(Ast.RangeReader range, Scope scope, int column) {
    Expression low = range.low();
    Expression high = range.high();
    Region region = range.region();
    String message = "a range bound must be an int";
    return new Plan.Scalar(
        Plan.ScalarKind.INT,
        column,
        low == null ? null : expressions.typed(low, scope, Type.Scalar.INT, message, region),
        high == null ? null : expressions.typed(high, scope, Type.Scalar.INT, message, region),
        range.highExclusive(),
        null,
        region);
  }

  private Readied text(Ast.TextForm form, Region region, Context context) {
    Plan.ScalarKind kind =
        switch (form) {
          case WORD -> Plan.ScalarKind.WORD;
          case REST -> Plan.ScalarKind.REST;
          case RAW -> Plan.ScalarKind.RAW;
        };
    if (kind != Plan.ScalarKind.WORD && context == Context.TOKENS) {
      throw error(ErrorCode.E_SOURCE_CONTEXT, "this reader needs a bounded line", region);
    }
    return scalar(new Plan.Scalar(kind, column(), null, null, false, null, region));
  }

  private Readied repeat(Ast.Repeat repeat, Scope scope, Context context) {
    int offsets = offsetColumns++;
    int starts = startColumns++;
    Plan.Count count;
    Readied element;
    int index = -1;
    Start start;
    switch (repeat.count()) {
      case Ast.Times(Expression times, Ast.Name name) -> {
        Plan.Expr prepared =
            expressions.typed(
                times, scope, Type.Scalar.INT, "a count must be an int", times.region());
        Scope elementScope = scope;
        if (name != null) {
          checkLocalName(name);
          elementScope = scope.inner();
          index = slot();
          elementScope.bind(name.text(), new Scope.Slot(index, Type.Scalar.INT));
        }
        count = new Plan.Times(prepared, times.region());
        element = reader(repeat.element(), elementScope, context);
        start = element.start();
      }
      case Ast.ReadCount(Ast.RangeReader range) -> {
        count = new Plan.ReadCount(range(range, scope, -1));
        element = reader(repeat.element(), scope, context);
        start = Start.TOKEN;
      }
      case Ast.Open(Region brackets) -> {
        element = reader(repeat.element(), scope, context);
        if (element.start() == Start.NONE) {
          throw error(
              ErrorCode.E_SOURCE_CONTEXT,
              "an open repetition needs an element that reads input",
              brackets);
        }
        if (element.plan() instanceof Plan.Scalar scalar && scalar.readsLine()) {
          throw error(
              ErrorCode.E_SOURCE_CONTEXT,
              "an open repetition cannot read the whole line",
              scalar.region());
        }
        boolean lines = context != Context.LINE && element.start() == Start.LINE;
        count = new Plan.Open(brackets, lines ? lineKeyword(element.plan()) : null);
        start = lines ? Start.LINE : Start.TOKEN;
      }
      case Ast.UntilBlank(Region until, boolean orEof) -> {
        element = reader(repeat.element(), scope, context);
        if (settings.ignoresBlankLines()) {
          throw error(
              ErrorCode.E_SOURCE_CONTEXT,
              "a blank line cannot end an array when blank lines are ignored",
              until);
        }
        startsLine(until, context);
        if (element.start() != Start.LINE) {
          throw error(
              ErrorCode.E_SOURCE_CONTEXT,
              "an array up to a blank line needs elements that read whole lines",
              until);
        }
        count = new Plan.UntilBlank(until, orEof);
        start = Start.LINE;
      }
      case Ast.UntilSentinel(Region until, Expression sentinel) -> {
        element = reader(repeat.element(), scope, context);
        count = sentinel(until, sentinel, element.plan(), readerRegion(repeat.element(), scope));
        start = Start.TOKEN;
      }
    }
    return new Readied(
        new Plan.Repeat(count, offsets, element.plan(), index, starts),
        new Shape.ArrayShape(offsets, element.shape(), starts),
        start);
  }

  private Readied matrix(Ast.Matrix matrix, Scope scope, Context context) {
    Plan.Times rows = dimension(matrix.rows(), scope);
    Plan.Times columns = dimension(matrix.columns(), scope);
    Region keyword = matrix.keyword();
    if (keyword != null) {
      startsLine(keyword, context);
    }
    Readied cell = reader(matrix.cell(), scope, context);
    if (!(cell.plan() instanceof Plan.Scalar scalar) || scalar.kind() != Plan.ScalarKind.INT) {
      throw error(
          ErrorCode.E_SOURCE_TYPE,
          "a matrix reads numeric cells",
          readerRegion(matrix.cell(), scope));
    }
    var row = new Shape.ArrayShape(offsetColumns++, cell.shape(), startColumns++);
    var shape = new Shape.MatrixShape(offsetColumns++, row, column(), startColumns++);
    return new Readied(
        new Plan.Matrix(rows, columns, matrix.boundary(), keyword, scalar, shape),
        shape,
        keyword == null ? Start.TOKEN : Start.LINE);
  }

  private Plan.Times dimension(Expression size, Scope scope) {
    Plan.Expr prepared =
        expressions.typed(
            size, scope, Type.Scalar.INT, "a matrix dimension must be an int", size.region());
    return new Plan.Times(prepared, size.region());
  }

  /** Returns the keyword that starts the line of {@code reader}, or null if it starts none. */
  private static @Nullable Region lineKeyword(Plan.Reader reader) {
    return switch (reader) {
      case Plan.Scalar scalar -> null;
      case Plan.Line line -> line.keyword();
      case Plan.PatternLine line -> line.keyword();
      case Plan.Matrix matrix -> matrix.keyword();
      case Plan.Repeat repeat ->
          switch (repeat.count()) {
            case Plan.Open open -> open.line();
            case Plan.UntilBlank until -> until.until();
            default -> lineKeyword(repeat.element());
          };
      case Plan.Block block -> {
        for (Plan.Action action : block.actions()) {
          Region keyword =
              switch (action) {
                case Plan.ReadField field -> lineKeyword(field.reader());
                case Plan.Run run -> lineKeyword(run.reader());
                case Plan.SkipBlankLines skip -> skip.keyword();
                case Plan.LineOf line -> line.keyword();
                default -> null;
              };
          if (keyword != null) {
            yield keyword;
          }
        }
        yield null;
      }
    };
  }

  /**
   * Returns the region that reports that {@code reader} has the wrong type for its place: the
   * reader, or its prefix if it is a line or a repetition, in its definition if it has a name.
   */
  private static Region readerRegion(Ast.Reader reader, Scope scope) {
    return switch (reader) {
      case Ast.Repeat repeat -> repeat.prefix();
      case Ast.Adjusted adjusted -> adjusted.scalar().region();
      case Ast.Line line -> line.keyword();
      case Ast.PatternLine line -> line.keyword();
      case Ast.NamedReader(Ast.Name name)
          when scope.lookup(name.text()) instanceof Scope.TypeName(Ast.Reader named, Scope view) ->
          readerRegion(named, view);
      default -> reader.region();
    };
  }

  private Plan.Count sentinel(
      Region until, Expression sentinel, Plan.Reader element, Region elementRegion) {
    if (sentinel instanceof Ast.Pending pending) {
      throw pending.refusal();
    }
    Plan.ScalarKind kind = element instanceof Plan.Scalar scalar ? scalar.kind() : null;
    if (sentinel instanceof Ast.IntLiteral(long value, Region region)
        && kind == Plan.ScalarKind.INT) {
      return new Plan.UntilSentinel(until, value, null);
    }
    if (sentinel instanceof Ast.StringLiteral(String value, Region region)
        && kind == Plan.ScalarKind.WORD) {
      return new Plan.UntilSentinel(until, 0, value.getBytes(StandardCharsets.UTF_8));
    }
    throw error(
        ErrorCode.E_SOURCE_TYPE, "the sentinel does not match the element reader", elementRegion);
  }

  /** Prepares the parts of a pattern, declaring its captures as fields of {@code target}. */
  private List<Plan.Part> pattern(Ast.Pattern pattern, Scope target) {
    List<Ast.Part> parts = pattern.parts();
    List<Plan.Part> prepared = new ArrayList<>();
    for (Ast.Part part : parts) {
      if (part instanceof Ast.Capture(Ast.Name name, Ast.NamedReader(Ast.Name reader))
          && RESERVED.contains(reader.text())) {
        throw error(
            ErrorCode.E_SOURCE_PATTERN,
            "a capture cannot read '" + reader.text() + "'",
            pattern.source().region());
      }
    }
    boolean inner = false;
    for (int k = 0; k < parts.size(); k++) {
      switch (parts.get(k)) {
        case Ast.Fixed(String text) ->
            prepared.add(new Plan.Fixed(text.getBytes(StandardCharsets.UTF_8)));
        case Ast.Blank blank -> prepared.add(new Plan.Blank(besideColon(parts, k), false));
        case Ast.Capture(Ast.Name name, Ast.Reader reader) -> {
          boolean discarded = name.text().equals("_");
          if (!discarded) {
            declare(name, target);
          }
          Readied readied = reader(reader, target, Context.LINE);
          if (!(readied.plan() instanceof Plan.Scalar scalar)
              || scalar.kind() == Plan.ScalarKind.RAW) {
            throw error(
                ErrorCode.E_SOURCE_TYPE, "a capture needs a scalar reader", reader.region());
          }
          if (!discarded) {
            target.addField(name.text(), readied.shape());
          }
          prepared.add(
              new Plan.Capture(discarded ? null : name.text(), scalar, delimiter(parts, k)));
          inner |= scalar.readsLine() && k + 1 < parts.size();
        }
      }
    }
    if (inner) {
      throw error(
          ErrorCode.E_SOURCE_PATTERN,
          "a rest capture must end the pattern",
          pattern.source().region());
    }
    int last = prepared.size() - 1;
    if (last > 0
        && prepared.get(last) instanceof Plan.Capture capture
        && capture.reader().readsLine()
        && prepared.get(last - 1) instanceof Plan.Blank(boolean optional, boolean before)) {
      prepared.set(last - 1, new Plan.Blank(optional, true));
    }
    return List.copyOf(prepared);
  }

  /** Returns whether the blank run at {@code k} is beside a literal colon. */
  private static boolean besideColon(List<Ast.Part> parts, int k) {
    boolean before =
        k > 0 && parts.get(k - 1) instanceof Ast.Fixed(String text) && text.endsWith(":");
    boolean after =
        k + 1 < parts.size()
            && parts.get(k + 1) instanceof Ast.Fixed(String text)
            && text.startsWith(":");
    return before || after;
  }

  /**
   * Returns the scalar that ends the token of the capture at {@code k} besides a blank: the first
   * scalar of literal text right after it, or a colon after optional blanks.
   */
  private static byte @Nullable [] delimiter(List<Ast.Part> parts, int k) {
    Ast.Part next = k + 1 < parts.size() ? parts.get(k + 1) : null;
    if (next instanceof Ast.Fixed(String text)) {
      return Character.toString(text.codePointAt(0)).getBytes(StandardCharsets.UTF_8);
    }
    if (next instanceof Ast.Blank && besideColon(parts, k + 1)) {
      return new byte[] {':'};
    }
    return null;
  }
}
