package dev.gecode.iris;

import dev.gecode.iris.internal.prepare.Shape;
import dev.gecode.iris.internal.read.Storage;
import java.util.ArrayDeque;
import java.util.Deque;
import java.util.List;

/**
 * Finds the result path of a stored int, which only a failed conversion needs: it walks the result
 * from its root record until it reaches the int's column and row, so views need not keep paths.
 */
final class Locator {
  private final Storage storage;
  private final int column;
  private final int row;
  private final Deque<PathElement> path = new ArrayDeque<>();

  private Locator(Storage storage, int column, int row) {
    this.storage = storage;
    this.column = column;
    this.row = row;
  }

  /** Returns the path of the value at {@code row} of {@code column}. */
  static List<PathElement> path(Storage storage, int column, int row) {
    Locator locator = new Locator(storage, column, row);
    if (!locator.within(storage.root(), 0)) {
      throw new IllegalStateException("not in the result: column " + column + ", row " + row);
    }
    return List.copyOf(locator.path);
  }

  /** Returns whether the value of {@code shape} at {@code at} holds the int, and adds its path. */
  private boolean within(Shape shape, int at) {
    return switch (shape) {
      case Shape.ScalarShape scalar -> scalar.column() == column && at == row;
      case Shape.IndexedShape indexed -> {
        long element = storage.value(indexed.index(), at);
        yield element >= 0 && within(indexed.element(), (int) element);
      }
      case Shape.ChosenShape chosen -> {
        long entry = storage.value(chosen.index(), at);
        yield within(chosen.arms().get(Shape.ChosenShape.arm(entry)), (int) entry);
      }
      case Shape.VariantShape variant -> {
        long entry = storage.value(variant.index(), at);
        yield within(variant.arms().get(Shape.ChosenShape.arm(entry)).record(), (int) entry);
      }
      case Shape.RecordShape record -> {
        for (int k = 0; k < record.names().size(); k++) {
          if (within(record.fields().get(k), at)) {
            path.addFirst(new PathElement.Name(record.names().get(k)));
            yield true;
          }
        }
        yield false;
      }
      case Shape.Rows rows -> {
        int start = storage.offset(rows.offsets(), at);
        int end = storage.offset(rows.offsets(), at + 1);
        for (int element = start; element < end; element++) {
          if (within(rows.element(), element)) {
            path.addFirst(new PathElement.Index(element - start));
            yield true;
          }
        }
        yield false;
      }
      case Shape.MissingShape missing -> false;
    };
  }
}
