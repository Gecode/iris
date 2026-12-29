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
 * offsets, and the slot or record of a section's value from the column of rows that finds it.
 */
final class Paths {
  /** A step from the root to a column, which turns a row below it into the row above. */
  private sealed interface Step {
    record Field(String name) implements Step {}

    /** A computed field of a record with a start column. */
    record Computed(String name, int starts) implements Step {}

    record Elements(int offsets) implements Step {}

    /** The value of an optional arm, whose row the entry of the record in a column holds. */
    record Indexed(int index) implements Step {}

    /**
     * The value that the reader {@code arm} of a conditional or the arm of a choice stored, as an
     * entry tells.
     */
    record Chosen(int index, int arm) implements Step {}

    /**
     * An element of a keyed reader, whose row the entry of its slot in a column holds unless the
     * reader of the array is still reading it.
     */
    record Keyed(int index, int offsets, int payload) implements Step {}

    /** A value of the arm of a discarded section, which the record at a depth is reading. */
    record Discarded(int depth) implements Step {}
  }

  /**
   * Where a place is in the result.
   *
   * @param path its path
   * @param starts for a value of a computed field, the start column of the record that defines the
   *     field; otherwise -1
   * @param row the row of that record
   */
  record Found(List<PathElement> path, int starts, int row) {}

  private final Shape target;
  private final Deque<Step> steps = new ArrayDeque<>();

  private Paths(Shape target) {
    this.target = target;
  }

  /** Finds {@code place} in the result of {@code root}. */
  static Found find(Executor executor, Plan.Block root, Place place) {
    if (place.shape()
        instanceof Shape.MissingShape(Shape.RecordShape record, String name, boolean excluded)) {
      Found arm = find(executor, root, new Place(record, place.row()));
      arm.path().add(new PathElement.Name(name));
      return arm;
    }
    Paths paths = new Paths(place.shape());
    if (!paths.find(root)) {
      throw new IllegalStateException("no reader fills " + place);
    }
    List<PathElement> path = new ArrayList<>();
    int row = place.row();
    int starts = -1;
    int definingRow = -1;
    while (!paths.steps.isEmpty()) {
      switch (paths.steps.removeLast()) {
        case Step.Field(String name) -> path.addFirst(new PathElement.Name(name));
        case Step.Computed(String name, int recordStarts) -> {
          path.addFirst(new PathElement.Name(name));
          starts = recordStarts;
          definingRow = row;
        }
        case Step.Elements(int offsets) -> {
          int array = executor.arrayOf(offsets, row);
          path.addFirst(new PathElement.Index(row - executor.offset(offsets, array)));
          row = array;
        }
        case Step.Indexed(int index) -> row = executor.indexOf(index, row);
        case Step.Chosen(int index, int arm) ->
            row = executor.indexOf(index, Shape.ChosenShape.entry(arm, row));
        case Step.Keyed(int index, int offsets, int payload) -> {
          int slot = index < 0 ? -1 : executor.indexOf(index, row);
          if (slot < 0) {
            path.addFirst(new PathElement.Index(executor.openSlot(payload)));
            row = executor.openRow(payload);
          } else {
            row = executor.arrayOf(offsets, slot);
            path.addFirst(new PathElement.Index(slot - executor.offset(offsets, row)));
          }
        }
        case Step.Discarded(int depth) -> row = executor.row(depth);
      }
    }
    return new Found(path, starts, definingRow);
  }

  /** Extends the steps to the target within what {@code reader} reads, or leaves them alone. */
  private boolean find(Plan.Reader reader) {
    return switch (reader) {
      case Plan.Scalar scalar -> fills(scalar.column());
      case Plan.Line line -> find(line.body());
      case Plan.Block block -> {
        if (isRecord(block.starts())) {
          yield true;
        }
        for (Plan.Action action : block.actions()) {
          boolean found =
              switch (action) {
                case Plan.ReadField(String name, Plan.Reader field) -> within(name, field);
                case Plan.Compute compute ->
                    copied(new Step.Computed(compute.name(), compute.starts()), compute.shape());
                case Plan.Run(Plan.Reader inline) -> find(inline);
                case Plan.Sections sections -> sections(sections);
                case Plan.Instances instances -> find(instances.body());
                default -> false;
              };
          if (found) {
            yield true;
          }
        }
        yield false;
      }
      case Plan.PatternLine pattern -> isRecord(pattern.starts()) || captured(pattern.parts());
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
      case Plan.Repeat repeat ->
          isArray(repeat.offsets()) || below(new Step.Elements(repeat.offsets()), repeat.element());
      case Plan.Characters characters ->
          isArray(characters.offsets())
              || below(new Step.Elements(characters.offsets()), characters.element());
      case Plan.Conditional conditional ->
          below(new Step.Chosen(conditional.index(), 0), conditional.then())
              || below(new Step.Chosen(conditional.index(), 1), conditional.otherwise());
      case Plan.Choice choice -> {
        if (target instanceof Shape.VariantShape variant && variant.index() == choice.index()) {
          yield true;
        }
        for (int k = 0; k < choice.branches().size(); k++) {
          Plan.Branch branch = choice.branches().get(k);
          steps.addLast(new Step.Chosen(choice.index(), k));
          if ((branch.parts() != null && captured(branch.parts())) || find(branch.block())) {
            yield true;
          }
          steps.removeLast();
        }
        yield false;
      }
      case Plan.KeyedRows keyed -> {
        if (isArray(keyed.offsets())) {
          yield true;
        }
        steps.addLast(new Step.Keyed(keyed.index(), keyed.offsets(), keyed.payload()));
        // The record itself first, whose key is a field of it.
        if (isRecord(keyed.rest().starts())
            || within(keyed.key().name(), keyed.key().reader())
            || find(keyed.rest())) {
          yield true;
        }
        steps.removeLast();
        yield false;
      }
    };
  }

  /** Extends the steps to the target within the captures of a pattern, or leaves them alone. */
  private boolean captured(List<Plan.Part> parts) {
    for (Plan.Part part : parts) {
      if (part instanceof Plan.Capture capture && within(capture.name(), capture.reader())) {
        return true;
      }
    }
    return false;
  }

  /** Returns whether the target is the record whose start column is {@code starts}. */
  private boolean isRecord(int starts) {
    return starts >= 0 && target instanceof Shape.RecordShape record && record.starts() == starts;
  }

  /** Extends the steps to the target within the copy {@code shape}, or leaves them alone. */
  private boolean copied(Shape shape) {
    return switch (shape) {
      case Shape.ScalarShape scalar -> fills(scalar.column());
      // A copy that can be absent is stored at the row of its entry.
      case Shape.IndexedShape indexed -> indexes(indexed.index()) || copied(indexed.element());
      case Shape.ChosenShape chosen -> false;
      case Shape.MissingShape missing -> false;
      case Shape.VariantShape variant -> {
        if (target.equals(variant)) {
          yield true;
        }
        for (int k = 0; k < variant.arms().size(); k++) {
          if (copied(new Step.Chosen(variant.index(), k), variant.arms().get(k).record())) {
            yield true;
          }
        }
        yield false;
      }
      case Shape.RecordShape record -> {
        if (target.equals(record)) {
          yield true;
        }
        for (int k = 0; k < record.names().size(); k++) {
          if (copied(new Step.Field(record.names().get(k)), record.fields().get(k))) {
            yield true;
          }
        }
        yield false;
      }
      case Shape.Rows rows ->
          isArray(rows.offsets())
              || target.equals(rows)
              || copied(new Step.Elements(rows.offsets()), rows.element());
    };
  }

  private boolean copied(Step step, Shape shape) {
    steps.addLast(step);
    if (copied(shape)) {
      return true;
    }
    steps.removeLast();
    return false;
  }

  private boolean sections(Plan.Sections sections) {
    for (Plan.Arm arm : sections.arms()) {
      if (arm.name() != null) {
        steps.addLast(new Step.Field(arm.name()));
      }
      if (arm(arm, sections.depth())) {
        return true;
      }
      if (arm.name() != null) {
        steps.removeLast();
      }
    }
    Plan.Terminator terminator = sections.terminator();
    return terminator != null && find(terminator.line());
  }

  private boolean arm(Plan.Arm arm, int depth) {
    boolean discarded = arm.name() == null;
    return switch (arm.occurrence()) {
      case Plan.Required required ->
          discarded ? below(new Step.Discarded(depth), arm.reader()) : find(arm.reader());
      case Plan.Default fallback -> !discarded && find(arm.reader());
      case Plan.Optional(var condition, int index) ->
          indexes(index)
              || below(
                  discarded ? new Step.Discarded(depth) : new Step.Indexed(index), arm.reader());
      case Plan.Many many ->
          isArray(many.offsets())
              || below(
                  discarded ? new Step.Discarded(depth) : new Step.Elements(many.offsets()),
                  arm.reader());
      case Plan.Keyed keyed -> {
        if (isArray(keyed.offsets())) {
          yield true;
        }
        if (indexes(keyed.index()) || keyed.fallback() != null) {
          steps.addLast(new Step.Elements(keyed.offsets()));
          if (indexes(keyed.index()) || find(arm.reader())) {
            yield true;
          }
          steps.removeLast();
          yield false;
        }
        yield below(
            new Step.Keyed(discarded ? -1 : keyed.index(), keyed.offsets(), arm.payload()),
            arm.reader());
      }
    };
  }

  /** Extends the steps with {@code step} and those to the target, or leaves them alone. */
  private boolean below(Step step, Plan.Reader reader) {
    steps.addLast(step);
    if (find(reader)) {
      return true;
    }
    steps.removeLast();
    return false;
  }

  /** Returns whether the target is the array with {@code offsets}. */
  private boolean isArray(int offsets) {
    return target instanceof Shape.ArrayShape array && array.offsets() == offsets;
  }

  /** Returns whether the target is a value whose row the column {@code index} holds. */
  private boolean indexes(int index) {
    return target instanceof Shape.IndexedShape indexed && indexed.index() == index;
  }

  private boolean within(@Nullable String name, Plan.Reader reader) {
    if (name == null) {
      return find(reader);
    }
    return below(new Step.Field(name), reader);
  }

  private boolean fills(int column) {
    return target instanceof Shape.ScalarShape scalar && scalar.column() == column;
  }
}
