package dev.gecode.iris.internal.read;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.internal.prepare.Plan;
import dev.gecode.iris.internal.prepare.Shape;
import dev.gecode.iris.internal.prepare.Type;
import dev.gecode.iris.internal.syntax.Region;
import java.math.BigInteger;
import java.util.HashSet;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * Evaluates typed expressions over the columns of a read in progress.
 *
 * <p>Arithmetic is checked at each operator, and a float stays finite; {@code &&} and {@code ||}
 * short-circuit. Floats are their bits. Strings and big integers are indices into the pools of the
 * read, which gain a computed big integer only when it is the value of a whole expression. Strings
 * compare by Unicode scalar values. An evaluation error reports the failing operator, function name
 * or subscript, with the current result path.
 */
final class Evaluator {
  private final Executor executor;
  private final Work work;
  private final long[] slotValues;
  private final @Nullable Place[] slotPlaces;

  /** Makes an evaluator whose slots start with the values {@code slots}, which it keeps. */
  Evaluator(Executor executor, long[] slots) {
    this.executor = executor;
    this.work = executor.work();
    this.slotValues = slots;
    this.slotPlaces = new Place[slots.length];
  }

  private IrisException error(ErrorCode code, String message, Region region) {
    return executor.evaluationError(code, message, region);
  }

  // Slots.

  /** {@return the values of the slots that hold a scalar} */
  long[] slots() {
    return slotValues;
  }

  /** Sets {@code slot} to the scalar {@code value}. */
  void set(int slot, long value) {
    slotValues[slot] = value;
  }

  /** Evaluates {@code value} into {@code slot}, without requiring that it is present. */
  void assign(int slot, Plan.Expr value) {
    if (Plan.type(value).direct()) {
      slotValues[slot] = scalar(value);
    } else {
      slotPlaces[slot] = place(value);
    }
  }

  // Evaluation.

  /** Returns whether the bool {@code condition} holds. */
  boolean test(Plan.Expr condition) {
    return scalar(condition) != 0;
  }

  /**
   * Evaluates a scalar expression: an int, the bits of a float, a bool as 0 or 1, or the pool index
   * of a string or big integer.
   */
  long scalar(Plan.Expr expression) {
    work.step();
    return switch (expression) {
      case Plan.Const constant -> constant.value();
      case Plan.Load load -> load(load);
      case Plan.Compare compare when compare.type() == Type.Scalar.BIGINT -> {
        BigInteger left = big(compare.left());
        BigInteger right = big(compare.right());
        work.charge(left);
        yield compare.operator().holds(left.compareTo(right)) ? 1 : 0;
      }
      case Plan.Arith arith when arith.type() == Type.Scalar.BIGINT -> executor.intern(big(arith));
      case Plan.Negate negate when negate.type() == Type.Scalar.BIGINT ->
          executor.intern(big(negate));
      case Plan.Sum sum when sum.type() == Type.Scalar.BIGINT -> executor.intern(big(sum));
      case Plan.Fold fold when fold.type() == Type.Scalar.BIGINT -> executor.intern(big(fold));
      case Plan.Compare compare -> {
        long left = scalar(compare.left());
        long right = scalar(compare.right());
        yield compare.operator().holds(compare(compare.type(), left, right)) ? 1 : 0;
      }
      case Plan.Arith arith ->
          arith.type() == Type.Scalar.FLOAT ? floatArithmetic(arith) : arithmetic(arith);
      case Plan.Negate negate -> {
        long operand = scalar(negate.operand());
        if (negate.type() == Type.Scalar.FLOAT) {
          yield Double.doubleToRawLongBits(-Double.longBitsToDouble(operand));
        }
        if (operand == Long.MIN_VALUE) {
          throw overflow(negate.region());
        }
        yield -operand;
      }
      case Plan.Logic logic -> {
        boolean left = test(logic.left());
        yield (logic.and() ? left && test(logic.right()) : left || test(logic.right())) ? 1 : 0;
      }
      case Plan.Not not -> test(not.operand()) ? 0 : 1;
      case Plan.TagTest test -> {
        Place variant = value(test.target());
        yield arm(variant) == test.arm() ? 1 : 0;
      }
      case Plan.Size size -> {
        if (Plan.scalar(size.target()) == Type.Scalar.STRING) {
          String text = executor.string(scalar(size.target()));
          work.charge(text.length());
          yield text.codePointCount(0, text.length());
        }
        Place array = value(size.target());
        yield end(array) - start(array);
      }
      case Plan.Present present -> isPresent(present.target()) ? 1 : 0;
      case Plan.Distinct distinct -> firstRepeat(distinct) < 0 ? 1 : 0;
      case Plan.Sum sum -> {
        Place array = value(sum.target());
        Region region = Plan.region(sum.target());
        long total = 0;
        work.charge(end(array) - start(array));
        for (int row = start(array); row < end(array); row++) {
          total = add(sum.type(), total, element(array, row, region), sum.region());
        }
        yield total;
      }
      case Plan.Extremum extremum -> {
        int row = extremum(extremum);
        yield element(value(extremum.target()), row, Plan.region(extremum.target()));
      }
      case Plan.Fold fold -> fold(fold);
      case Plan.Round round -> round(round);
      case Plan.Flatten flatten -> throw new IllegalStateException("not a scalar: " + flatten);
    };
  }

  /** Evaluates an expression whose value is a big integer. */
  private BigInteger big(Plan.Expr expression) {
    work.step();
    return switch (expression) {
      case Plan.Arith arith -> {
        BigInteger left = big(arith.left());
        BigInteger right = big(arith.right());
        work.charge(left);
        work.charge(right);
        yield switch (arith.operator()) {
          case ADD -> left.add(right);
          case SUBTRACT -> left.subtract(right);
          case MULTIPLY, DIVIDE, REMAINDER ->
              throw new IllegalStateException("no big integer operator: " + arith.operator());
        };
      }
      case Plan.Negate negate -> big(negate.operand()).negate();
      case Plan.Sum sum -> {
        Place array = value(sum.target());
        Region region = Plan.region(sum.target());
        BigInteger total = BigInteger.ZERO;
        for (int row = start(array); row < end(array); row++) {
          work.step();
          work.charge(total);
          BigInteger value = executor.big(element(array, row, region));
          work.charge(value);
          total = total.add(value);
        }
        yield total;
      }
      case Plan.Fold fold -> {
        Place array = value(fold.collection());
        BigInteger total = BigInteger.ZERO;
        for (int row = start(array); row < end(array); row++) {
          if (selects(fold, array, row)) {
            BigInteger value = big(fold.body());
            work.charge(total);
            work.charge(value);
            total = total.add(value);
          }
        }
        yield total;
      }
      default -> executor.big(scalar(expression));
    };
  }

  /** Returns the number of the arm that the variant at {@code place} has. */
  private int arm(Place place) {
    int index = ((Shape.VariantShape) place.shape()).index();
    return Shape.ChosenShape.arm(executor.value(index, place.row()));
  }

  private boolean isPresent(Plan.Expr target) {
    if (Plan.type(target).direct()) {
      scalar(target);
      return true;
    }
    return !isAbsent(resolve(place(target)));
  }

  /** Evaluates an expression that has a place and requires that its value is present. */
  Place value(Plan.Expr expression) {
    return demand(place(expression), Plan.region(expression));
  }

  /**
   * Evaluates an expression that has a place: a path, except to a value that a slot holds itself,
   * or a flattened array. The value may be absent.
   */
  Place place(Plan.Expr expression) {
    return switch (expression) {
      case Plan.Load load -> follow(load);
      case Plan.Flatten flatten -> flatten(flatten);
      default -> throw new IllegalStateException("no place: " + expression);
    };
  }

  /**
   * Returns the place of the value itself at {@code place}, behind the rows that find it, or the
   * place of the first of them that says it is absent.
   */
  Place resolve(Place place) {
    Place at = place;
    while (true) {
      switch (at.shape()) {
        case Shape.IndexedShape indexed -> {
          long row = executor.value(indexed.index(), at.row());
          if (row < 0) {
            return at;
          }
          at = new Place(indexed.element(), (int) row);
        }
        case Shape.ChosenShape chosen -> {
          long entry = executor.value(chosen.index(), at.row());
          at = new Place(chosen.arms().get(Shape.ChosenShape.arm(entry)), (int) entry);
        }
        default -> {
          return at;
        }
      }
    }
  }

  /** Returns whether the resolved {@code place} has no value. */
  static boolean isAbsent(Place place) {
    return place.shape() instanceof Shape.IndexedShape
        || place.shape() instanceof Shape.MissingShape;
  }

  /** Returns the place of the value itself at {@code place}, which {@code region} needs. */
  private Place demand(Place place, Region region) {
    Place value = resolve(place);
    if (isAbsent(value)) {
      throw executor.absent(value, region);
    }
    return value;
  }

  private Place follow(Plan.Load load) {
    Shape shape;
    int row;
    switch (load.root()) {
      case Plan.FieldRoot(int depth, String name, Shape fieldShape) -> {
        shape = fieldShape;
        row = executor.row(depth);
      }
      case Plan.SlotRoot(int slot, Type type) -> {
        Place value = slotPlaces[slot];
        if (value == null) {
          throw new IllegalStateException("slot " + slot + " is unset");
        }
        shape = value.shape();
        row = value.row();
      }
    }
    for (Plan.Selector selector : load.selectors()) {
      switch (selector) {
        case Plan.Member member -> shape = select(member, shape);
        case Plan.Subscript(Plan.Expr index, Region base, Region region) -> {
          Place array = demand(new Place(shape, row), base);
          long value = scalar(index);
          int start = start(array);
          int size = end(array) - start;
          if (value < 0 || value >= size) {
            throw error(
                ErrorCode.E_EVAL_INDEX,
                "the index " + value + " is outside an array of " + size,
                region);
          }
          row = start + (int) value;
          shape = ((Shape.Rows) array.shape()).element();
        }
      }
    }
    return new Place(shape, row);
  }

  /**
   * Selects a field of a value of {@code shape}, which differs from the shape that preparation knew
   * if one reader of a conditional or arm of a choice read the value.
   */
  @SuppressWarnings("ReferenceEquality") // Equal shapes that differ select equal fields.
  private static Shape select(Plan.Member member, Shape shape) {
    if (shape == member.base()) {
      return member.shape();
    }
    Shape selected = shape.select(member.name());
    if (selected == null) {
      throw new IllegalStateException("no field " + member.name() + " in " + shape);
    }
    return selected;
  }

  /** Gathers the elements of an array without one layer. */
  private Place flatten(Plan.Flatten flatten) {
    Place array = value(flatten.target());
    Shape element = ((Shape.Rows) array.shape()).element();
    boolean optional = element.optional();
    Shape.ChosenShape gathered = flatten.gathered();
    Column rows = executor.column(gathered.index());
    rows.clear();
    for (int row = start(array); row < end(array); row++) {
      work.step();
      Place inner = resolve(new Place(element, row));
      if (!optional) {
        int arm = arm(gathered, ((Shape.Rows) inner.shape()).element());
        work.charge(end(inner) - start(inner));
        for (int k = start(inner); k < end(inner); k++) {
          rows.add(Shape.ChosenShape.entry(arm, k));
        }
      } else if (!isAbsent(inner)) {
        rows.add(Shape.ChosenShape.entry(arm(gathered, inner.shape()), inner.row()));
      }
    }
    executor.offsets(flatten.shape().offsets()).put(1, rows.size());
    return new Place(flatten.shape(), 0);
  }

  /** Returns the number of the arm of {@code gathered} that has {@code shape}. */
  private static int arm(Shape.ChosenShape gathered, Shape shape) {
    return gathered.arms().size() == 1 ? 0 : gathered.arms().indexOf(shape);
  }

  private long load(Plan.Load load) {
    if (load.root() instanceof Plan.SlotRoot slot && slot.type().direct()) {
      return slotValues[slot.slot()];
    }
    Place value = demand(follow(load), load.region());
    return executor.value(((Shape.ScalarShape) value.shape()).column(), value.row());
  }

  private long arithmetic(Plan.Arith arith) {
    long left = scalar(arith.left());
    long right = scalar(arith.right());
    Region region = arith.region();
    return switch (arith.operator()) {
      case ADD -> add(left, right, region);
      case SUBTRACT -> {
        long result = left - right;
        if (((left ^ right) & (left ^ result)) < 0) {
          throw overflow(region);
        }
        yield result;
      }
      case MULTIPLY -> {
        long high = Math.multiplyHigh(left, right);
        long result = left * right;
        if ((high != 0 || result < 0) && (high != -1 || result >= 0)) {
          throw overflow(region);
        }
        yield result;
      }
      case DIVIDE -> {
        if (right == 0) {
          throw error(ErrorCode.E_EVAL_DIVISION, "division by zero", region);
        }
        if (left == Long.MIN_VALUE && right == -1) {
          throw overflow(region);
        }
        yield left / right;
      }
      case REMAINDER -> {
        if (right == 0) {
          throw error(ErrorCode.E_EVAL_DIVISION, "remainder by zero", region);
        }
        yield right == -1 ? 0 : left % right;
      }
    };
  }

  private long floatArithmetic(Plan.Arith arith) {
    double left = Double.longBitsToDouble(scalar(arith.left()));
    double right = Double.longBitsToDouble(scalar(arith.right()));
    Region region = arith.region();
    double result =
        switch (arith.operator()) {
          case ADD -> left + right;
          case SUBTRACT -> left - right;
          case MULTIPLY -> left * right;
          case DIVIDE -> {
            if (right == 0) {
              throw error(ErrorCode.E_EVAL_DIVISION, "division by zero", region);
            }
            yield left / right;
          }
          case REMAINDER -> throw new IllegalStateException("floats have no remainder");
        };
    return finite(result, region);
  }

  /** Returns the bits of {@code result}, which must be finite. */
  private long finite(double result, Region region) {
    if (!Double.isFinite(result)) {
      throw error(ErrorCode.E_EVAL_NONFINITE, "the result is too large for a float", region);
    }
    return Double.doubleToRawLongBits(result);
  }

  private long round(Plan.Round round) {
    double value = Double.longBitsToDouble(scalar(round.operand()));
    double result =
        switch (round.rounding()) {
          case FLOOR -> Math.floor(value);
          case CEIL -> Math.ceil(value);
          case ROUND -> {
            // The fraction is exact, unlike the sum of the value and a half.
            double whole = value < 0 ? Math.ceil(value) : Math.floor(value);
            yield Math.abs(value - whole) < 0.5 ? whole : whole + Math.copySign(1, value);
          }
        };
    if (result < -0x1p63 || result >= 0x1p63) {
      throw overflow(round.region());
    }
    return (long) result;
  }

  private long add(Type.Scalar type, long left, long right, Region region) {
    return type == Type.Scalar.FLOAT
        ? finite(Double.longBitsToDouble(left) + Double.longBitsToDouble(right), region)
        : add(left, right, region);
  }

  private long add(long left, long right, Region region) {
    long result = left + right;
    if (((left ^ result) & (right ^ result)) < 0) {
      throw overflow(region);
    }
    return result;
  }

  private IrisException overflow(Region region) {
    return error(ErrorCode.E_EVAL_OVERFLOW, "the result is not a signed 64-bit integer", region);
  }

  private int compareStrings(long left, long right) {
    String a = executor.string(left);
    String b = executor.string(right);
    work.charge(Math.min(a.length(), b.length()));
    int at = 0;
    int bt = 0;
    while (at < a.length() && bt < b.length()) {
      int ca = a.codePointAt(at);
      int cb = b.codePointAt(bt);
      if (ca != cb) {
        return Integer.compare(ca, cb);
      }
      at += Character.charCount(ca);
      bt += Character.charCount(cb);
    }
    return Boolean.compare(at < a.length(), bt < b.length());
  }

  /** Returns how two values of one scalar type compare. */
  int compare(Type.Scalar type, long left, long right) {
    return switch (type) {
      case INT, BOOL -> Long.compare(left, right);
      case BIGINT -> {
        work.charge(executor.big(left));
        yield executor.big(left).compareTo(executor.big(right));
      }
      case STRING -> compareStrings(left, right);
      case FLOAT -> {
        // Both zeros are equal, unlike in Double.compare.
        double a = Double.longBitsToDouble(left);
        double b = Double.longBitsToDouble(right);
        yield a < b ? -1 : a > b ? 1 : 0;
      }
    };
  }

  int start(Place array) {
    return executor.offset(((Shape.Rows) array.shape()).offsets(), array.row());
  }

  int end(Place array) {
    return executor.offset(((Shape.Rows) array.shape()).offsets(), array.row() + 1);
  }

  /** Returns the scalar element of {@code array} at {@code row}, which {@code region} needs. */
  private long element(Place array, int row, Region region) {
    Shape element = ((Shape.Rows) array.shape()).element();
    if (element instanceof Shape.ScalarShape scalar) {
      return executor.value(scalar.column(), row);
    }
    Place value = demand(new Place(element, row), region);
    return executor.value(((Shape.ScalarShape) value.shape()).column(), value.row());
  }

  /** Returns the row of the first repeated scalar of the array of {@code distinct}, or -1. */
  int firstRepeat(Plan.Distinct distinct) {
    Place array = value(distinct.target());
    Region region = Plan.region(distinct.target());
    Type.Scalar type = ((Shape.Rows) array.shape()).element().scalar();
    Set<Object> seen = new HashSet<>();
    for (int row = start(array); row < end(array); row++) {
      work.step();
      long value = element(array, row, region);
      Object key =
          switch (type) {
            case STRING -> {
              String text = executor.string(value);
              work.charge(text.length());
              yield text;
            }
            case BIGINT -> {
              work.charge(executor.big(value));
              yield executor.big(value);
            }
            // Adding zero makes both zeros equal.
            case FLOAT -> Double.longBitsToDouble(value) + 0.0;
            case null, default -> value;
          };
      if (!seen.add(key)) {
        return row;
      }
    }
    return -1;
  }

  /** Returns the row of the first least or greatest element of the array of {@code extremum}. */
  int extremum(Plan.Extremum extremum) {
    Place array = value(extremum.target());
    Region region = Plan.region(extremum.target());
    int start = start(array);
    int end = end(array);
    if (start == end) {
      throw error(ErrorCode.E_EVAL_EMPTY, "the array is empty", extremum.region());
    }
    work.charge(end - start);
    int best = start;
    long bestValue = element(array, start, region);
    for (int row = start + 1; row < end; row++) {
      long value = element(array, row, region);
      int order = compare(extremum.type(), value, bestValue);
      if (extremum.max() ? order > 0 : order < 0) {
        best = row;
        bestValue = value;
      }
    }
    return best;
  }

  /** Binds the binder of {@code fold} to the element of {@code array} at {@code row}. */
  private void bind(Plan.Fold fold, Place array, int row) {
    Shape element = ((Shape.Rows) array.shape()).element();
    if (fold.element().direct() && element instanceof Shape.ScalarShape scalar) {
      slotValues[fold.slot()] = executor.value(scalar.column(), row);
    } else {
      slotPlaces[fold.slot()] = new Place(element, row);
    }
  }

  /** Returns whether the element at {@code row} passes the fold's filter, after binding it. */
  boolean selects(Plan.Fold fold, Place array, int row) {
    work.step();
    bind(fold, array, row);
    Plan.Expr filter = fold.filter();
    return filter == null || test(filter);
  }

  private long fold(Plan.Fold fold) {
    Place array = value(fold.collection());
    return switch (fold.kind()) {
      case SUM -> {
        long total = 0;
        for (int row = start(array); row < end(array); row++) {
          if (selects(fold, array, row)) {
            total = add(fold.type(), total, scalar(fold.body()), fold.region());
          }
        }
        yield total;
      }
      case ALL, ANY -> {
        boolean all = fold.kind() == Plan.FoldKind.ALL;
        for (int row = start(array); row < end(array); row++) {
          if (selects(fold, array, row) && test(fold.body()) != all) {
            yield all ? 0 : 1;
          }
        }
        yield all ? 1 : 0;
      }
    };
  }
}
