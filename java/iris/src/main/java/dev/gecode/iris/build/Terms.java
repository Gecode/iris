package dev.gecode.iris.build;

import dev.gecode.iris.internal.access.Handles;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.List;
import org.jspecify.annotations.Nullable;

/** The expressions made from others, and how each kind of expression becomes operations. */
final class Terms {
  private Terms() {}

  /** An expression that is no handle and no parameter. */
  sealed interface Term<S> extends Expr<S> {
    List<Op> ops();
  }

  record IntTerm(List<Op> ops) implements IntExpr, Term<IntExpr> {}

  record BigIntTerm(List<Op> ops) implements BigIntExpr, Term<BigIntExpr> {}

  record FloatTerm(List<Op> ops) implements FloatExpr, Term<FloatExpr> {}

  record StringTerm(List<Op> ops) implements StringExpr, Term<StringExpr> {}

  record BoolTerm(List<Op> ops) implements BoolExpr, Term<BoolExpr> {}

  record RecordTerm(List<Op> ops) implements RecordExpr, Term<RecordExpr> {}

  record DynTerm(List<Op> ops) implements DynExpr, Term<DynExpr> {}

  /** The operations of an expression. */
  static List<Op> ops(Operand operand) {
    return switch (Handles.require(operand)) {
      case Term<?> term -> term.ops();
      case Entry<?, ?, ?> entry -> List.of(new Op.Ref(entry.handle.path()));
      case IntParam param -> List.of(new Op.Parameter(param.name()));
      case BigIntParam param -> List.of(new Op.Parameter(param.name()));
      case FloatParam param -> List.of(new Op.Parameter(param.name()));
      case StringParam param -> List.of(new Op.Parameter(param.name()));
    };
  }

  /** An expression of {@code ops} with the type of {@code type}. */
  @SuppressWarnings("unchecked") // Each type of expression is its own S.
  static <S> S typed(Expr<S> type, List<Op> ops) {
    Expr<?> made =
        switch (type) {
          case IntExpr ints -> new IntTerm(ops);
          case BigIntExpr bigs -> new BigIntTerm(ops);
          case FloatExpr floats -> new FloatTerm(ops);
          case StringExpr strings -> new StringTerm(ops);
          case BoolExpr bools -> new BoolTerm(ops);
          case RecordExpr records -> new RecordTerm(ops);
          default -> new DynTerm(ops);
        };
    return (S) made;
  }

  static IntExpr literal(long value) {
    return new IntTerm(List.of(new Op.IntLiteral(value)));
  }

  static BigIntExpr literal(BigInteger value) {
    return new BigIntTerm(List.of(new Op.BigIntLiteral(value)));
  }

  static FloatExpr literal(double value) {
    if (!Double.isFinite(value)) {
      throw Names.unprintable(value + " has no spelling; floats must be finite");
    }
    return new FloatTerm(List.of(new Op.FloatLiteral(value)));
  }

  static StringExpr literal(String value) {
    return new StringTerm(List.of(new Op.StringLiteral(Names.text(value))));
  }

  static BoolExpr literal(boolean value) {
    return new BoolTerm(List.of(new Op.BoolLiteral(value)));
  }

  /** {@code left op right}, with the type of {@code left}. */
  static <S> S like(Expr<S> left, Operand right, Op.Operator operator) {
    return typed(left, join(ops(left), ops(right), new Op.Binary(operator)));
  }

  /** {@code left op right}, a boolean. */
  static BoolExpr test(Expr<?> left, Operand right, Op.Operator operator) {
    return new BoolTerm(join(ops(left), ops(right), new Op.Binary(operator)));
  }

  static <S> S unary(Expr<S> operand, Op.Prefix prefix) {
    return typed(operand, join(ops(operand), List.of(), new Op.Unary(prefix)));
  }

  static BoolExpr is(Expr<?> variant, String tag) {
    return new BoolTerm(join(ops(variant), List.of(), new Op.Is(Names.check(tag))));
  }

  static <S> S at(Expr<S> array, List<Op> index) {
    return typed(array, join(ops(array), index, new Op.At()));
  }

  static <S> S select(Expr<?> record, FieldExpr<S> field) {
    List<String> path = ((Entry<?, ?, ?>) Handles.require(field)).handle.path();
    return typed(field, join(ops(record), List.of(), new Op.Select(path)));
  }

  static DynExpr member(Expr<?> record, String name) {
    return new DynTerm(join(ops(record), List.of(), new Op.Member(Names.check(name))));
  }

  static <S> S call(String function, Expr<S> argument) {
    return typed(argument, join(ops(argument), List.of(), new Op.Call(function)));
  }

  static List<Op> called(String function, Operand argument) {
    return join(ops(argument), List.of(), new Op.Call(function));
  }

  static DynExpr dynamic(Expr<?> operand) {
    return new DynTerm(ops(operand));
  }

  static IntExpr asInt(DynExpr operand) {
    return new IntTerm(ops(operand));
  }

  static BigIntExpr asBigInt(DynExpr operand) {
    return new BigIntTerm(ops(operand));
  }

  static FloatExpr asFloat(DynExpr operand) {
    return new FloatTerm(ops(operand));
  }

  static BoolExpr asBool(DynExpr operand) {
    return new BoolTerm(ops(operand));
  }

  static StringExpr asString(DynExpr operand) {
    return new StringTerm(ops(operand));
  }

  static RecordExpr asRecord(DynExpr operand) {
    return new RecordTerm(ops(operand));
  }

  /**
   * The field whose elements {@code ops} gives: the one it names or selects last, also through an
   * index, or null if it is something else.
   */
  static @Nullable List<String> field(List<Op> ops) {
    List<@Nullable List<String>> fields = new ArrayList<>();
    for (Op op : ops) {
      switch (op) {
        case Op.Ref(List<String> path) -> fields.add(path);
        case Op.Binder(Object identity, List<String> domain) -> fields.add(domain);
        case Op.Local(State.Definition definition) -> fields.add(definition.field());
        case Op.Select(List<String> path) -> fields.set(fields.size() - 1, path);
        case Op.At at -> fields.removeLast();
        case Op.Binary binary -> {
          fields.removeLast();
          fields.set(fields.size() - 1, null);
        }
        case Op.Comprehension comprehension -> {
          fields.removeLast();
          if (comprehension.filtered()) {
            fields.removeLast();
          }
          fields.set(fields.size() - 1, null);
        }
        case Op.Unary unary -> fields.set(fields.size() - 1, null);
        case Op.Is is -> fields.set(fields.size() - 1, null);
        case Op.Member member -> fields.set(fields.size() - 1, null);
        case Op.Call call -> fields.set(fields.size() - 1, null);
        default -> fields.add(null);
      }
    }
    return fields.getLast();
  }

  private static List<Op> join(List<Op> left, List<Op> right, Op last) {
    List<Op> ops = new ArrayList<>(left.size() + right.size() + 1);
    ops.addAll(left);
    ops.addAll(right);
    ops.add(last);
    return List.copyOf(ops);
  }
}
