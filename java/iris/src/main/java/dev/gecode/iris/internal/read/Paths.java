package dev.gecode.iris.internal.read;

import dev.gecode.iris.PathElement;
import dev.gecode.iris.internal.prepare.Plan;
import dev.gecode.iris.internal.prepare.Shape;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * Derives the result path of a place, which only a failed check needs: it finds the reader that
 * fills the place's column in the plan, and then the element index at each array level from the
 * offsets.
 */
final class Paths {
  /** A step from the root to a column: a field, or the elements of an array. */
  private sealed interface Step {
    record Field(String name) implements Step {}

    record Elements(int offsets) implements Step {}
  }

  private final Shape target;
  private final Deque<Step> steps = new ArrayDeque<>();

  private Paths(Shape target) {
    this.target = target;
  }

  /** Returns the path of {@code place} in the result of {@code root}. */
  static List<PathElement> of(Executor executor, Plan.Block root, Place place) {
    Paths paths = new Paths(place.shape());
    if (!paths.find(root)) {
      throw new IllegalStateException("no reader fills " + place);
    }
    List<PathElement> path = new ArrayList<>();
    int row = place.row();
    while (!paths.steps.isEmpty()) {
      switch (paths.steps.removeLast()) {
        case Step.Field(String name) -> path.addFirst(new PathElement.Name(name));
        case Step.Elements(int offsets) -> {
          int array = executor.arrayOf(offsets, row);
          path.addFirst(new PathElement.Index(row - executor.offset(offsets, array)));
          row = array;
        }
      }
    }
    return path;
  }

  /** Extends the steps to the target within what {@code reader} reads, or leaves them alone. */
  private boolean find(Plan.Reader reader) {
    return switch (reader) {
      case Plan.Scalar scalar -> fills(scalar.column());
      case Plan.Line line -> find(line.body());
      case Plan.Block block -> {
        if (target instanceof Shape.RecordShape record
            && block.starts() >= 0
            && block.starts() == record.starts()) {
          yield true;
        }
        for (Plan.Action action : block.actions()) {
          boolean found =
              switch (action) {
                case Plan.ReadField(String name, Plan.Reader field) -> within(name, field);
                case Plan.Compute(String name, Plan.Expr value, int column) -> {
                  if (fills(column)) {
                    steps.addLast(new Step.Field(name));
                    yield true;
                  }
                  yield false;
                }
                case Plan.Run(Plan.Reader inline) -> find(inline);
                default -> false;
              };
          if (found) {
            yield true;
          }
        }
        yield false;
      }
      case Plan.PatternLine pattern -> {
        if (target instanceof Shape.RecordShape record
            && pattern.starts() >= 0
            && pattern.starts() == record.starts()) {
          yield true;
        }
        for (Plan.Part part : pattern.parts()) {
          if (part instanceof Plan.Capture capture && within(capture.name(), capture.reader())) {
            yield true;
          }
        }
        yield false;
      }
      case Plan.Matrix matrix -> {
        Shape.MatrixShape shape = matrix.shape();
        if (target.equals(shape)) {
          yield true;
        }
        steps.addLast(new Step.Elements(shape.offsets()));
        if (target.equals(shape.element())) {
          yield true;
        }
        steps.addLast(new Step.Elements(shape.element().offsets()));
        if (fills(matrix.cell().column())) {
          yield true;
        }
        steps.removeLast();
        steps.removeLast();
        yield false;
      }
      case Plan.Repeat repeat -> {
        if (target instanceof Shape.ArrayShape array && array.offsets() == repeat.offsets()) {
          yield true;
        }
        steps.addLast(new Step.Elements(repeat.offsets()));
        if (find(repeat.element())) {
          yield true;
        }
        steps.removeLast();
        yield false;
      }
    };
  }

  private boolean within(@Nullable String name, Plan.Reader reader) {
    if (name == null) {
      return find(reader);
    }
    steps.addLast(new Step.Field(name));
    if (find(reader)) {
      return true;
    }
    steps.removeLast();
    return false;
  }

  private boolean fills(int column) {
    return target instanceof Shape.ScalarShape scalar && scalar.column() == column;
  }
}
