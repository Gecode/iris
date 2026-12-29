package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.Ast.Expression;
import dev.gecode.iris.internal.syntax.LargeStack;
import dev.gecode.iris.internal.syntax.Region;
import dev.gecode.iris.internal.syntax.Step;
import java.util.ArrayList;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * Resolves and types expressions, in source order, into the expressions of a plan.
 *
 * <p>Every expression is typed before any input is read, including operands that short-circuiting
 * may skip. An incompatible type fails at the operator, function name or subscript that requires
 * it; the region that a statement's own requirement reports is its caller's.
 */
final class Expressions {
  private final Preparer preparer;

  Expressions(Preparer preparer) {
    this.preparer = preparer;
  }

  private IrisException error(ErrorCode code, String message, Region region) {
    return preparer.error(code, message, region);
  }

  private IrisException typeError(String message, Region region) {
    return error(ErrorCode.E_SOURCE_TYPE, message, region);
  }

  static Type.@Nullable Scalar scalar(Plan.Expr expression) {
    return Plan.type(expression).scalar();
  }

  static Type type(Plan.Expr expression) {
    return Plan.type(expression);
  }

  /**
   * Prepares {@code expression} as a value of {@code required}, failing with {@code message} at
   * {@code region} after the expression's own errors if it has another type.
   */
  Plan.Expr typed(
      Expression expression, Scope scope, Type.Scalar required, String message, Region region) {
    Plan.Expr prepared = expression(expression, scope);
    if (scalar(prepared) != required) {
      throw typeError(message, region);
    }
    return prepared;
  }

  /** Prepares {@code expression} as a condition, which is a bool. */
  Plan.Expr condition(Expression expression, Scope scope) {
    return typed(
        expression, scope, Type.Scalar.BOOL, "a condition must be a bool", expression.region());
  }

  /** Prepares {@code expression}. */
  Plan.Expr expression(Expression expression, Scope scope) {
    LargeStack.stopIfInterrupted();
    return switch (expression) {
      case Ast.Pending pending -> throw pending.refusal();
      case Ast.Grouped(Expression inner, Region region) -> expression(inner, scope);
      case Ast.IntLiteral(long value, Region region) -> new Plan.Const(value, Type.Scalar.INT);
      case Ast.BoolLiteral(boolean value, Region region) ->
          new Plan.Const(value ? 1 : 0, Type.Scalar.BOOL);
      case Ast.StringLiteral(String value, Region region) ->
          new Plan.Const(preparer.literal(value), Type.Scalar.STRING);
      case Ast.Path path -> path(path, scope);
      case Ast.Comparison comparison -> comparison(comparison, scope);
      case Ast.Arithmetic arithmetic -> {
        Plan.Expr left = expression(arithmetic.left(), scope);
        Plan.Expr right = expression(arithmetic.right(), scope);
        if (scalar(left) != Type.Scalar.INT || scalar(right) != Type.Scalar.INT) {
          throw typeError("arithmetic needs two ints", arithmetic.operatorRegion());
        }
        yield new Plan.Arith(arithmetic.operator(), left, right, arithmetic.operatorRegion());
      }
      case Ast.Logical logical -> {
        Plan.Expr left = expression(logical.left(), scope);
        Plan.Expr right = expression(logical.right(), scope);
        if (scalar(left) != Type.Scalar.BOOL || scalar(right) != Type.Scalar.BOOL) {
          throw typeError(
              (logical.and() ? "&&" : "||") + " needs two bools", logical.operatorRegion());
        }
        yield new Plan.Logic(logical.and(), left, right);
      }
      case Ast.Negation negation -> {
        Plan.Expr operand = expression(negation.operand(), scope);
        if (scalar(operand) != Type.Scalar.INT) {
          throw typeError("a minus sign needs an int", negation.operand().region());
        }
        yield new Plan.Negate(operand, negation.operatorRegion());
      }
      case Ast.Not not -> {
        Plan.Expr operand = expression(not.operand(), scope);
        if (scalar(operand) != Type.Scalar.BOOL) {
          throw typeError("! needs a bool", not.operand().region());
        }
        yield new Plan.Not(operand);
      }
      case Ast.Call call -> call(call, scope);
      case Ast.Aggregate aggregate -> aggregate(aggregate, scope);
    };
  }

  private Plan.Expr comparison(Ast.Comparison comparison, Scope scope) {
    Plan.Expr left = expression(comparison.left(), scope);
    Plan.Expr right = expression(comparison.right(), scope);
    Type.Scalar type = scalar(left);
    Region operator = comparison.operatorRegion();
    if (type == null || type != scalar(right)) {
      throw typeError("a comparison needs two scalars of one type", operator);
    }
    if (comparison.operator().ordered() && type == Type.Scalar.BOOL) {
      throw typeError("bools have no order", operator);
    }
    return new Plan.Compare(left, comparison.operator(), right, type);
  }

  /** Returns the shape of an array or matrix argument, which may be absent, or null. */
  private static Shape.@Nullable Rows rows(Plan.Expr argument) {
    return type(argument) instanceof Shape shape && shape.content() instanceof Shape.Rows rows
        ? rows
        : null;
  }

  /** Returns the scalar type of the elements of an array argument, or null. */
  private static Type.@Nullable Scalar elements(Plan.Expr argument) {
    Shape.Rows rows = rows(argument);
    return rows == null || rows instanceof Shape.MatrixShape ? null : rows.element().scalar();
  }

  private Plan.Expr call(Ast.Call call, Scope scope) {
    Ast.Name function = call.function();
    Region region = function.region();
    String name = function.text();
    checkFunction(name, region);
    if (name.equals("all") || name.equals("any")) {
      throw typeError(name + " needs a binder, as in " + name + "(x in xs: x > 0)", region);
    }
    if (call.arguments().size() != 1) {
      throw typeError(name + " takes one argument", region);
    }
    Plan.Expr argument = expression(call.arguments().getFirst(), scope);
    Type.Scalar elements = elements(argument);
    return switch (name) {
      case "size" -> {
        if (rows(argument) == null && scalar(argument) != Type.Scalar.STRING) {
          throw typeError("size takes an array, a matrix or a string", region);
        }
        yield new Plan.Size(argument);
      }
      case "present" -> new Plan.Present(argument);
      case "flatten" -> {
        var shape = new Shape.FlatShape(preparer.offsets(), flattened(argument, region));
        yield new Plan.Flatten(
            argument, shape, ((Shape.IndexedShape) shape.element()).index(), call.region());
      }
      case "distinct" -> {
        if (elements == null) {
          throw typeError("distinct takes an array of scalars", region);
        }
        yield new Plan.Distinct(argument);
      }
      case "sum" -> {
        if (elements != Type.Scalar.INT) {
          throw typeError("sum takes an array of ints", region);
        }
        yield new Plan.Sum(argument, region);
      }
      default -> {
        if (elements != Type.Scalar.INT && elements != Type.Scalar.STRING) {
          throw typeError(name + " takes an array of ints or strings", region);
        }
        yield new Plan.Extremum(name.equals("max"), argument, elements, region);
      }
    };
  }

  /** Returns the shape of the elements of {@code argument} without one layer. */
  private Shape.IndexedShape flattened(Plan.Expr argument, Region region) {
    Shape.Rows rows = rows(argument);
    if (rows == null) {
      throw typeError("flatten takes an array or a matrix", region);
    }
    Shape element = rows.element();
    if (!element.optional()) {
      if (!(element.content() instanceof Shape.Rows inner) || inner instanceof Shape.MatrixShape) {
        throw typeError(
            "flatten takes a matrix, or an array of optional values or of arrays", region);
      }
      element = inner.element();
    } else {
      element = element.content();
    }
    return new Shape.IndexedShape(preparer.column(), element, false);
  }

  /** Checks that {@code name} is a function this reader evaluates. */
  private void checkFunction(String name, Region region) {
    switch (name) {
      case "size", "distinct", "sum", "min", "max", "all", "any", "present", "flatten" -> {
        // Known.
      }
      case "floor", "ceil", "round" -> throw Step.FOUR.refuse("float conversions", region);
      default -> throw error(ErrorCode.E_SOURCE_NAME, "unknown function '" + name + "'", region);
    }
  }

  private Plan.Expr aggregate(Ast.Aggregate aggregate, Scope scope) {
    Ast.Name function = aggregate.function();
    Region region = function.region();
    String name = function.text();
    checkFunction(name, region);
    Plan.FoldKind kind =
        switch (name) {
          case "sum" -> Plan.FoldKind.SUM;
          case "all" -> Plan.FoldKind.ALL;
          case "any" -> Plan.FoldKind.ANY;
          default -> throw typeError(name + " takes no binder", region);
        };
    Ast.Name binder = aggregate.binder();
    preparer.checkLocalName(binder);
    Plan.Expr collection = expression(aggregate.collection(), scope);
    Shape.Rows array = rows(collection);
    if (array == null) {
      throw typeError(name + " ranges over an array or the rows of a matrix", region);
    }
    Scope inner = scope.inner();
    int slot = preparer.slot();
    inner.bind(binder.text(), new Scope.Slot(slot, array.element()));
    Plan.Expr filter = null;
    if (aggregate.filter() != null) {
      filter = condition(aggregate.filter(), inner);
    }
    Type.Scalar required = kind == Plan.FoldKind.SUM ? Type.Scalar.INT : Type.Scalar.BOOL;
    Plan.Expr body =
        typed(aggregate.body(), inner, required, name + " cannot aggregate this value", region);
    return new Plan.Fold(kind, slot, collection, filter, body, region);
  }

  /** Prepares the path that locates a failed check, which must name a value. */
  Plan.Load location(Ast.Path path, Scope scope) {
    if (path(path, scope) instanceof Plan.Load load) {
      return load;
    }
    throw typeError("a check location must name a value", path.region());
  }

  /** Resolves a path, projecting fields through arrays. */
  private Plan.Expr path(Ast.Path path, Scope scope) {
    Ast.Name head = path.head();
    Scope.Binding binding = scope.lookup(head.text());
    if (binding == null) {
      return unbound(path);
    }
    Plan.Root root;
    Type type;
    switch (binding) {
      case Scope.Field(int depth, Shape shape) -> {
        preparer.use(depth, head);
        root = new Plan.FieldRoot(depth, head.text(), shape);
        type = shape;
      }
      case Scope.Slot(int slot, Type slotType) -> {
        root = new Plan.SlotRoot(slot, slotType);
        type = slotType;
      }
      case Scope.TypeName name ->
          throw typeError("'" + head.text() + "' is a reader, not a value", head.region());
    }
    List<Plan.Selector> selectors = new ArrayList<>();
    Region before = head.region();
    for (Ast.Selector selector : path.selectors()) {
      switch (selector) {
        case Ast.Member(Ast.Name name) -> {
          if (!(type instanceof Shape shape) || !shape.hasFields()) {
            throw typeError("a scalar has no fields", name.region());
          }
          Shape selected = shape.select(name.text());
          if (selected == null) {
            throw error(
                ErrorCode.E_SOURCE_NAME, "no field '" + name.text() + "' here", name.region());
          }
          selectors.add(new Plan.Member(name.text(), selected));
          type = selected;
          before = Region.across(before, name.region());
        }
        case Ast.Subscript(Expression index, Region region) -> {
          if (!(type instanceof Shape shape && shape.content() instanceof Shape.Rows array)) {
            throw typeError("only an array or a matrix has elements", region);
          }
          Plan.Expr prepared = expression(index, scope);
          if (scalar(prepared) != Type.Scalar.INT) {
            throw typeError("an index must be an int", region);
          }
          selectors.add(new Plan.Subscript(prepared, before, region));
          type = array.element();
          before = Region.across(before, region);
        }
      }
    }
    if (type instanceof Shape shape) {
      preparer.span(shape);
    }
    return new Plan.Load(root, List.copyOf(selectors), type, path.region());
  }

  /**
   * Resolves a path whose first name is unbound: a constant of the intrinsic {@code iris} library,
   * or an error. A qualified name refers to a library, which libraries of a later task provide.
   */
  private Plan.Expr unbound(Ast.Path path) {
    Ast.Name head = path.head();
    List<Ast.Selector> selectors = path.selectors();
    if (selectors.isEmpty() || !(selectors.getFirst() instanceof Ast.Member(Ast.Name member))) {
      if (head.text().equals("iris")) {
        throw error(
            ErrorCode.E_SOURCE_TYPE,
            "a library is not a value; name one of its constants",
            head.region());
      }
      throw error(ErrorCode.E_SOURCE_NAME, "unknown name '" + head.text() + "'", head.region());
    }
    if (!head.text().equals("iris")) {
      throw error(
          ErrorCode.E_SOURCE_LIBRARY, "no library named '" + head.text() + "'", head.region());
    }
    Plan.Expr constant =
        switch (member.text()) {
          case "max_int" -> new Plan.Const(Long.MAX_VALUE, Type.Scalar.INT);
          case "min_int" -> new Plan.Const(Long.MIN_VALUE, Type.Scalar.INT);
          case "max_float", "min_float" ->
              throw Step.FOUR.refuse("a float constant", path.region());
          default ->
              throw error(
                  ErrorCode.E_SOURCE_LIBRARY,
                  "the library has no constant '" + member.text() + "'",
                  member.region());
        };
    if (selectors.size() > 1) {
      Region second =
          switch (selectors.get(1)) {
            case Ast.Member(Ast.Name name) -> name.region();
            case Ast.Subscript(Expression index, Region region) -> region;
          };
      throw typeError("a constant has no fields or elements", second);
    }
    return constant;
  }
}
