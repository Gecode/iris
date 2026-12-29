package dev.gecode.iris.internal.read;

import dev.gecode.iris.IrisError;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.Span;
import dev.gecode.iris.internal.prepare.Plan;
import dev.gecode.iris.internal.prepare.Shape;
import dev.gecode.iris.internal.prepare.Type;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * Selects the witness of a failed check, and its context, by the rules of {@code
 * spec/1.0/operations.md}: it descends through the decisive operand of {@code &&} and {@code ||},
 * the first failing element of {@code all} and the first repeat of {@code distinct}, takes a
 * comparison's path operand or uniquely selected value, and falls back on the current record.
 *
 * <p>Local values and computed fields keep the place that their expression selects, which is the
 * witness of a check that uses them. A read without checks keeps none.
 */
final class Witnesses {
  /**
   * The input location of a value that a witness selects.
   *
   * @param path its result path
   * @param span its effective input source, or null
   */
  record Located(List<PathElement> path, @Nullable Span span) {}

  /**
   * A selected value with its context.
   *
   * @param place where the value is stored
   * @param binders the elements of the binders around it, outermost first
   * @param subscripts the input values that computed the subscripts of its path, in order
   */
  private record Found(Place place, List<Place> binders, List<Place> subscripts) {
    Found(Place place, List<Place> subscripts) {
      this(place, List.of(), subscripts);
    }
  }

  private final Executor executor;
  private final Evaluator evaluator;

  /** The place of the scalar in each slot: a local value's, or a binder's while it is descended. */
  private final @Nullable Place[] places;

  Witnesses(Executor executor, Evaluator evaluator, int slots) {
    this.executor = executor;
    this.evaluator = evaluator;
    this.places = new Place[slots];
  }

  /**
   * Selects the witness of the failed check {@code condition} in the current record.
   *
   * @param context receives the context entries of the witness
   */
  Located witness(Plan.Expr condition, List<IrisError.Witness> context) {
    Found found = find(condition, -1);
    if (found == null) {
      return executor.currentRecord();
    }
    Located witness = executor.located(found.place());
    Set<List<PathElement>> seen = new HashSet<>();
    seen.add(witness.path());
    for (List<Place> entries : List.of(found.binders(), found.subscripts())) {
      for (Place entry : entries) {
        Located located = executor.located(entry);
        if (seen.add(located.path())) {
          context.add(new IrisError.Witness(located.path(), located.span()));
        }
      }
    }
    return witness;
  }

  /**
   * Finds the value that the path {@code at} of a failed check names.
   *
   * @return its place, or null if it is a derived local value
   */
  @Nullable Place explicit(Plan.Load at) {
    Found found = path(at);
    return found == null ? null : found.place();
  }

  /** Keeps the place of the local {@code value} in {@code slot}. */
  void bind(int slot, Plan.Expr value) {
    if (Plan.scalar(value) != null) {
      places[slot] = select(value);
    }
  }

  /** Returns the place that the scalar {@code value} selects, or null if it is derived. */
  @Nullable Place select(Plan.Expr value) {
    Found found = find(value, -1);
    return found == null ? null : found.place();
  }

  /**
   * Finds the place that locates the value of {@code expression}, whose evaluation succeeded.
   *
   * @param binder the slot of the innermost binder around it, on which a path must depend, or -1
   * @return the place, or null if the value has none
   */
  private @Nullable Found find(Plan.Expr expression, int binder) {
    return switch (expression) {
      case Plan.Load load -> binder < 0 || depends(load, binder) ? path(load) : null;
      case Plan.Not not -> not.operand() instanceof Plan.Load load ? find(load, binder) : null;
      case Plan.Logic logic ->
          find(evaluator.test(logic.left()) == logic.and() ? logic.right() : logic.left(), binder);
      case Plan.Compare compare -> operand(compare, binder);
      case Plan.Size size -> {
        Found counted = find(size.target(), binder);
        yield counted == null ? null : new Found(counted.place(), List.of());
      }
      case Plan.Extremum extremum -> {
        Found array = path(extremum.target());
        yield array == null ? null : element(array, evaluator.extremum(array.place(), extremum));
      }
      case Plan.Distinct distinct -> {
        Found array = find(distinct.target(), binder);
        int row = array == null ? -1 : evaluator.firstRepeat(array.place());
        yield array == null || row < 0 ? null : element(array, row);
      }
      case Plan.Fold fold ->
          switch (fold.kind()) {
            case ALL -> failing(fold);
            case ANY -> evaluator.test(fold) ? null : find(fold.collection(), binder);
            case SUM -> null;
          };
      case Plan.Const constant -> null;
      case Plan.Arith arith -> null;
      case Plan.Negate negate -> null;
      case Plan.Sum sum -> null;
    };
  }

  /** Finds the first element of the collection of an {@code all} on which its body fails. */
  private @Nullable Found failing(Plan.Fold fold) {
    Found collection = path(fold.collection());
    if (collection == null) {
      return null;
    }
    Place array = collection.place();
    for (int row = evaluator.start(array); row < evaluator.end(array); row++) {
      if (evaluator.selects(fold, array, row) && !evaluator.test(fold.body())) {
        Found element = element(collection, row);
        places[fold.slot()] = element.place();
        Found inner = find(fold.body(), fold.slot());
        places[fold.slot()] = null;
        if (inner == null) {
          return element;
        }
        List<Place> binders = new ArrayList<>(inner.binders());
        binders.addFirst(element.place());
        List<Place> subscripts = new ArrayList<>(collection.subscripts());
        subscripts.addAll(inner.subscripts());
        return new Found(inner.place(), binders, subscripts);
      }
    }
    return null;
  }

  /**
   * Finds the operand that locates a comparison: the first direct path, which must depend on the
   * innermost binder if there is one, and otherwise the first uniquely selected value, but not the
   * witness of a computed bool.
   */
  private @Nullable Found operand(Plan.Compare compare, int binder) {
    List<Plan.Expr> operands = List.of(compare.left(), compare.right());
    for (Plan.Expr operand : operands) {
      Found found = operand instanceof Plan.Load ? find(operand, binder) : null;
      if (found != null) {
        return found;
      }
    }
    if (binder >= 0 || compare.type() == Type.Scalar.BOOL) {
      return null;
    }
    for (Plan.Expr operand : operands) {
      Found found = find(operand, -1);
      if (found != null) {
        return found;
      }
    }
    return null;
  }

  /** Returns the element of {@code array} at {@code row}. */
  private Found element(Found array, int row) {
    Shape element = ((Shape.Rows) array.place().shape()).element();
    return new Found(executor.origin(new Place(element, row)), array.subscripts());
  }

  /** Follows a path, or returns null if it starts at a derived local value or an index. */
  private @Nullable Found path(Plan.Expr expression) {
    if (!(expression instanceof Plan.Load load)) {
      return null;
    }
    if (load.root() instanceof Plan.SlotRoot slot && slot.type().scalar() != null) {
      Place place = places[slot.slot()];
      return place == null ? null : new Found(place, List.of());
    }
    List<Place> subscripts = new ArrayList<>();
    subscripts(load, subscripts);
    return new Found(executor.origin(evaluator.place(load)), subscripts);
  }

  /** Adds the input values that compute the subscripts within {@code expression}, in order. */
  private void subscripts(Plan.Expr expression, List<Place> subscripts) {
    switch (expression) {
      case Plan.Load load -> {
        for (Plan.Selector selector : load.selectors()) {
          if (selector instanceof Plan.Subscript subscript) {
            subscripts(subscript.index(), subscripts);
            Place place = select(subscript.index());
            if (place != null) {
              subscripts.add(place);
            }
          }
        }
      }
      case Plan.Arith arith -> {
        subscripts(arith.left(), subscripts);
        subscripts(arith.right(), subscripts);
      }
      case Plan.Negate negate -> subscripts(negate.operand(), subscripts);
      case Plan.Extremum extremum -> subscripts(extremum.target(), subscripts);
      case Plan.Sum sum -> subscripts(sum.target(), subscripts);
      case Plan.Fold fold -> subscripts(fold.collection(), subscripts);
      default -> {
        // The other expressions select no subscript for a value in them.
      }
    }
  }

  /** Returns whether {@code expression} uses the binder in {@code slot}. */
  private static boolean depends(Plan.Expr expression, int slot) {
    return switch (expression) {
      case Plan.Const constant -> false;
      case Plan.Load load ->
          (load.root() instanceof Plan.SlotRoot root && root.slot() == slot)
              || load.selectors().stream()
                  .anyMatch(selector ->
                      selector instanceof Plan.Subscript subscript
                          && depends(subscript.index(), slot));
      case Plan.Compare compare -> depends(compare.left(), slot) || depends(compare.right(), slot);
      case Plan.Arith arith -> depends(arith.left(), slot) || depends(arith.right(), slot);
      case Plan.Logic logic -> depends(logic.left(), slot) || depends(logic.right(), slot);
      case Plan.Negate negate -> depends(negate.operand(), slot);
      case Plan.Not not -> depends(not.operand(), slot);
      case Plan.Size size -> depends(size.target(), slot);
      case Plan.Distinct distinct -> depends(distinct.target(), slot);
      case Plan.Sum sum -> depends(sum.target(), slot);
      case Plan.Extremum extremum -> depends(extremum.target(), slot);
      case Plan.Fold fold ->
          depends(fold.collection(), slot)
              || (fold.filter() != null && depends(fold.filter(), slot))
              || depends(fold.body(), slot);
    };
  }
}
