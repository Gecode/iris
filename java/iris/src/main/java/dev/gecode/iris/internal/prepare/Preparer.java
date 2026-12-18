package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.Ast.Expression;
import dev.gecode.iris.internal.syntax.LargeStack;
import dev.gecode.iris.internal.syntax.Region;
import dev.gecode.iris.internal.syntax.Step;
import dev.gecode.iris.internal.syntax.Text;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * Prepares a parsed reader spec once, before any input: binds names in lexical block scopes,
 * resolves every path, checks types and reader contexts in source order, and allocates the columns
 * of the result.
 *
 * <p>A form that the parser recognizes but this reader cannot prepare yet is refused when
 * preparation reaches it, with an {@link UnsupportedOperationException} that names its task.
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

  private final Text spec;
  private final Set<Integer> spannedColumns = new HashSet<>();
  private int valueColumns;
  private int offsetColumns;
  private int depths = 1;
  private boolean inLine;

  private Preparer(Text spec) {
    this.spec = spec;
  }

  /**
   * Prepares {@code program}, the tree of {@code spec}.
   *
   * @throws IrisException for the first source error in source order
   * @throws UnsupportedOperationException for the first form, in source order, that a later task
   *     implements
   */
  public static Prepared prepare(Text spec, Ast.Program program) {
    return new Preparer(spec).root(program);
  }

  private Prepared root(Ast.Program program) {
    Readied root = block(program.statements(), new Scope(null, 0));
    return new Prepared(
        spec,
        (Shape.RecordShape) root.shape(),
        (Plan.Block) root.plan(),
        valueColumns,
        offsetColumns,
        spannedColumns,
        depths);
  }

  /** A name bound in a block: the depth of the block's record and the shape of the value. */
  private record Binding(int depth, Shape shape) {}

  /** The names of one block, which extend those of the enclosing blocks. */
  private static final class Scope {
    private final @Nullable Scope parent;
    private final int depth;
    private final Map<String, Binding> names = new HashMap<>();

    Scope(@Nullable Scope parent, int depth) {
      this.parent = parent;
      this.depth = depth;
    }

    @Nullable Binding lookup(String name) {
      for (Scope scope = this; scope != null; scope = scope.parent) {
        Binding binding = scope.names.get(name);
        if (binding != null) {
          return binding;
        }
      }
      return null;
    }
  }

  /** The plan of a reader and the shape of its result. */
  private record Readied(Plan.Reader plan, Shape shape) {}

  private IrisException error(ErrorCode code, String message, Region region) {
    return spec.sourceError(code, message, region);
  }

  private Readied block(List<Ast.Statement> statements, Scope scope) {
    List<Plan.Action> actions = new ArrayList<>();
    List<String> names = new ArrayList<>();
    List<Shape> shapes = new ArrayList<>();
    for (Ast.Statement statement : statements) {
      LargeStack.stopIfInterrupted();
      switch (statement) {
        case Ast.Pending pending -> throw pending.refusal();
        case Ast.FieldDeclaration(Ast.Name name, Ast.Reader reader) -> {
          declare(name, scope);
          Readied readied = reader(reader, scope);
          scope.names.put(name.text(), new Binding(scope.depth, readied.shape()));
          actions.add(new Plan.ReadField(name.text(), readied.plan()));
          names.add(name.text());
          shapes.add(readied.shape());
        }
        case Ast.Check(Region keyword, Expression condition, String message) -> {
          Plan.Condition prepared = checkCondition(condition, scope);
          actions.add(new Plan.Check(keyword, prepared, message));
        }
      }
    }
    return new Readied(
        new Plan.Block(List.copyOf(actions), scope.depth), new Shape.RecordShape(names, shapes));
  }

  /** Checks that {@code name} can be declared in {@code scope}. */
  private void declare(Ast.Name name, Scope scope) {
    String text = name.text();
    if (text.equals("_")) {
      throw Step.ONE.refuse("a discarded field");
    }
    if (RESERVED.contains(text)) {
      throw error(
          ErrorCode.E_SOURCE_NAME,
          "'" + text + "' is reserved and cannot name a field",
          name.region());
    }
    if (scope.names.containsKey(text)) {
      throw error(
          ErrorCode.E_SOURCE_DUPLICATE,
          "'" + text + "' is already declared in this block",
          name.region());
    }
  }

  private Readied reader(Ast.Reader reader, Scope scope) {
    LargeStack.stopIfInterrupted();
    return switch (reader) {
      case Ast.Pending pending -> throw pending.refusal();
      case Ast.IntReader(Region region) -> scalar(null, null, false, region);
      case Ast.RangeReader(Expression low, Expression high, boolean exclusive, Region region) ->
          scalar(
              low == null ? null : intOperand(low, scope, region),
              high == null ? null : intOperand(high, scope, region),
              exclusive,
              region);
      case Ast.Block(List<Ast.Statement> statements, Region region) -> {
        int depth = scope.depth + 1;
        depths = Math.max(depths, depth + 1);
        yield block(statements, new Scope(scope, depth));
      }
      case Ast.Line(Region keyword, Ast.Reader body, Region region) -> {
        if (inLine) {
          throw error(
              ErrorCode.E_SOURCE_CONTEXT,
              "a line reader cannot start a new line inside another line reader",
              keyword);
        }
        inLine = true;
        Readied readied = reader(body, scope);
        inLine = false;
        yield new Readied(new Plan.Line(keyword, readied.plan()), readied.shape());
      }
      case Ast.Counted(Expression count, Ast.Reader element, Region region) -> {
        Plan.Operand prepared = intOperand(count, scope, count.region());
        int offsets = offsetColumns++;
        Readied readied = reader(element, scope);
        yield new Readied(
            new Plan.Counted(prepared, count.region(), offsets, readied.plan()),
            new Shape.ArrayShape(offsets, readied.shape()));
      }
    };
  }

  private Readied scalar(
      Plan.@Nullable Operand low, Plan.@Nullable Operand high, boolean exclusive, Region region) {
    int column = valueColumns++;
    return new Readied(
        new Plan.Scalar(column, low, high, exclusive, region), new Shape.ScalarShape(column));
  }

  /**
   * Prepares {@code expression} as an int operand. A value of another type fails at {@code
   * typeRegion}, after the expression's own errors.
   */
  private Plan.Operand intOperand(Expression expression, Scope scope, Region typeRegion) {
    return switch (expression) {
      case Ast.Pending pending -> throw pending.refusal();
      case Ast.Grouped(Expression inner, Region region) -> intOperand(inner, scope, typeRegion);
      case Ast.IntLiteral(long value, Region region) -> new Plan.Constant(value);
      case Ast.PathExpression path -> {
        Resolved resolved = resolve(path, scope);
        if (resolved.passed() == 0 && resolved.shape() instanceof Shape.ScalarShape scalar) {
          yield new Plan.FieldValue(resolved.depth(), resolved.before(), scalar.column());
        }
        throw notInt(typeRegion);
      }
      case Ast.Comparison comparison -> {
        condition(comparison, scope);
        throw notInt(typeRegion);
      }
      case Ast.Call call -> {
        condition(call, scope);
        throw notInt(typeRegion);
      }
    };
  }

  private IrisException notInt(Region region) {
    return error(ErrorCode.E_SOURCE_TYPE, "an int is required here", region);
  }

  /** Prepares the condition of a check, which must be a boolean. */
  private Plan.Condition checkCondition(Expression condition, Scope scope) {
    Plan.Condition prepared = condition(condition, scope);
    if (prepared == null) {
      throw error(ErrorCode.E_SOURCE_TYPE, "a check needs a boolean condition", condition.region());
    }
    return prepared;
  }

  /**
   * Prepares {@code expression} as a condition, or returns null if it is an int, after checking it.
   */
  private Plan.@Nullable Condition condition(Expression expression, Scope scope) {
    return switch (expression) {
      case Ast.Pending pending -> throw pending.refusal();
      case Ast.Grouped(Expression inner, Region region) -> condition(inner, scope);
      case Ast.Comparison comparison -> comparison(comparison, scope);
      case Ast.Call call -> call(call, scope);
      case Ast.IntLiteral literal -> null;
      case Ast.PathExpression path -> {
        resolve(path, scope);
        yield null;
      }
    };
  }

  private Plan.Condition comparison(Ast.Comparison comparison, Scope scope) {
    Region operator = comparison.operatorRegion();
    Plan.Operand left = intOperand(comparison.left(), scope, operator);
    Plan.Operand right = intOperand(comparison.right(), scope, operator);
    if (left instanceof Plan.FieldValue witness) {
      spannedColumns.add(witness.column());
    } else if (right instanceof Plan.FieldValue witness) {
      spannedColumns.add(witness.column());
    } else {
      throw Step.ONE.refuse("a comparison of literals");
    }
    return new Plan.Comparison(left, comparison.operator(), right);
  }

  private Plan.Condition call(Ast.Call call, Scope scope) {
    Ast.Name function = call.function();
    switch (function.text()) {
      case "distinct" -> {
        // Checked below.
      }
      case "size", "sum", "min", "max", "all", "any" -> throw Step.ONE.refuse("aggregates");
      case "flatten", "present" -> throw Step.THREE.refuse("presence and flattening");
      case "floor", "ceil", "round" -> throw Step.FOUR.refuse("float conversions");
      default ->
          throw error(
              ErrorCode.E_SOURCE_NAME,
              "unknown function '" + function.text() + "'",
              function.region());
    }
    List<Expression> arguments = call.arguments();
    if (arguments.size() != 1) {
      throw distinctType(function);
    }
    Expression argument = arguments.getFirst();
    while (argument instanceof Ast.Grouped(Expression inner, Region region)) {
      argument = inner;
    }
    if (argument instanceof Ast.Pending pending) {
      throw pending.refusal();
    }
    if (argument instanceof Ast.PathExpression path) {
      Resolved resolved = resolve(path, scope);
      if (resolved.passed() == 1 && resolved.shape() instanceof Shape.ScalarShape scalar) {
        spannedColumns.add(scalar.column());
        return new Plan.Distinct(
            resolved.depth(),
            resolved.before(),
            resolved.offsets(),
            resolved.after(),
            scalar.column());
      }
      if (resolved.passed() == 0
          && resolved.shape() instanceof Shape.ArrayShape(int offsets, Shape element)
          && element instanceof Shape.ScalarShape scalar) {
        spannedColumns.add(scalar.column());
        return new Plan.Distinct(
            resolved.depth(), resolved.before(), offsets, List.of(), scalar.column());
      }
    }
    if (argument instanceof Ast.Comparison || argument instanceof Ast.Call) {
      condition(argument, scope);
    }
    throw distinctType(function);
  }

  private IrisException distinctType(Ast.Name function) {
    return error(ErrorCode.E_SOURCE_TYPE, "distinct takes one array of ints", function.region());
  }

  /**
   * A resolved path.
   *
   * @param depth the depth of the block that binds the first name
   * @param before the names before the first array the path passes through, or all of them
   * @param offsets the offsets column of that array, or -1
   * @param after the names after it
   * @param passed the number of arrays the path passes through
   * @param shape the shape of the selected values within the innermost array
   */
  private record Resolved(
      int depth, List<String> before, int offsets, List<String> after, int passed, Shape shape) {}

  /**
   * Returns the error for a path whose first name is unbound. A qualified name then refers to a
   * library, of which only the intrinsic {@code iris} could exist before libraries are read.
   */
  private RuntimeException unbound(List<Ast.Name> names) {
    Ast.Name first = names.getFirst();
    if (names.size() == 1) {
      return error(ErrorCode.E_SOURCE_NAME, "unknown name '" + first.text() + "'", first.region());
    }
    if (first.text().equals("iris")) {
      return Step.SEVEN.refuse("the intrinsic iris library");
    }
    return error(
        ErrorCode.E_SOURCE_LIBRARY, "no library named '" + first.text() + "'", first.region());
  }

  /** Resolves {@code path}, projecting fields through arrays. */
  private Resolved resolve(Ast.PathExpression path, Scope scope) {
    List<Ast.Name> names = path.names();
    Ast.Name first = names.getFirst();
    Binding binding = scope.lookup(first.text());
    if (binding == null) {
      throw unbound(names);
    }
    Shape shape = binding.shape();
    List<String> before = new ArrayList<>(List.of(first.text()));
    List<String> after = new ArrayList<>();
    int offsets = -1;
    int passed = 0;
    for (Ast.Name name : names.subList(1, names.size())) {
      while (shape instanceof Shape.ArrayShape array) {
        passed++;
        if (offsets < 0) {
          offsets = array.offsets();
        }
        shape = array.element();
      }
      Shape selected = shape.select(name.text());
      if (selected == null) {
        throw error(ErrorCode.E_SOURCE_NAME, "no field '" + name.text() + "' here", name.region());
      }
      (passed == 0 ? before : after).add(name.text());
      shape = selected;
    }
    return new Resolved(
        binding.depth(), List.copyOf(before), offsets, List.copyOf(after), passed, shape);
  }
}
