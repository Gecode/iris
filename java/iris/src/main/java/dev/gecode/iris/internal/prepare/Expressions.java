package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.Ast.Expression;
import dev.gecode.iris.internal.syntax.Declaration;
import dev.gecode.iris.internal.syntax.LargeStack;
import dev.gecode.iris.internal.syntax.Names;
import dev.gecode.iris.internal.syntax.Region;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * Resolves and types expressions, in source order, into the expressions of a plan.
 *
 * <p>Every expression is typed before any input is read, including operands that short-circuiting
 * may skip. An incompatible type fails at the operator, function name or subscript that requires
 * it; the region that a statement's own requirement reports is its caller's.
 */
final class Expressions {
  private static final String CONDITION = "a condition must be a bool";

  private final Preparer preparer;
  private final Facts facts;
  private final Map<String, Library> libraries;

  /**
   * A namespace of constants.
   *
   * @param constants the literal of each constant
   */
  record Library(Map<String, Expression> constants) {}

  Expressions(Preparer preparer, Facts facts, Map<String, Library> libraries) {
    this.preparer = preparer;
    this.facts = facts;
    this.libraries = libraries;
  }

  /**
   * Returns {@code declarations} by namespace, with the intrinsic library {@code iris}.
   *
   * @throws IrisException for the first namespace that is reserved or registered already
   */
  static Map<String, Library> libraries(List<Declaration> declarations) {
    Region none = new Region(0, 0);
    Map<String, Library> libraries = new HashMap<>();
    libraries.put(
        "iris",
        new Library(
            Map.of(
                "max_int", new Ast.IntLiteral(Long.MAX_VALUE, none),
                "min_int", new Ast.IntLiteral(Long.MIN_VALUE, none),
                "max_float", new Ast.FloatLiteral("", Double.MAX_VALUE, none),
                "min_float", new Ast.FloatLiteral("", -Double.MAX_VALUE, none))));
    for (Declaration declaration : declarations) {
      Ast.Name name = declaration.name();
      String text = name.text();
      String problem =
          text.equals("iris") || text.equals("_") || Names.isReserved(text)
              ? "'" + text + "' is reserved and cannot name a library"
              : libraries.containsKey(text) ? "two libraries are named '" + text + "'" : null;
      if (problem != null) {
        throw declaration.text().sourceError(ErrorCode.E_SOURCE_LIBRARY, problem, name.region());
      }
      Map<String, Expression> constants = new HashMap<>();
      declaration.constants().forEach(c -> constants.put(c.name().text(), c.value()));
      libraries.put(text, new Library(constants));
    }
    return libraries;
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
    return required(expression(expression, scope), required, message, region);
  }

  private Plan.Expr required(
      Plan.Expr prepared, Type.Scalar required, String message, Region region) {
    if (scalar(prepared) != required) {
      throw typeError(message, region);
    }
    return prepared;
  }

  /** Prepares {@code expression} as a value of {@code required}, failing at the expression. */
  Plan.Expr typed(Expression expression, Scope scope, Type.Scalar required, String message) {
    return typed(expression, scope, required, message, region(expression));
  }

  /** Returns the region of {@code expression} without the parentheses around it. */
  static Region region(Expression expression) {
    Expression inner = expression;
    while (inner instanceof Ast.Grouped grouped) {
      inner = grouped.inner();
    }
    return inner.region();
  }

  /** Prepares {@code expression} as a condition, which is a bool. */
  Plan.Expr condition(Expression expression, Scope scope) {
    return typed(expression, scope, Type.Scalar.BOOL, CONDITION);
  }

  /** Prepares {@code expression}. */
  Plan.Expr expression(Expression expression, Scope scope) {
    // The parser counts the levels inside the expression, and the preparer those around it.
    preparer.checkNesting(expression);
    return nested(expression, scope);
  }

  /** Prepares {@code expression} inside another, whose nesting is checked. */
  private Plan.Expr nested(Expression expression, Scope scope) {
    LargeStack.stopIfInterrupted();
    return switch (expression) {
      case Ast.Grouped(Expression inner, Region region) -> nested(inner, scope);
      case Ast.IntLiteral(long value, boolean signed, Region region) ->
          new Plan.Const(value, Type.Scalar.INT);
      case Ast.BigLiteral(BigInteger value, boolean signed, Region region) ->
          new Plan.Const(preparer.literal(value), Type.Scalar.BIGINT);
      case Ast.FloatLiteral(String text, double value, Region region) -> constant(value);
      case Ast.BoolLiteral(boolean value, Region region) ->
          new Plan.Const(value ? 1 : 0, Type.Scalar.BOOL);
      case Ast.StringLiteral(String value, Region region) ->
          new Plan.Const(preparer.literal(value), Type.Scalar.STRING);
      case Ast.Path path -> path(path, scope);
      case Ast.Comparison comparison -> comparison(comparison, scope);
      case Ast.Arithmetic arithmetic -> {
        Plan.Expr left = nested(arithmetic.left(), scope);
        Plan.Expr right = nested(arithmetic.right(), scope);
        Type.Scalar type = number(left);
        Region region = arithmetic.operatorRegion();
        if (type == null || type != scalar(right)) {
          throw typeError("arithmetic needs two numbers of one type", region);
        }
        if (type == Type.Scalar.FLOAT
            && arithmetic.operator() == Ast.ArithmeticOperator.REMAINDER) {
          throw typeError("floats have no remainder", region);
        }
        if (type == Type.Scalar.BIGINT
            && arithmetic.operator() != Ast.ArithmeticOperator.ADD
            && arithmetic.operator() != Ast.ArithmeticOperator.SUBTRACT) {
          throw typeError("bigints can only be added and subtracted", region);
        }
        yield new Plan.Arith(arithmetic.operator(), left, right, type, region);
      }
      case Ast.Logical logical -> {
        Plan.Expr left = nested(logical.left(), scope);
        // The right operand is evaluated only if the left one does not decide the result.
        Scope.Assumed assumed = scope.assumed();
        facts.suppose(left, logical.and(), scope);
        Plan.Expr right = nested(logical.right(), scope);
        scope.forget(assumed);
        if (scalar(left) != Type.Scalar.BOOL || scalar(right) != Type.Scalar.BOOL) {
          throw typeError(
              (logical.and() ? "&&" : "||") + " needs two bools", logical.operatorRegion());
        }
        yield new Plan.Logic(logical.and(), left, right);
      }
      case Ast.Negation negation -> {
        Plan.Expr operand = nested(negation.operand(), scope);
        Type.Scalar type = number(operand);
        if (type == null) {
          throw typeError("a minus sign needs a number", region(negation.operand()));
        }
        yield new Plan.Negate(operand, type, negation.operatorRegion());
      }
      case Ast.Not not -> {
        Plan.Expr operand = nested(not.operand(), scope);
        if (scalar(operand) != Type.Scalar.BOOL) {
          throw typeError("! needs a bool", region(not.operand()));
        }
        yield new Plan.Not(operand);
      }
      case Ast.TagTest(Expression operand, Ast.Name tag, Region region) -> {
        Plan.Expr target = nested(operand, scope);
        if (!(type(target) instanceof Shape shape
            && shape.content() instanceof Shape.VariantShape variant)) {
          throw typeError("a tag test needs the value of a choice", region(operand));
        }
        int arm = variant.arm(tag.text());
        if (arm < 0) {
          throw error(
              ErrorCode.E_SOURCE_NAME, "the choice has no arm '" + tag.text() + "'", tag.region());
        }
        yield new Plan.TagTest(target, arm, tag.text());
      }
      case Ast.Call call -> call(call, scope);
      case Ast.Aggregate aggregate -> aggregate(aggregate, scope);
    };
  }

  private static Plan.Const constant(double value) {
    return new Plan.Const(Double.doubleToRawLongBits(value), Type.Scalar.FLOAT);
  }

  /** Returns the type of a number, or null for another value. */
  static Type.@Nullable Scalar number(Plan.Expr expression) {
    return number(scalar(expression));
  }

  private static Type.@Nullable Scalar number(Type.@Nullable Scalar type) {
    return type == Type.Scalar.INT || type == Type.Scalar.BIGINT || type == Type.Scalar.FLOAT
        ? type
        : null;
  }

  private Plan.Expr comparison(Ast.Comparison comparison, Scope scope) {
    Plan.Expr left = nested(comparison.left(), scope);
    Plan.Expr right = nested(comparison.right(), scope);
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

  /** Returns the shape of an element of an array or of a matrix's rows, or null for a scalar. */
  private static @Nullable Shape element(Plan.Expr argument) {
    return type(argument) instanceof Shape shape && shape.content() instanceof Shape.Rows
        ? Shape.element(shape)
        : null;
  }

  /** Returns the scalar type of the elements of an array argument, or null. */
  private static Type.@Nullable Scalar elements(Plan.Expr argument) {
    Shape element = element(argument);
    return element == null ? null : element.scalar();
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
    Plan.Expr argument = nested(call.arguments().getFirst(), scope);
    Type.Scalar elements = elements(argument);
    return switch (name) {
      case "size" -> {
        if (element(argument) == null && scalar(argument) != Type.Scalar.STRING) {
          throw typeError("size takes an array, a matrix or a string", region);
        }
        yield new Plan.Size(argument);
      }
      case "present" -> new Plan.Present(argument);
      case "flatten" -> {
        var gathered = new Shape.ChosenShape(preparer.column(), flattened(argument, region));
        var shape = new Shape.FlatShape(preparer.offsets(), gathered);
        yield new Plan.Flatten(argument, shape, gathered, call.region());
      }
      case "distinct" -> {
        if (elements == null) {
          throw typeError("distinct takes an array of scalars", region);
        }
        yield new Plan.Distinct(argument);
      }
      case "sum" -> {
        Type.Scalar type = number(elements);
        if (type == null) {
          throw typeError("sum takes an array of numbers", region);
        }
        yield new Plan.Sum(argument, type, region);
      }
      case "floor", "ceil", "round" -> {
        if (scalar(argument) != Type.Scalar.FLOAT) {
          throw typeError(name + " takes a float", region(call.arguments().getFirst()));
        }
        Plan.Rounding rounding =
            switch (name) {
              case "floor" -> Plan.Rounding.FLOOR;
              case "ceil" -> Plan.Rounding.CEIL;
              default -> Plan.Rounding.ROUND;
            };
        yield new Plan.Round(rounding, argument, region);
      }
      default -> {
        if (elements == null || elements == Type.Scalar.BOOL) {
          throw typeError(name + " takes an array of numbers or strings", region);
        }
        yield new Plan.Extremum(name.equals("max"), argument, elements, region);
      }
    };
  }

  /** Returns the shapes that the elements of {@code argument} without one layer can have. */
  private List<Shape> flattened(Plan.Expr argument, Region region) {
    Shape element = element(argument);
    if (element == null) {
      throw typeError("flatten takes an array or a matrix", region);
    }
    if (element.optional()) {
      return element.alternatives();
    }
    if (!(element.content() instanceof Shape.Rows inner) || inner instanceof Shape.MatrixShape) {
      throw typeError(
          "flatten takes a matrix, or an array of optional values or of arrays", region);
    }
    return element.alternatives().stream()
        .map(alternative -> ((Shape.Rows) alternative).element())
        .toList();
  }

  /** Checks that {@code name} is a function. */
  private void checkFunction(String name, Region region) {
    switch (name) {
      case "size",
          "distinct",
          "sum",
          "min",
          "max",
          "all",
          "any",
          "present",
          "flatten",
          "floor",
          "ceil",
          "round" -> {
        // Known.
      }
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
    Plan.Expr collection = nested(aggregate.collection(), scope);
    Shape element = element(collection);
    if (element == null) {
      throw typeError(name + " ranges over an array or the rows of a matrix", region);
    }
    Scope inner = scope.inner();
    int slot = preparer.slot();
    inner.bind(binder.text(), new Scope.Slot(slot, element));
    Plan.Expr filter = null;
    if (aggregate.filter() != null) {
      filter =
          required(
              nested(aggregate.filter(), inner),
              Type.Scalar.BOOL,
              CONDITION,
              region(aggregate.filter()));
      facts.suppose(filter, true, inner);
    }
    Plan.Expr body = nested(aggregate.body(), inner);
    Type.Scalar type = scalar(body);
    if (type == null
        || (kind == Plan.FoldKind.SUM ? number(type) == null : type != Type.Scalar.BOOL)) {
      throw typeError(name + " cannot aggregate this value", region);
    }
    return new Plan.Fold(kind, slot, collection, element, filter, body, type, region);
  }

  /** Prepares the path that locates a failed check, which must name a value. */
  Plan.Load location(Ast.Path path, Scope scope) {
    preparer.checkNesting(path);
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
      return unbound(path, scope);
    }
    Plan.Root root;
    Type type;
    switch (binding) {
      case Scope.Field(int depth, Shape shape, Preparer.BoundArm arm) -> {
        if (arm != null) {
          preparer.use(arm, head.region());
        }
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
          var base = new Plan.Load(root, List.copyOf(selectors), type, before);
          Shape selected = narrowed(base, shape, scope).select(name.text());
          if (selected == null) {
            throw error(
                ErrorCode.E_SOURCE_NAME, "no field '" + name.text() + "' here", name.region());
          }
          if (!Shape.agrees(selected)) {
            throw typeError(
                "the arms give this field different types; test the tag first", name.region());
          }
          selectors.add(new Plan.Member(name.text(), shape, selected));
          type = selected;
          before = Region.across(before, name.region());
        }
        case Ast.Subscript(Expression index, Region region) -> {
          if (!(type instanceof Shape shape && shape.content() instanceof Shape.Rows)) {
            throw typeError("only an array or a matrix has elements", region);
          }
          Plan.Expr prepared = nested(index, scope);
          if (scalar(prepared) != Type.Scalar.INT) {
            throw typeError("an index must be an int", region);
          }
          selectors.add(new Plan.Subscript(prepared, before, region));
          type = Shape.element(shape);
          before = Region.across(before, region);
        }
      }
    }
    if (type instanceof Shape shape) {
      preparer.span(shape);
    }
    return new Plan.Load(root, List.copyOf(selectors), type, path.region());
  }

  /** Returns {@code shape}, that of {@code base}, with only the arm it is known to have, if any. */
  private Shape narrowed(Plan.Load base, Shape shape, Scope scope) {
    if (!(shape.content() instanceof Shape.VariantShape variant)) {
      return shape;
    }
    String tag = facts.knownTag(base, scope);
    return tag == null ? shape : Shape.known(shape, variant.arm(tag));
  }

  /**
   * Resolves a path whose first name the reader spec does not bind: a constant of a library, or an
   * error.
   */
  private Plan.Expr unbound(Ast.Path path, Scope scope) {
    Ast.Name head = path.head();
    Library library = libraries.get(head.text());
    List<Ast.Selector> selectors = path.selectors();
    if (selectors.isEmpty() || !(selectors.getFirst() instanceof Ast.Member(Ast.Name member))) {
      if (library != null) {
        throw error(
            ErrorCode.E_SOURCE_TYPE,
            "a library is not a value; name one of its constants",
            head.region());
      }
      throw error(ErrorCode.E_SOURCE_NAME, "unknown name '" + head.text() + "'", head.region());
    }
    if (library == null) {
      throw error(
          ErrorCode.E_SOURCE_LIBRARY, "no library named '" + head.text() + "'", head.region());
    }
    Expression constant = library.constants().get(member.text());
    if (constant == null) {
      throw error(
          ErrorCode.E_SOURCE_LIBRARY,
          "the library has no constant '" + member.text() + "'",
          member.region());
    }
    if (selectors.size() > 1) {
      Region second =
          switch (selectors.get(1)) {
            case Ast.Member(Ast.Name name) -> name.region();
            case Ast.Subscript(Expression index, Region region) -> region;
          };
      throw typeError("a constant has no fields or elements", second);
    }
    return nested(constant, scope);
  }
}
