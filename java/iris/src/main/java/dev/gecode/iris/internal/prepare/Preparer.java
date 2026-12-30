package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.ResourceStopException;
import dev.gecode.iris.Span;
import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.Ast.Expression;
import dev.gecode.iris.internal.syntax.Declaration;
import dev.gecode.iris.internal.syntax.LargeStack;
import dev.gecode.iris.internal.syntax.Names;
import dev.gecode.iris.internal.syntax.Nesting;
import dev.gecode.iris.internal.syntax.Region;
import dev.gecode.iris.internal.syntax.Text;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Deque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.OptionalLong;
import java.util.Set;
import java.util.TreeSet;
import org.jspecify.annotations.Nullable;

/**
 * Prepares a parsed reader spec once, before any input: checks its settings, binds names in lexical
 * scopes, expands named readers, resolves and types every expression, checks reader contexts in
 * source order, and allocates the columns and slots of a read.
 *
 * <p>A named reader is checked where it is defined, in a context that allows both line and token
 * reading, and prepared again at each use, in the use's context and depth, with the names its
 * definition sees.
 */
public final class Preparer {
  /** The most decimal places of an exact decimal reader. */
  private static final int MAX_PLACES = 18;

  /** The most readers that the uses of named readers may expand to. */
  private static final int MAX_READERS = 1 << 18;

  /** The most branches of which a read tries each one. */
  private static final int FEW_BRANCHES = 8;

  /** Where a reader runs: in token mode, inside a bounded line, or in a named reader's body. */
  private enum Context {
    TOKENS,
    LINE,
    EITHER
  }

  /** How a reader's first input operation starts, for open repetition. */
  private enum Start {
    /** It reads nothing, or the two readers of a conditional start differently. */
    NONE,
    /** It reads a token, or the rest of a bounded line, first. */
    TOKEN,
    /** It starts at a line boundary. */
    LINE
  }

  private final Text spec;

  private final Facts facts = new Facts(this);
  private final Expressions expressions;
  private final Settings.Builder settings;
  private final Spans spans = new Spans();
  private final List<String> literals = new ArrayList<>();
  private final Map<String, Integer> literalIndices = new HashMap<>();

  /** The big integer literals in the order of their indices, zero first. */
  private final List<BigInteger> bigValues = new ArrayList<>(List.of(BigInteger.ZERO));

  private final Map<BigInteger, Integer> bigLiterals = new HashMap<>(Map.of(BigInteger.ZERO, 0));
  private final List<Prepared.Parameter> parameters = new ArrayList<>();

  /**
   * How far into the spec preparation has come: the start of the last statement that it began, or
   * the end of the body of {@code instances}. An error found from here on comes after everything
   * before this point, even if it lies in the definition of a reader that is used here.
   */
  private int reached;

  private int valueColumns;
  private int offsetColumns;
  private int startColumns;

  /** The start column of the record of an instance, or -1 outside {@code instances}. */
  private int instanceStarts = -1;

  private int slots;
  private int payloads;
  private int depths = 1;
  private boolean checks;

  /** The arms whose readers are being prepared, the innermost last. */
  private final Deque<OpenArm> openArms = new ArrayDeque<>();

  /** The number of levels around the next reader, with those around each named reader. */
  private int nesting;

  /** The number of named readers around the reader being prepared. */
  private int expansions;

  /** The number of readers prepared so far inside uses of named readers. */
  private int expanded;

  private Preparer(Text spec, Map<String, Expressions.Library> libraries) {
    this.spec = spec;
    this.expressions = new Expressions(this, facts, libraries);
    this.settings = new Settings.Builder(spec);
  }

  /**
   * Prepares {@code program}, the tree of {@code spec}, with the constants of {@code libraries}.
   *
   * @throws IrisException for the first library that cannot be registered, or else the first source
   *     error in source order, among those that preparation finds and the one that the parser kept
   * @throws ResourceStopException when the reader spec nests too deeply or expands to too many
   *     readers
   */
  public static Prepared prepare(Text spec, Ast.Program program, List<Declaration> libraries) {
    Ast.Deferred deferred = program.deferred();
    var preparer = new Preparer(spec, Expressions.libraries(libraries));
    if (deferred == null) {
      return preparer.root(program);
    }
    int start = deferred.region().start();
    try {
      preparer.root(program);
    } catch (IrisException e) {
      Span span = e.error().specSpan();
      if (span != null && Math.max(span.start(), preparer.reached) < start) {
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
        record.delivered(),
        new Plan.Block(root.actions(), 0, record.starts),
        settings.build(),
        counts(),
        checks ? spans.columns : Set.of(),
        checks,
        literals,
        List.copyOf(bigValues),
        parameters);
  }

  private Prepared.Counts counts() {
    return new Prepared.Counts(valueColumns, offsetColumns, startColumns, slots, depths, payloads);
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

  /** Returns the index of {@code value} among the big integer literals of a read. */
  int literal(BigInteger value) {
    int next = bigValues.size();
    Integer index = bigLiterals.putIfAbsent(value, next);
    if (index != null) {
      return index;
    }
    bigValues.add(value);
    return next;
  }

  /** Returns the value of the int or big integer {@code literal}. */
  BigInteger integer(Plan.Const literal) {
    return literal.type() == Type.Scalar.BIGINT
        ? bigValues.get(Math.toIntExact(literal.value()))
        : BigInteger.valueOf(literal.value());
  }

  /** Returns the start column of the record of {@code scope}. */
  private int starts(Scope scope) {
    return instanceStarts >= 0 && scope.depth() == 0 ? instanceStarts : scope.record().starts;
  }

  /** Allocates a slot. */
  int slot() {
    facts.slot(slots);
    return slots++;
  }

  /** Allocates an offsets column. */
  int offsets() {
    return offsetColumns++;
  }

  /**
   * The arm of a {@code sections} statement that binds a field.
   *
   * @param sections the keyword of the statement
   * @param index the number of the arm in it
   * @param once whether it occurs exactly once or has a default
   */
  record BoundArm(Region sections, int index, boolean once) {}

  /** An arm whose key bounds or reader are being prepared, and the earlier arms that these use. */
  private record OpenArm(Region sections, Set<Integer> uses) {}

  /**
   * Notes that the expression at {@code region} uses the field that {@code arm} binds. A use in a
   * later arm of the same sections makes it a prerequisite of that one, wherever in it the use
   * stands, also in a branch or a named reader that might not run.
   */
  void use(BoundArm arm, Region region) {
    for (OpenArm open : openArms) {
      if (open.sections().equals(arm.sections())) {
        if (!arm.once()) {
          throw error(
              ErrorCode.E_SOURCE_CONTEXT,
              "a section can only use an earlier one that occurs exactly once or has a default",
              region);
        }
        open.uses().add(arm.index());
        return;
      }
    }
  }

  /** Adds field {@code name} to the record of {@code scope}, with its value if it is computed. */
  private void addField(
      String name, Shape shape, Shape delivered, Plan.@Nullable Expr value, Scope scope) {
    scope.addField(name, shape, delivered, null);
    facts.field(name, value, scope);
  }

  /** The columns whose input spans a read keeps for its checks. */
  private static final class Spans {
    private final Set<Integer> columns = new HashSet<>();

    /** The records and the lists of arms whose columns are all among them, by identity. */
    private final Set<Object> complete = Collections.newSetFromMap(new IdentityHashMap<>());

    /** What was added to each of the sets, in order. */
    private final List<Integer> addedColumns = new ArrayList<>();

    private final List<Object> added = new ArrayList<>();

    void add(Shape shape) {
      switch (shape) {
        case Shape.ScalarShape scalar -> {
          if (columns.add(scalar.column())) {
            addedColumns.add(scalar.column());
          }
        }
        case Shape.Rows rows -> add(rows.element());
        case Shape.IndexedShape indexed -> add(indexed.element());
        case Shape.ChosenShape chosen -> {
          if (starts(chosen.arms())) {
            chosen.arms().present().forEach(this::add);
          }
        }
        case Shape.RecordShape record -> {
          if (starts(record)) {
            record.fields().forEach(this::add);
          }
        }
        case Shape.VariantShape variant -> {
          if (starts(variant.arms())) {
            variant.arms().forEach(arm -> add(arm.record()));
          }
        }
        case Shape.MissingShape missing -> {
          // It has no value.
        }
      }
    }

    /** Notes that every column of {@code values} is added, and returns whether that is new. */
    private boolean starts(Object values) {
      return complete.add(values) && added.add(values);
    }

    /** Returns these columns' state, to which {@link #restore} goes back. */
    int[] state() {
      return new int[] {addedColumns.size(), added.size()};
    }

    void restore(int[] state) {
      while (addedColumns.size() > state[0]) {
        columns.remove(addedColumns.removeLast());
      }
      while (added.size() > state[1]) {
        complete.remove(added.removeLast());
      }
    }
  }

  /** Keeps the input span of every scalar of {@code shape}, which a check can select. */
  void span(Shape shape) {
    spans.add(shape);
  }

  /** The actions of a block and how its first input operation starts. */
  private record Statements(List<Plan.Action> actions, Start start) {}

  /**
   * The plan of a reader, the shape of its value in expressions and in a result, and how it starts.
   */
  private record Readied(Plan.Reader plan, Shape shape, Shape delivered, Start start) {}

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
      reached = Math.max(reached, statement.start());
      boolean late = executable;
      boolean leading = first;
      first = false;
      executable |=
          !(statement instanceof Ast.Setting
              || statement instanceof Ast.TypeDefinition
              || statement instanceof Ast.Parameter);
      switch (statement) {
        case Ast.Parameter parameter -> parameter(parameter, scope);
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
            addField(name.text(), readied.shape(), readied.delivered(), null, scope);
          }
          actions.add(new Plan.ReadField(discarded ? null : name.text(), readied.plan()));
          start = first(start, readied.start());
        }
        case Ast.Computed(Ast.Name name, Expression value) -> {
          checkLocalName(name);
          declare(name, scope);
          Plan.Expr prepared = expressions.expression(value, scope);
          Shape shape = copy(Expressions.type(prepared));
          Shape delivered = facts.certain(prepared, scope) ? Shape.present(shape) : shape;
          addField(name.text(), shape, delivered, prepared, scope);
          actions.add(new Plan.Compute(name.text(), prepared, shape, starts(scope)));
        }
        case Ast.Local(Ast.Name name, Expression value) -> {
          declareLocal(name, scope);
          Plan.Expr prepared = expressions.expression(value, scope);
          int slot = slot();
          scope.bind(name.text(), new Scope.Slot(slot, Expressions.type(prepared)));
          facts.slot(slot, prepared, scope);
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
          facts.inCheck(true);
          Plan.Expr prepared = expressions.condition(condition, scope);
          // The path locates a false condition, so its facts do not hold there.
          Plan.Load location = at == null ? null : expressions.location(at, scope);
          facts.check(prepared, scope);
          facts.inCheck(false);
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
          Scope names = scope.inner();
          Statements inner = statements(block.statements(), names, Context.LINE);
          scope.keepFacts(names);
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
        case Ast.Sections sections -> {
          actions.add(sections(sections, scope, context));
          start = first(start, Start.LINE);
        }
        case Ast.Instances instances -> actions.add(instances(instances, scope));
      }
    }
    return new Statements(List.copyOf(actions), start);
  }

  /**
   * Prepares a parameter, whose reader takes one complete argument: a token scalar without an
   * adjustment, exact decimal places or an index mapping, so that a textual argument means what a
   * typed one does. The default sees earlier parameters.
   */
  private void parameter(Ast.Parameter parameter, Scope scope) {
    Ast.Name name = parameter.name();
    declareLocal(name, scope);
    Ast.Reader reader = parameter.reader();
    Readied readied = reader(reader, scope, Context.TOKENS);
    if (!(readied.plan() instanceof Plan.Scalar scalar) || readied.shape().layouts() != null) {
      throw error(
          ErrorCode.E_SOURCE_TYPE, "a parameter reads one token scalar", useRegion(reader, scope));
    }
    Region converted = null;
    if (scalar.adjustment() != null) {
      converted = reader instanceof Ast.Adjusted adjusted ? adjusted.subtract() : reader.region();
    } else if (scalar.kind() == Plan.ScalarKind.DECIMAL) {
      Region region = reader.region();
      converted =
          reader instanceof Ast.DecimalReader
              ? new Region(region.start(), region.start() + "decimal".length())
              : region;
    } else if (scalar.kind() == Plan.ScalarKind.INDEX) {
      Region as = reader instanceof Ast.Vocabulary vocabulary ? vocabulary.conversion() : null;
      converted = as == null ? reader.region() : as;
    }
    if (converted != null) {
      throw error(
          ErrorCode.E_SOURCE_CONTEXT,
          "a parameter has no adjustment, exact decimal or index mapping",
          converted);
    }
    Expression fallback = parameter.fallback();
    Plan.Expr prepared =
        fallback == null
            ? null
            : expressions.typed(
                fallback, scope, scalar.type(), "the default needs the parameter's type");
    int slot = slot();
    scope.bind(name.text(), new Scope.Slot(slot, scalar.type()));
    parameters.add(new Prepared.Parameter(name.text(), name.region(), scalar, prepared, slot));
  }

  /** Prepares the body of {@code instances} in a scope of its own after the prefix. */
  private Plan.Instances instances(Ast.Instances instances, Scope prefix) {
    Expression size = instances.count();
    Plan.Times count = null;
    if (size != null) {
      Plan.Expr prepared =
          expressions.typed(size, prefix, Type.Scalar.INT, "a count must be an int");
      count = new Plan.Times(prepared, Expressions.region(size));
    }
    Prepared.Counts before = counts();
    instanceStarts = startColumns++;
    facts.enterInstance();
    Scope scope = prefix.instance();
    enter();
    Statements body = statements(instances.block().statements(), scope, Context.TOKENS);
    nesting--;
    var block = new Plan.Block(body.actions(), scope.depth(), -1);
    Ast.Path path = instances.key();
    reached = Math.max(reached, instances.block().region().end());
    Plan.Load key = path == null ? null : key(path, scope);
    if (count == null && body.start() == Start.NONE) {
      throw error(
          ErrorCode.E_SOURCE_CONTEXT,
          "instances without a count need a body that reads input",
          instances.keyword());
    }
    Region line = count == null && body.start() == Start.LINE ? lineKeyword(block) : null;
    return new Plan.Instances(instances.keyword(), count, line, block, key, instanceStarts, before);
  }

  /** Prepares the key of an instance, which is resolved after the body. */
  private Plan.Load key(Ast.Path path, Scope scope) {
    if (expressions.expression(path, scope) instanceof Plan.Load key
        && (Plan.scalar(key) == Type.Scalar.INT || Plan.scalar(key) == Type.Scalar.STRING)) {
      return key;
    }
    throw error(ErrorCode.E_SOURCE_TYPE, "an instance key is an int or a string", path.region());
  }

  /**
   * Returns a shape with columns of its own for copies of the values of {@code type}, which keep
   * neither their decimal places nor their tables of layouts.
   */
  private Shape copy(Type type) {
    return switch (type) {
      case Type.Scalar scalar -> new Shape.ScalarShape(column(), scalar);
      case Shape.ScalarShape scalar -> copy(scalar.type());
      case Shape.IndexedShape indexed -> copyStored(indexed);
      case Shape.ChosenShape chosen -> copyStored(chosen);
      case Shape.MatrixShape matrix ->
          new Shape.MatrixShape(
              offsets(), (Shape.ArrayShape) copy(matrix.element()), column(), startColumns++);
      case Shape.Rows rows -> new Shape.ArrayShape(offsets(), copy(rows.element()), startColumns++);
      case Shape.RecordShape fields ->
          new Shape.RecordShape(
              fields.names(), fields.fields().stream().map(this::copy).toList(), startColumns++);
      case Shape.VariantShape variant ->
          new Shape.VariantShape(
              column(),
              variant.arms().stream()
                  .map(arm -> new Shape.ArmShape(arm.tag(), (Shape.RecordShape) copy(arm.record())))
                  .toList(),
              startColumns++);
      case Shape.MissingShape missing -> throw new IllegalStateException("no value: " + missing);
    };
  }

  private Shape copyStored(Shape stored) {
    Shape value = copy(stored.content());
    return stored.optional() ? new Shape.IndexedShape(column(), value, true) : value;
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
    int savedPayloads = payloads;
    int[] spanned = spans.state();
    reader(reader, view, Context.EITHER);
    valueColumns = values;
    offsetColumns = offsets;
    startColumns = starts;
    slots = savedSlots;
    payloads = savedPayloads;
    spans.restore(spanned);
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
    if (Names.isReserved(text)) {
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
    if (name.text().equals("_") || Names.isReserved(name.text())) {
      throw error(ErrorCode.E_SOURCE_NAME, "'" + name.text() + "' is reserved here", name.region());
    }
  }

  /** Stops if the reader spec nests too deeply for {@code expression} to stand here. */
  void checkNesting(Expression expression) {
    Nesting.check(nesting, Nesting.height(expression));
  }

  /** Enters a level, or stops if what is one may not stand here. */
  private void enterLevel() {
    Nesting.check(nesting);
    nesting++;
  }

  /** Enters the preparation of a reader, or stops if it nests too deeply or there are too many. */
  private void enter() {
    LargeStack.stopIfInterrupted();
    enterLevel();
    if (expansions > 0 && ++expanded > MAX_READERS) {
      throw new ResourceStopException(
          "the reader spec expands to too many fields, more than " + MAX_READERS + " readers");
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
      case Ast.IntReader(Region region) ->
          scalar(new Plan.Scalar(Plan.ScalarKind.INT, column(), region));
      case Ast.BigIntReader(Region region) ->
          scalar(new Plan.Scalar(Plan.ScalarKind.BIGINT, column(), region));
      case Ast.FloatReader(Region region) ->
          scalar(new Plan.Scalar(Plan.ScalarKind.FLOAT, column(), region));
      case Ast.DecimalReader decimal -> decimal(decimal, scope);
      case Ast.LayoutsReader layouts -> layouts(layouts);
      case Ast.RangeReader range -> scalar(range(range, scope, column()));
      case Ast.Adjusted(Ast.Reader inner, Region subtract, Expression amount, Region region) -> {
        Plan.Scalar scalar = (Plan.Scalar) readied(inner, scope, context).plan();
        if (scalar.type() != Type.Scalar.INT) {
          throw error(ErrorCode.E_SOURCE_TYPE, "only an int reader can subtract", subtract);
        }
        Plan.Expr prepared =
            expressions.typed(
                amount, scope, Type.Scalar.INT, "an adjustment must be an int", subtract);
        yield scalar(
            new Plan.Scalar(
                scalar.kind(),
                scalar.column(),
                scalar.places(),
                scalar.range(),
                new Plan.Adjustment(prepared, subtract),
                null,
                scalar.region()));
      }
      case Ast.TextReader(Ast.TextForm form, Region region) -> text(form, region, context);
      case Ast.Vocabulary vocabulary -> vocabulary(vocabulary);
      case Ast.Characters characters -> characters(characters, context);
      case Ast.Block(List<Ast.Statement> statements, Region region) -> {
        int depth = scope.depth() + 1;
        depths = Math.max(depths, depth + 1);
        Scope.Fields record = new Scope.Fields(startColumns++);
        Statements prepared = statements(statements, Scope.block(scope, depth, record), context);
        yield new Readied(
            new Plan.Block(prepared.actions(), depth, record.starts),
            record.shape(),
            record.delivered(),
            prepared.start());
      }
      case Ast.Line(Region keyword, Ast.Reader body, Region region) -> {
        startsLine(keyword, context);
        Readied readied = reader(body, scope, Context.LINE);
        yield new Readied(
            new Plan.Line(keyword, readied.plan()),
            readied.shape(),
            readied.delivered(),
            Start.LINE);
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
            record.delivered(),
            Start.LINE);
      }
      case Ast.Repeat repeat -> repeat(repeat, scope, context);
      case Ast.Matrix matrix -> matrix(matrix, scope, context);
      case Ast.KeyedRows keyed -> keyed(keyed, scope, context);
      case Ast.Conditional conditional -> conditional(conditional, scope, context);
      case Ast.Choice choice -> choice(choice, scope, context);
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

  /** Allocates a value column. */
  int column() {
    return valueColumns++;
  }

  private static Readied scalar(Plan.Scalar scalar) {
    return scalar(scalar, null);
  }

  private static Readied scalar(Plan.Scalar scalar, @Nullable List<Shape.CellLayout> layouts) {
    var shape = new Shape.ScalarShape(scalar.column(), scalar.type(), scalar.places(), layouts);
    return new Readied(scalar, shape, shape, Start.TOKEN);
  }

  private Readied vocabulary(Ast.Vocabulary vocabulary) {
    Ast.IntLiteral base = vocabulary.base();
    Map<String, Long> words = new HashMap<>();
    for (Ast.Literal word : vocabulary.words()) {
      String text = word.value();
      long value = base == null ? literal(text) : base.value() + words.size();
      if (words.putIfAbsent(text, value) != null) {
        throw error(
            ErrorCode.E_SOURCE_DUPLICATE, "'" + text + "' is already listed", word.region());
      }
    }
    return scalar(words(words, base, vocabulary.region()));
  }

  /** Returns the reader of {@code words}, or of their indices if there is a {@code base}. */
  private Plan.Scalar words(Map<String, Long> words, Ast.@Nullable IntLiteral base, Region region) {
    if (base != null && base.value() > Long.MAX_VALUE - (words.size() - 1)) {
      throw error(
          ErrorCode.E_SOURCE_NUMBER,
          "the last index is not a signed 64-bit integer",
          base.region());
    }
    Plan.ScalarKind kind = base == null ? Plan.ScalarKind.CHOICE : Plan.ScalarKind.INDEX;
    return new Plan.Scalar(kind, column(), -1, null, null, Map.copyOf(words), region);
  }

  private Readied characters(Ast.Characters characters, Context context) {
    needsLine(characters.keyword(), context);
    Ast.Alphabet alphabet = characters.alphabet();
    Plan.Scalar element =
        alphabet == null
            ? new Plan.Scalar(Plan.ScalarKind.WORD, column(), characters.region())
            : alphabet(alphabet, characters.region());
    int offsets = offsets();
    int starts = startColumns++;
    var shape = new Shape.ArrayShape(offsets, scalar(element).shape(), starts);
    return new Readied(
        new Plan.Characters(characters.keyword(), element, offsets, starts),
        shape,
        shape,
        Start.TOKEN);
  }

  private Plan.Scalar alphabet(Ast.Alphabet alphabet, Region region) {
    Ast.IntLiteral base = alphabet.base();
    Map<String, Long> symbols = new HashMap<>();
    for (Ast.Literal symbol : alphabet.symbols()) {
      String text = symbol.value();
      long value = base == null ? literal(text) : base.value() + symbols.size();
      if (symbols.putIfAbsent(text, value) != null) {
        throw error(
            ErrorCode.E_SOURCE_DUPLICATE,
            "the alphabet has this character already",
            symbol.region());
      }
    }
    if (symbols.isEmpty()) {
      throw error(
          ErrorCode.E_SOURCE_TYPE, "an alphabet has characters", alphabet.literal().region());
    }
    return words(symbols, base, region);
  }

  /** Requires that a reader of the rest of a line is, or may be, inside a bounded line. */
  private void needsLine(Region keyword, Context context) {
    if (context == Context.TOKENS) {
      throw error(ErrorCode.E_SOURCE_CONTEXT, "this reader needs a bounded line", keyword);
    }
  }

  private Readied layouts(Ast.LayoutsReader reader) {
    Map<String, Long> words = new HashMap<>();
    List<Shape.CellLayout> layouts = new ArrayList<>();
    for (Ast.Packing packing : reader.packings()) {
      String word = packing.word().value();
      if (words.putIfAbsent(word, (long) literal(word)) != null) {
        throw error(
            ErrorCode.E_SOURCE_DUPLICATE,
            "'" + word + "' already names a layout",
            packing.word().region());
      }
      layouts.add(new Shape.CellLayout(word, packing.order()));
    }
    return scalar(
        new Plan.Scalar(
            Plan.ScalarKind.CHOICE, column(), -1, null, null, Map.copyOf(words), reader.region()),
        List.copyOf(layouts));
  }

  private Readied decimal(Ast.DecimalReader decimal, Scope scope) {
    Ast.IntLiteral places = decimal.places();
    if (places.value() > MAX_PLACES) {
      throw error(
          ErrorCode.E_SOURCE_NUMBER,
          "a decimal has at most " + MAX_PLACES + " places",
          places.region());
    }
    Plan.Expr low = decimalBound(decimal.low(), scope);
    Plan.Expr high = decimalBound(decimal.high(), scope);
    return scalar(
        new Plan.Scalar(
            Plan.ScalarKind.DECIMAL,
            column(),
            (int) places.value(),
            low == null && high == null
                ? null
                : new Plan.Range(low, decimal.lowExclusive(), high, decimal.highExclusive()),
            null,
            null,
            decimal.region()));
  }

  private Plan.@Nullable Expr decimalBound(@Nullable Expression bound, Scope scope) {
    return bound == null
        ? null
        : expressions.typed(
            bound,
            scope,
            Type.Scalar.INT,
            "a bound of a decimal must be an int in units of its last place");
  }

  private Plan.Scalar range(Ast.RangeReader range, Scope scope, int column) {
    Plan.Expr low = range.low() == null ? null : expressions.expression(range.low(), scope);
    Plan.Expr high = range.high() == null ? null : expressions.expression(range.high(), scope);
    Type.Scalar lowType = low == null ? null : Expressions.number(low);
    Type.Scalar highType = high == null ? null : Expressions.number(high);
    Type.Scalar type = low == null ? highType : lowType;
    if (type == null || (high != null && highType != type)) {
      throw error(
          ErrorCode.E_SOURCE_TYPE,
          "the bounds of a range must be numbers of one type",
          range.region());
    }
    Plan.ScalarKind kind =
        switch (type) {
          case INT -> Plan.ScalarKind.INT;
          case BIGINT -> Plan.ScalarKind.BIGINT;
          case FLOAT -> Plan.ScalarKind.FLOAT;
          case BOOL, STRING -> throw new IllegalStateException("not a number: " + type);
        };
    return new Plan.Scalar(
        kind, column, new Plan.Range(low, false, high, range.highExclusive()), range.region());
  }

  private Readied text(Ast.TextForm form, Region region, Context context) {
    Plan.ScalarKind kind =
        switch (form) {
          case WORD -> Plan.ScalarKind.WORD;
          case REST -> Plan.ScalarKind.REST;
          case RAW -> Plan.ScalarKind.RAW;
        };
    if (kind != Plan.ScalarKind.WORD) {
      needsLine(region, context);
    }
    return scalar(new Plan.Scalar(kind, column(), region));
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
            expressions.typed(times, scope, Type.Scalar.INT, "a count must be an int");
        Scope elementScope = scope;
        if (name != null) {
          checkLocalName(name);
          elementScope = scope.inner();
          index = slot();
          elementScope.bind(name.text(), new Scope.Slot(index, Type.Scalar.INT));
        }
        count = new Plan.Times(prepared, Expressions.region(times));
        element = reader(repeat.element(), elementScope, context);
        start = element.start();
      }
      case Ast.ReadCount(Ast.RangeReader range) -> {
        Plan.Scalar read = range(range, scope, -1);
        if (read.type() != Type.Scalar.INT) {
          throw error(ErrorCode.E_SOURCE_TYPE, "a count must be an int", range.region());
        }
        count = new Plan.ReadCount(read);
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
        Region whole = wholeLine(element.plan());
        if (whole != null) {
          throw error(
              ErrorCode.E_SOURCE_CONTEXT, "an open repetition cannot read the whole line", whole);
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
        new Shape.ArrayShape(offsets, element.delivered(), starts),
        start);
  }

  /** Returns the keyword of {@code reader} if it reads the whole bounded line, or null. */
  private static @Nullable Region wholeLine(Plan.Reader reader) {
    return switch (reader) {
      case Plan.Scalar scalar when scalar.readsLine() -> scalar.region();
      case Plan.Characters characters -> characters.keyword();
      default -> null;
    };
  }

  private Readied matrix(Ast.Matrix matrix, Scope scope, Context context) {
    Plan.Times rows = dimension(matrix.rows(), scope);
    Plan.Times columns = dimension(matrix.columns(), scope);
    Ast.Layout layout = matrix.layout();
    Plan.Packed packed = layout == null ? null : packed(layout, scope);
    Region keyword = matrix.keyword();
    if (keyword != null) {
      startsLine(keyword, context);
    }
    Readied cell = reader(matrix.cell(), scope, context);
    if (!(cell.plan() instanceof Plan.Scalar scalar) || !isNumber(scalar.kind())) {
      throw error(
          ErrorCode.E_SOURCE_TYPE, "a matrix reads numeric cells", useRegion(matrix.cell(), scope));
    }
    var row = new Shape.ArrayShape(offsetColumns++, cell.shape(), startColumns++);
    var shape = new Shape.MatrixShape(offsetColumns++, row, column(), startColumns++);
    return new Readied(
        new Plan.Matrix(rows, columns, packed, matrix.boundary(), keyword, scalar, shape),
        shape,
        shape,
        keyword == null ? Start.TOKEN : Start.LINE);
  }

  /** Returns whether {@code kind} reads a number, rather than the index of a word. */
  private static boolean isNumber(Plan.ScalarKind kind) {
    return switch (kind) {
      case INT, BIGINT, FLOAT, DECIMAL -> true;
      case WORD, REST, RAW, CHOICE, INDEX -> false;
    };
  }

  /** Prepares the layout of a matrix: a present word with one table of cell orders. */
  private Plan.Packed packed(Ast.Layout layout, Scope scope) {
    Plan.Expr word = expressions.expression(layout.path(), scope);
    if (word instanceof Plan.Load load
        && load.root() instanceof Plan.FieldRoot
        && load.type() instanceof Shape shape
        && !shape.optional()) {
      List<Shape.CellLayout> layouts = shape.layouts();
      if (layouts != null) {
        Map<String, Ast.CellOrder> orders = new HashMap<>();
        layouts.forEach(entry -> orders.put(entry.word(), entry.order()));
        return new Plan.Packed(word, Map.copyOf(orders), layout.keyword());
      }
    }
    throw error(
        ErrorCode.E_SOURCE_TYPE,
        "a layout needs a present value that one layouts reader read",
        layout.path().region());
  }

  private Readied keyed(Ast.KeyedRows keyed, Scope scope, Context context) {
    startsLine(keyed.line(), context);
    Expression size = keyed.count();
    Plan.Expr count = expressions.typed(size, scope, Type.Scalar.INT, "a count must be an int");
    int offsets = offsets();
    int starts = startColumns++;
    Readied row = reader(keyed.block(), scope, Context.LINE);
    Plan.Block block = (Plan.Block) row.plan();
    List<Plan.Action> actions = block.actions();
    Ast.Name name = keyed.key();
    if (actions.isEmpty()
        || !(actions.getFirst() instanceof Plan.ReadField key)
        || !name.text().equals(key.name())
        || !(key.reader() instanceof Plan.Scalar scalar)
        || scalar.kind() != Plan.ScalarKind.INT) {
      throw error(
          ErrorCode.E_SOURCE_TYPE,
          "the first statement of a keyed row must read this key as an int",
          name.region());
    }
    int index = column();
    return new Readied(
        new Plan.KeyedRows(
            keyed.keyword(),
            new Plan.Times(count, Expressions.region(size)),
            keyed.base(),
            keyed.line(),
            key,
            new Plan.Block(actions.subList(1, actions.size()), block.depth(), block.starts()),
            offsets,
            index,
            payloads++,
            starts),
        new Shape.ArrayShape(offsets, new Shape.IndexedShape(index, row.shape(), false), starts),
        new Shape.ArrayShape(
            offsets, new Shape.IndexedShape(index, row.delivered(), false), starts),
        Start.LINE);
  }

  private Readied conditional(Ast.Conditional conditional, Scope scope, Context context) {
    Plan.Expr condition = expressions.condition(conditional.condition(), scope);
    Readied then = branch(conditional.then(), condition, true, scope, context);
    Readied otherwise = branch(conditional.otherwise(), condition, false, scope, context);
    if (!then.shape().schema().equals(otherwise.shape().schema())) {
      throw error(
          ErrorCode.E_SOURCE_TYPE,
          "the readers of a conditional must read values of one type",
          conditional.keyword());
    }
    // A check inside one reader establishes nothing about a value that the other one reads.
    boolean narrowed = then.delivered().schema().equals(otherwise.delivered().schema());
    int index = column();
    var plan =
        new Plan.Conditional(
            condition, index, then.plan(), payloads++, otherwise.plan(), payloads++);
    return new Readied(
        plan,
        new Shape.ChosenShape(index, List.of(then.shape(), otherwise.shape())),
        new Shape.ChosenShape(
            index,
            narrowed
                ? List.of(then.delivered(), otherwise.delivered())
                : List.of(then.shape(), otherwise.shape())),
        then.start() == otherwise.start() ? then.start() : Start.NONE);
  }

  /** Prepares a reader of a conditional, which knows what the condition tells. */
  private Readied branch(
      Ast.Reader reader, Plan.Expr condition, boolean value, Scope scope, Context context) {
    Scope.Assumed assumed = scope.assumed();
    facts.suppose(condition, value, scope);
    Readied readied = reader(reader, scope, context);
    scope.forget(assumed);
    return readied;
  }

  private Readied choice(Ast.Choice choice, Scope scope, Context context) {
    if (choice.branches().isEmpty()) {
      throw error(
          ErrorCode.E_SOURCE_SYNTAX, "a choice needs at least one branch", choice.keyword());
    }
    boolean lines = choice.branches().getFirst().line() != null;
    List<Plan.Branch> branches = new ArrayList<>();
    List<Shape.ArmShape> arms = new ArrayList<>();
    List<Shape.ArmShape> delivered = new ArrayList<>();
    Set<String> tags = new HashSet<>();
    Set<List<Spelling>> spellings = new HashSet<>();
    int depth = scope.depth() + 1;
    depths = Math.max(depths, depth + 1);
    for (Ast.Branch branch : choice.branches()) {
      Ast.Pattern pattern = branch.pattern();
      if (pattern == null && branches.size() + 1 < choice.branches().size()) {
        throw error(
            ErrorCode.E_SOURCE_CONTEXT, "only the last branch can be the fallback", branch.head());
      }
      String tag = branch.tag().text();
      if (tag.equals("_")) {
        throw error(ErrorCode.E_SOURCE_NAME, "'_' cannot name an arm", branch.tag().region());
      }
      if (!tags.add(tag)) {
        throw error(
            ErrorCode.E_SOURCE_DUPLICATE,
            "'" + tag + "' already names an arm",
            branch.tag().region());
      }
      if (branch.line() != null) {
        startsLine(branch.line(), context);
      }
      if (pattern != null && lines != (branch.line() != null)) {
        throw error(
            ErrorCode.E_SOURCE_CONTEXT,
            "every pattern of a choice must match a line, or every one a token",
            pattern.source().region());
      }
      // The record of an arm nests in the variant.
      enterLevel();
      Scope.Fields record = new Scope.Fields(startColumns++);
      Scope inner = Scope.block(scope, depth, record);
      List<Plan.Part> parts = pattern == null ? null : pattern(pattern, inner);
      Statements body = statements(branch.block().statements(), inner, context);
      nesting--;
      if (pattern != null && parts != null) {
        checkBranch(pattern, parts, lines, spellings);
      }
      branches.add(
          new Plan.Branch(parts, new Plan.Block(body.actions(), depth, record.starts), payloads++));
      arms.add(new Shape.ArmShape(tag, record.shape()));
      delivered.add(new Shape.ArmShape(tag, record.delivered()));
    }
    int index = column();
    int starts = startColumns++;
    return new Readied(
        new Plan.Choice(
            choice.keyword(), lines, List.copyOf(branches), leading(branches), index, starts),
        new Shape.VariantShape(index, arms, starts),
        new Shape.VariantShape(index, delivered, starts),
        lines ? Start.LINE : Start.TOKEN);
  }

  /**
   * Returns the literal text with which the pattern of each branch starts, or null for a few
   * branches. The fallback starts with none.
   */
  private static @Nullable Prefixes leading(List<Plan.Branch> branches) {
    if (branches.size() <= FEW_BRANCHES) {
      return null;
    }
    List<byte[]> texts = new ArrayList<>(branches.size());
    for (Plan.Branch branch : branches) {
      List<Plan.Part> parts = branch.parts();
      texts.add(leadingText(parts == null ? List.of() : parts).getBytes(StandardCharsets.UTF_8));
    }
    return new Prefixes(texts);
  }

  /** Returns the literal text before the first capture, as {@link Prefixes} normalizes it. */
  private static String leadingText(List<Plan.Part> parts) {
    var text = new StringBuilder();
    boolean blank = false;
    for (Plan.Part part : parts) {
      switch (part) {
        case Plan.Fixed(byte[] fixed) -> {
          if (blank) {
            text.append(' ');
          }
          blank = false;
          text.append(new String(fixed, StandardCharsets.UTF_8));
        }
        // A blank before a capture can be absent.
        case Plan.Blank(boolean optional, boolean beforeRest) -> blank = !optional;
        case Plan.Capture capture -> {
          return text.toString();
        }
      }
    }
    return text.toString();
  }

  /** Checks that a pattern can match one item, and one that no pattern before it matches first. */
  private void checkBranch(
      Ast.Pattern pattern, List<Plan.Part> parts, boolean lines, Set<List<Spelling>> earlier) {
    for (Plan.Part part : parts) {
      if (!lines && part instanceof Plan.Blank) {
        throw error(
            ErrorCode.E_SOURCE_PATTERN,
            "a pattern for a token has no blanks",
            pattern.source().region());
      }
      if (!lines && part instanceof Plan.Capture capture && capture.reader().readsLine()) {
        throw error(
            ErrorCode.E_SOURCE_CONTEXT,
            "a pattern for a token cannot read the rest of the line",
            capture.reader().region());
      }
    }
    if (!earlier.add(spellings(parts))) {
      throw error(
          ErrorCode.E_SOURCE_DUPLICATE,
          "an earlier pattern matches the same items",
          pattern.source().region());
    }
  }

  /**
   * What a part of a pattern matches.
   *
   * @param text the literal text before a capture or the end, with its blanks collapsed
   * @param capture what the capture reads, or null at the end
   * @param words the words of a vocabulary, or none
   */
  private record Spelling(String text, Plan.@Nullable ScalarKind capture, Set<String> words) {}

  /** Returns what {@code parts} match, whatever the names and bounds of the captures. */
  private static List<Spelling> spellings(List<Plan.Part> parts) {
    List<Spelling> spellings = new ArrayList<>();
    StringBuilder text = new StringBuilder();
    for (Plan.Part part : parts) {
      switch (part) {
        case Plan.Fixed(byte[] fixed) -> text.append(new String(fixed, StandardCharsets.UTF_8));
        case Plan.Blank blank -> text.append(' ');
        case Plan.Capture capture -> {
          Plan.Scalar reader = capture.reader();
          Plan.ScalarKind kind =
              switch (reader.kind()) {
                case INT, BIGINT -> Plan.ScalarKind.INT;
                case CHOICE, INDEX -> Plan.ScalarKind.CHOICE;
                case FLOAT, DECIMAL, WORD, REST, RAW -> reader.kind();
              };
          Map<String, Long> words = reader.words();
          spellings.add(
              new Spelling(
                  Labels.collapsed(text.toString()),
                  kind,
                  words == null ? Set.of() : words.keySet()));
          text.setLength(0);
        }
      }
    }
    spellings.add(new Spelling(Labels.collapsed(text.toString()), null, Set.of()));
    return spellings;
  }

  private Plan.Times dimension(Expression size, Scope scope) {
    Plan.Expr prepared =
        expressions.typed(size, scope, Type.Scalar.INT, "a matrix dimension must be an int");
    return new Plan.Times(prepared, Expressions.region(size));
  }

  /**
   * Returns the keyword that starts the line of {@code reader}, or null if it starts none. That of
   * a conditional is its first reader's, which reports a line missing before the condition is
   * known.
   */
  private static @Nullable Region lineKeyword(Plan.Reader reader) {
    return switch (reader) {
      case Plan.Scalar scalar -> null;
      case Plan.Characters characters -> null;
      case Plan.Line line -> line.keyword();
      case Plan.PatternLine line -> line.keyword();
      case Plan.Matrix matrix -> matrix.keyword();
      case Plan.KeyedRows keyed -> keyed.line();
      case Plan.Choice choice -> choice.lines() ? choice.keyword() : null;
      case Plan.Conditional conditional -> lineKeyword(conditional.then());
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
                case Plan.Sections sections -> sections.keyword();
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
      case Ast.Matrix matrix -> matrix.prefix();
      case Ast.Adjusted adjusted -> adjusted.scalar().region();
      case Ast.Line line -> line.keyword();
      case Ast.PatternLine line -> line.keyword();
      case Ast.NamedReader(Ast.Name name)
          when scope.lookup(name.text()) instanceof Scope.TypeName(Ast.Reader named, Scope view) ->
          readerRegion(named, view);
      default -> reader.region();
    };
  }

  /**
   * Returns the region that reports a reader where a scalar must stand: its name, if it has one.
   */
  private static Region useRegion(Ast.Reader reader, Scope scope) {
    return reader instanceof Ast.NamedReader ? reader.region() : readerRegion(reader, scope);
  }

  private Plan.Count sentinel(
      Region until, Expression sentinel, Plan.Reader element, Region elementRegion) {
    Plan.ScalarKind kind = element instanceof Plan.Scalar scalar ? scalar.kind() : null;
    if (sentinel instanceof Ast.IntLiteral(long value, boolean signed, Region region)
        && kind == Plan.ScalarKind.INT) {
      return new Plan.UntilSentinel(until, value, null);
    }
    if (sentinel instanceof Ast.BigLiteral(BigInteger value, boolean signed, Region region)
        && kind == Plan.ScalarKind.BIGINT) {
      return new Plan.UntilSentinel(until, literal(value), null);
    }
    if (sentinel instanceof Ast.StringLiteral(String value, Region region)
        && kind == Plan.ScalarKind.WORD) {
      return new Plan.UntilSentinel(until, 0, value.getBytes(StandardCharsets.UTF_8));
    }
    throw error(
        ErrorCode.E_SOURCE_TYPE, "the sentinel does not match the element reader", elementRegion);
  }

  private Plan.Sections sections(Ast.Sections sections, Scope scope, Context context) {
    startsLine(sections.keyword(), context);
    int required = scope.record().requirements.size();
    List<Plan.Arm> arms = new ArrayList<>();
    for (Ast.Arm arm : sections.arms()) {
      LargeStack.stopIfInterrupted();
      arms.add(arm(arm, sections, arms.size(), scope, context));
    }
    List<Labels.Label> labels = Labels.of(sections.arms());
    checkLabel(Labels.overlapping(labels), "this label overlaps an earlier one");
    List<Plan.Header> headers = new ArrayList<>(labels.size());
    for (int k = 0; k < arms.size(); k++) {
      int number = k;
      arms.get(k).labels().forEach(label -> headers.add(new Plan.Header(number, label)));
    }
    Plan.Terminator terminator = null;
    Ast.Pattern pattern = sections.terminator();
    if (pattern != null) {
      Region literal = pattern.source().region();
      var line =
          new Plan.PatternLine(
              sections.until(), literal, pattern(pattern, scope), scope.depth(), -1);
      String word = commitment(line);
      checkLabel(Labels.closed(labels, word), "the terminator ends the sections at this label");
      terminator =
          new Plan.Terminator(line, word == null ? null : word.getBytes(StandardCharsets.UTF_8));
    }
    facts.decideFrom(required, scope);
    return new Plan.Sections(
        sections.keyword(),
        sections.until(),
        List.copyOf(arms),
        new Plan.Headers(
            new Prefixes(headers.stream().map(header -> header.label().text()).toList()),
            List.copyOf(headers)),
        sections.skipOther(),
        terminator,
        scope.depth());
  }

  private void checkLabel(@Nullable Region ambiguous, String message) {
    if (ambiguous != null) {
      throw error(ErrorCode.E_SOURCE_DUPLICATE, message, ambiguous);
    }
  }

  /** Returns the word that commits a line to a terminator, or null if an int does. */
  private @Nullable String commitment(Plan.PatternLine line) {
    Plan.Part first = line.parts().isEmpty() ? null : line.parts().getFirst();
    if (first instanceof Plan.Capture capture && capture.reader().kind() == Plan.ScalarKind.INT) {
      return null;
    }
    String word =
        first instanceof Plan.Fixed(byte[] text)
            ? Labels.firstWord(new String(text, StandardCharsets.UTF_8))
            : "";
    if (word.isEmpty()) {
      throw error(
          ErrorCode.E_SOURCE_PATTERN,
          "a section terminator starts with a literal word or an int capture",
          line.literal());
    }
    return word;
  }

  /** Prepares {@code arm}, the arm of {@code sections} with this number. */
  private Plan.Arm arm(
      Ast.Arm arm, Ast.Sections sections, int number, Scope scope, Context context) {
    enterLevel();
    Plan.Arm prepared = armBody(arm, sections, number, scope, context);
    nesting--;
    return prepared;
  }

  private Plan.Arm armBody(
      Ast.Arm arm, Ast.Sections sections, int number, Scope scope, Context context) {
    // The condition is evaluated as the sections close, so the arms it uses are no prerequisites.
    Expression when = arm.condition();
    Plan.Expr condition = when == null ? null : expressions.condition(when, scope);
    Ast.Name name = arm.name();
    boolean discarded = name.text().equals("_");
    if (!discarded) {
      declare(name, scope);
    }
    var open = new OpenArm(sections.keyword(), new TreeSet<>());
    openArms.push(open);
    Ast.KeyRange keys = arm.keys();
    Region modifier = arm.modifier();
    Plan.Expr low = null;
    Plan.Expr high = null;
    if (keys != null) {
      if (modifier != null) {
        throw error(ErrorCode.E_SOURCE_CONTEXT, "a keyed section takes no modifier", modifier);
      }
      low = key(keys.low(), scope);
      high = key(keys.high(), scope);
    }
    Readied readied = reader(arm.reader(), scope, arm.after() ? context : Context.LINE);
    Expression literal = arm.fallback();
    Plan.Default fallback = literal == null ? null : fallback(literal, readied.plan());
    openArms.pop();
    if (fallback != null && modifier != null) {
      throw error(
          ErrorCode.E_SOURCE_CONTEXT,
          "a section with a default takes no modifier",
          fallback.region());
    }
    Plan.Occurrence occurrence;
    Shape shape = readied.shape();
    Shape delivered = readied.delivered();
    if (keys != null && low != null && high != null) {
      int offsets = offsets();
      int starts = startColumns++;
      int index = -1;
      if (fallback == null) {
        index = column();
        shape = new Shape.IndexedShape(index, shape, true);
        delivered = new Shape.IndexedShape(index, delivered, true);
      }
      shape = new Shape.ArrayShape(offsets, shape, starts);
      delivered = new Shape.ArrayShape(offsets, delivered, starts);
      occurrence = new Plan.Keyed(keys.keyword(), low, high, offsets, starts, index, fallback);
    } else if (arm.occurs() == Ast.Occurs.MANY) {
      var many = new Plan.Many(offsets(), startColumns++);
      shape = new Shape.ArrayShape(many.offsets(), shape, many.starts());
      delivered = new Shape.ArrayShape(many.offsets(), delivered, many.starts());
      occurrence = many;
    } else if (arm.occurs() != Ast.Occurs.ONCE) {
      var optional = new Plan.Optional(condition, column());
      shape = new Shape.IndexedShape(optional.index(), shape, true);
      delivered = new Shape.IndexedShape(optional.index(), delivered, true);
      occurrence = optional;
    } else {
      occurrence = fallback == null ? new Plan.Required() : fallback;
    }
    boolean once = occurrence instanceof Plan.Required || occurrence instanceof Plan.Default;
    if (!discarded) {
      scope.addField(name.text(), shape, delivered, new BoundArm(sections.keyword(), number, once));
      facts.field(name.text(), null, scope);
      if (condition != null) {
        facts.require(name.text(), condition, scope);
      }
    }
    List<Plan.Label> labels =
        arm.labels().stream()
            .map(label ->
                new Plan.Label(
                    Labels.normalized(label.value()).getBytes(StandardCharsets.UTF_8),
                    label.region()))
            .toList();
    return new Plan.Arm(
        discarded ? null : name.text(),
        labels,
        arm.after(),
        occurrence,
        open.uses().stream().mapToInt(Integer::intValue).toArray(),
        readied.plan(),
        !discarded && once ? -1 : payloads++);
  }

  private Plan.Expr key(Expression bound, Scope scope) {
    return expressions.typed(bound, scope, Type.Scalar.INT, "a key bound must be an int");
  }

  /**
   * Prepares the literal after {@code default}, which must be a value of the scalar {@code reader}.
   */
  private Plan.Default fallback(Expression literal, Plan.Reader reader) {
    Region region = literal.region();
    if (reader instanceof Plan.Scalar scalar && isNumber(scalar.kind())) {
      Long value = number(literal, scalar);
      if (value != null) {
        return new Plan.Default(value, region);
      }
    } else if (reader instanceof Plan.Scalar scalar) {
      Map<String, Long> words = scalar.words();
      if (literal instanceof Ast.IntLiteral(long value, boolean signed, Region at)
          && scalar.type() == Type.Scalar.INT
          && words != null
          && words.containsValue(value)) {
        return new Plan.Default(value, region);
      }
      if (literal instanceof Ast.StringLiteral(String value, Region at)
          && scalar.type() == Type.Scalar.STRING
          && (words == null || words.containsKey(value))) {
        return new Plan.Default(literal(value), region);
      }
    }
    throw error(ErrorCode.E_SOURCE_TYPE, "the default is no value of the section's reader", region);
  }

  /** Returns {@code literal} as {@code scalar} stores it, or null if it reads no such number. */
  private @Nullable Long number(Expression literal, Plan.Scalar scalar) {
    if (literal instanceof Ast.BigLiteral || scalar.kind() == Plan.ScalarKind.BIGINT) {
      return literal instanceof Ast.BigLiteral(BigInteger big, boolean signed, Region region)
              && scalar.kind() == Plan.ScalarKind.BIGINT
          ? Long.valueOf(literal(big))
          : null;
    }
    String text;
    double value;
    switch (literal) {
      case Ast.IntLiteral(long number, boolean signed, Region region) -> {
        if (scalar.kind() == Plan.ScalarKind.INT) {
          return number;
        }
        text = Long.toString(number);
        // The sign of zero survives only in the source.
        value = number == 0 && spec.bytes()[region.start()] == '-' ? -0.0 : (double) number;
      }
      case Ast.FloatLiteral(String spelling, double number, Region region) -> {
        text = spelling;
        value = number;
      }
      default -> {
        return null;
      }
    }
    if (scalar.kind() == Plan.ScalarKind.FLOAT) {
      return Double.doubleToRawLongBits(value);
    }
    byte[] bytes = text.getBytes(StandardCharsets.US_ASCII);
    if (scalar.kind() != Plan.ScalarKind.DECIMAL
        || !Numbers.isNumber(bytes, 0, bytes.length, /* exponent= */ false)) {
      return null;
    }
    OptionalLong units = Numbers.units(bytes, 0, bytes.length, scalar.places());
    return units.isPresent() ? (Long) units.getAsLong() : null;
  }

  /** Prepares the parts of a pattern, declaring its captures as fields of {@code target}. */
  private List<Plan.Part> pattern(Ast.Pattern pattern, Scope target) {
    List<Ast.Part> parts = pattern.parts();
    List<Plan.Part> prepared = new ArrayList<>();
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
            addField(name.text(), readied.shape(), readied.delivered(), null, target);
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
