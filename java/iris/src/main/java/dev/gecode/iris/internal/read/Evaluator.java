package dev.gecode.iris.internal.read;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.internal.prepare.Plan;
import dev.gecode.iris.internal.prepare.Shape;
import dev.gecode.iris.internal.prepare.Type;
import dev.gecode.iris.internal.syntax.LargeStack;
import dev.gecode.iris.internal.syntax.Region;
import java.util.HashSet;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * Evaluates typed expressions over the columns of a read in progress.
 *
 * <p>Int arithmetic is checked at each operator; {@code &&} and {@code ||} short-circuit. Strings
 * are indices into the read's string pool and compare by Unicode scalar values. An evaluation error
 * reports the failing operator, function name or subscript, with the current result path.
 */
final class Evaluator {
  private final Executor executor;
  private final long[] slotValues;
  private final @Nullable Place[] slotPlaces;

  Evaluator(Executor executor, int slots) {
    this.executor = executor;
    this.slotValues = new long[slots];
    this.slotPlaces = new Place[slots];
  }

  private IrisException error(ErrorCode code, String message, Region region) {
    return executor.evaluationError(code, message, region);
  }

  // Slots.

  /** Sets {@code slot} to the int {@code value}. */
  void set(int slot, long value) {
    slotValues[slot] = value;
  }

  /** Evaluates {@code value} into {@code slot}. */
  void assign(int slot, Plan.Expr value) {
    if (Plan.scalar(value) != null) {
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

  /** Evaluates a scalar expression: an int, a bool as 0 or 1, or a string's pool index. */
  long scalar(Plan.Expr expression) {
    LargeStack.stopIfInterrupted();
    return switch (expression) {
      case Plan.Const constant -> constant.value();
      case Plan.Load load -> load(load);
      case Plan.Compare compare -> {
        long left = scalar(compare.left());
        long right = scalar(compare.right());
        int order =
            compare.type() == Type.Scalar.STRING
                ? compareStrings(left, right)
                : Long.compare(left, right);
        yield compare.operator().holds(order) ? 1 : 0;
      }
      case Plan.Arith arith -> arithmetic(arith);
      case Plan.Negate negate -> {
        long operand = scalar(negate.operand());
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
      case Plan.Size size -> {
        if (Plan.scalar(size.target()) == Type.Scalar.STRING) {
          String text = executor.string(scalar(size.target()));
          yield text.codePointCount(0, text.length());
        }
        Place array = place(size.target());
        yield end(array) - start(array);
      }
      case Plan.Distinct distinct -> firstRepeat(place(distinct.target())) < 0 ? 1 : 0;
      case Plan.Sum sum -> {
        Place array = place(sum.target());
        long total = 0;
        for (int row = start(array); row < end(array); row++) {
          total = add(total, element(array, row), sum.region());
        }
        yield total;
      }
      case Plan.Extremum extremum -> {
        Place array = place(extremum.target());
        yield element(array, extremum(array, extremum));
      }
      case Plan.Fold fold -> fold(fold);
    };
  }

  /** Evaluates a record or array expression. */
  Place place(Plan.Expr expression) {
    if (!(expression instanceof Plan.Load load)) {
      throw new IllegalStateException("not a record or array: " + expression);
    }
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
        case Plan.Member(String name, Shape selected) -> shape = selected;
        case Plan.Subscript(Plan.Expr index, Region region) -> {
          Place array = new Place(shape, row);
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
          shape = ((Shape.ArrayShape) shape).element();
        }
      }
    }
    return new Place(shape, row);
  }

  private long load(Plan.Load load) {
    if (load.root() instanceof Plan.SlotRoot slot && slot.type().scalar() != null) {
      return slotValues[slot.slot()];
    }
    Place value = place(load);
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

  /** Returns how two elements of one scalar type compare. */
  private int compare(Type.Scalar type, long left, long right) {
    return type == Type.Scalar.STRING ? compareStrings(left, right) : Long.compare(left, right);
  }

  int start(Place array) {
    return executor.offset(((Shape.ArrayShape) array.shape()).offsets(), array.row());
  }

  int end(Place array) {
    return executor.offset(((Shape.ArrayShape) array.shape()).offsets(), array.row() + 1);
  }

  /** Returns the scalar element of {@code array} at {@code row}. */
  long element(Place array, int row) {
    Shape.ScalarShape element = (Shape.ScalarShape) ((Shape.ArrayShape) array.shape()).element();
    return executor.value(element.column(), row);
  }

  /** Returns the row of the first repeated scalar of {@code array}, or -1. */
  int firstRepeat(Place array) {
    Shape.ScalarShape element = (Shape.ScalarShape) ((Shape.ArrayShape) array.shape()).element();
    boolean strings = element.type() == Type.Scalar.STRING;
    Set<Object> seen = new HashSet<>();
    for (int row = start(array); row < end(array); row++) {
      LargeStack.stopIfInterrupted();
      long value = element(array, row);
      if (!seen.add(strings ? executor.string(value) : (Object) value)) {
        return row;
      }
    }
    return -1;
  }

  /** Returns the row of the first least or greatest element. */
  int extremum(Place array, Plan.Extremum extremum) {
    int start = start(array);
    int end = end(array);
    if (start == end) {
      throw error(ErrorCode.E_EVAL_EMPTY, "the array is empty", extremum.region());
    }
    int best = start;
    for (int row = start + 1; row < end; row++) {
      int order = compare(extremum.type(), element(array, row), element(array, best));
      if (extremum.max() ? order > 0 : order < 0) {
        best = row;
      }
    }
    return best;
  }

  /** Binds the binder of {@code fold} to the element of {@code array} at {@code row}. */
  private void bind(Plan.Fold fold, Place array, int row) {
    Shape element = ((Shape.ArrayShape) array.shape()).element();
    if (element instanceof Shape.ScalarShape scalar) {
      slotValues[fold.slot()] = executor.value(scalar.column(), row);
    } else {
      slotPlaces[fold.slot()] = new Place(element, row);
    }
  }

  /** Returns whether the element at {@code row} passes the fold's filter, after binding it. */
  boolean selects(Plan.Fold fold, Place array, int row) {
    LargeStack.stopIfInterrupted();
    bind(fold, array, row);
    Plan.Expr filter = fold.filter();
    return filter == null || test(filter);
  }

  private long fold(Plan.Fold fold) {
    Place array = place(fold.collection());
    return switch (fold.kind()) {
      case SUM -> {
        long total = 0;
        for (int row = start(array); row < end(array); row++) {
          if (selects(fold, array, row)) {
            total = add(total, scalar(fold.body()), fold.region());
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
