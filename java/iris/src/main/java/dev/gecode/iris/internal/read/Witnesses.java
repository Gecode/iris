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

  /**
   * What locates the scalar in each slot: a local value's place, with its context for a condition,
   * or the element of a binder while it is descended.
   */
  private final @Nullable Found[] locals;

  Witnesses(Executor executor, Evaluator evaluator, int slots) {
    this.executor = executor;
    this.evaluator = evaluator;
    this.locals = new Found[slots];
  }

  /**
   * Selects the witness of the failed check {@code condition} in the current record.
   *
   * @param context receives the context entries of the witness
   */
  Located witness(Plan.Expr condition, List<IrisError.Witness> context) {
    Found found = located(find(condition, -1));
    if (found == null) {
      return executor.currentRecord();
    }
    Located witness = executor.located(found.place());
    Set<List<PathElement>> seen = new HashSet<>();
    seen.add(witness.path());
    for (List<Place> entries : List.of(found.binders(), found.subscripts())) {
      for (Place entry : entries) {
        if (Evaluator.isAbsent(entry)) {
          continue;
        }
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

  /** Keeps what locates the local {@code value} in {@code slot}. */
  void bind(int slot, Plan.Expr value) {
    Type type = Plan.type(value);
    if (!type.direct()) {
      return;
    }
    Found found = value instanceof Plan.Load ? path(value) : located(find(value, -1));
    locals[slot] =
        found == null || type.scalar() == Type.Scalar.BOOL
            ? found
            : new Found(found.place(), List.of());
  }

  /** Returns whether {@code value} names a local scalar or a binder over scalars. */
  private static boolean isLocal(Plan.Expr value) {
    return value instanceof Plan.Load load
        && load.root() instanceof Plan.SlotRoot slot
        && slot.type().direct();
  }

  /** Returns the place that the scalar {@code value} selects, or null if it is derived. */
  @Nullable Place select(Plan.Expr value) {
    Found found = located(find(value, -1));
    return found == null ? null : found.place();
  }

  /** Returns {@code found}, or null for a default, which has no location in the input. */
  private @Nullable Found located(@Nullable Found found) {
    return found == null || executor.isDefault(found.place()) ? null : found;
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
      case Plan.Size size -> find(size.target(), binder);
      case Plan.Present present -> find(present.target(), binder);
      case Plan.TagTest test -> find(test.target(), binder);
      case Plan.Extremum extremum -> element(extremum.target(), evaluator.extremum(extremum));
      case Plan.Distinct distinct -> {
        int row =
            binder < 0 || depends(distinct.target(), binder) ? evaluator.firstRepeat(distinct) : -1;
        yield row < 0 ? null : element(distinct.target(), row);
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
      case Plan.Round round -> null;
      case Plan.Sum sum -> null;
      case Plan.Flatten flatten -> null;
    };
  }

  /** Finds the first element of the collection of an {@code all} on which its body fails. */
  private @Nullable Found failing(Plan.Fold fold) {
    Place array = evaluator.value(fold.collection());
    for (int row = evaluator.start(array); row < evaluator.end(array); row++) {
      if (evaluator.selects(fold, array, row) && !evaluator.test(fold.body())) {
        Found element = element(fold.collection(), row);
        locals[fold.slot()] = new Found(element.place(), List.of());
        Found inner = located(find(fold.body(), fold.slot()));
        locals[fold.slot()] = null;
        if (inner == null) {
          return located(element);
        }
        List<Place> binders = new ArrayList<>(inner.binders());
        if (located(element) != null) {
          binders.addFirst(element.place());
        }
        List<Place> subscripts = new ArrayList<>(element.subscripts());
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
      Found found = operand instanceof Plan.Load ? located(find(operand, binder)) : null;
      if (found != null) {
        // A comparison keeps the subscripts of its own operands, not those of a local condition.
        return isLocal(operand) ? new Found(found.place(), List.of()) : found;
      }
    }
    if (binder >= 0 || compare.type() == Type.Scalar.BOOL) {
      return null;
    }
    for (Plan.Expr operand : operands) {
      Found found = located(find(operand, -1));
      if (found != null) {
        return found;
      }
    }
    return null;
  }

  /** Returns the element at {@code row} of the array {@code target}. */
  private Found element(Plan.Expr target, int row) {
    Shape element = ((Shape.Rows) evaluator.value(target).shape()).element();
    List<Place> subscripts = new ArrayList<>();
    subscripts(target, subscripts);
    return new Found(origin(new Place(element, row)), subscripts);
  }

  private Place origin(Place place) {
    return executor.origin(evaluator.resolve(place));
  }

  /**
   * Follows a path, or returns null if it names a derived local value, an index or a flattened
   * array.
   */
  private @Nullable Found path(Plan.Expr expression) {
    if (!(expression instanceof Plan.Load load)) {
      return null;
    }
    if (load.root() instanceof Plan.SlotRoot slot && slot.type().direct()) {
      return locals[slot.slot()];
    }
    Place place = origin(evaluator.place(load));
    if (place.shape() instanceof Shape.FlatShape) {
      return null;
    }
    List<Place> subscripts = new ArrayList<>();
    subscripts(load, subscripts);
    return new Found(place, subscripts);
  }

  /** Adds the input values that compute the subscripts of the array or path {@code selected}. */
  private void subscripts(Plan.Expr selected, List<Place> subscripts) {
    if (selected instanceof Plan.Flatten flatten) {
      subscripts(flatten.target(), subscripts);
    } else if (selected instanceof Plan.Load load) {
      for (Plan.Selector selector : load.selectors()) {
        if (selector instanceof Plan.Subscript subscript) {
          inputs(subscript.index(), subscripts);
        }
      }
    }
  }

  /**
   * Adds the input values that compute {@code operand} of a subscript, in evaluation order. Those
   * of a path are the ones of its own subscripts and then the value that it selects.
   */
  private void inputs(Plan.Expr operand, List<Place> inputs) {
    switch (operand) {
      case Plan.Arith arith -> {
        inputs(arith.left(), inputs);
        inputs(arith.right(), inputs);
      }
      case Plan.Negate negate -> inputs(negate.operand(), inputs);
      case Plan.Round round -> inputs(round.operand(), inputs);
      case Plan.Size size -> inputs(size.target(), inputs);
      case Plan.Sum sum -> inputs(sum.target(), inputs);
      case Plan.Fold fold -> inputs(fold.collection(), inputs);
      case Plan.Flatten flatten -> inputs(flatten.target(), inputs);
      default -> {
        Found found = located(find(operand, -1));
        if (found != null) {
          inputs.addAll(found.subscripts());
          inputs.add(found.place());
        }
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
      case Plan.Round round -> depends(round.operand(), slot);
      case Plan.Not not -> depends(not.operand(), slot);
      case Plan.Size size -> depends(size.target(), slot);
      case Plan.Present present -> depends(present.target(), slot);
      case Plan.TagTest test -> depends(test.target(), slot);
      case Plan.Flatten flatten -> depends(flatten.target(), slot);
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
