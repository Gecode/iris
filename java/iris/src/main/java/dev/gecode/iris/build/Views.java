package dev.gecode.iris.build;

import dev.gecode.iris.Data;
import dev.gecode.iris.Value;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/** The values of a handle in the data of a read, with the types that its factory promises. */
final class Views {
  private Views() {}

  /**
   * A place on a path: an array, whose elements go on at name {@code next}, or the value at the end
   * of the path.
   */
  record Position(Value value, int next) {}

  /**
   * Returns the values of {@code handle}.
   *
   * @throws IllegalArgumentException if the data has no such field, or one of another type
   */
  static @Nullable Object read(Handle handle, Data data) {
    Fit.Misfit misfit = Fit.check(handle, data.schema(), List.of());
    if (misfit != null) {
      throw new IllegalArgumentException(misfit.reason());
    }
    List<String> path = handle.path();
    if (handle.open()) {
      return new PathValues(walk(data.root(), path, 0), path);
    }
    int depth = Objects.requireNonNull(handle.depth());
    if (Fit.direct(data.schema(), path)) {
      // One projection, which copies the values of an array at once.
      Value projected = data.root().project(path.toArray(String[]::new));
      return view(walk(projected, path, path.size()), handle, depth);
    }
    return view(walk(data.root(), path, 0), handle, depth);
  }

  /** Follows {@code path} from {@code start} to the next array or to its end, or to nothing. */
  static @Nullable Position walk(Value start, List<String> path, int from) {
    Value value = start;
    int next = from;
    while (true) {
      if (value instanceof Value.AbsentValue) {
        return null;
      }
      if (value instanceof Value.ArrayValue || next == path.size()) {
        return new Position(value, next);
      }
      Value.RecordValue record =
          switch (value) {
            case Value.RecordValue found -> found;
            case Value.VariantValue variant -> variant.record();
            default -> null;
          };
      String name = path.get(next);
      if (record == null || !record.names().contains(name)) {
        // Another arm of a variant has it.
        return null;
      }
      value = record.get(name);
      next++;
    }
  }

  /** The values at {@code position}, or null if there are none. */
  private static @Nullable Object view(@Nullable Position position, Handle handle, int depth) {
    if (position == null) {
      return null;
    }
    if (!(position.value instanceof Value.ArrayValue array)) {
      return plain(position.value);
    }
    List<String> path = handle.path();
    if (handle.presence() != Handle.Presence.ANYWHERE && depth == 1) {
      boolean last = position.next == path.size();
      if (handle.type() == HandleType.INT) {
        return last ? array.toLongArray() : ints(array, position.next, path);
      }
      if (handle.type() == HandleType.FLOAT) {
        return last ? array.toDoubleArray() : floats(array, position.next, path);
      }
    }
    List<@Nullable Object> elements = new ArrayList<>(array.size());
    for (Value element : array) {
      elements.add(view(walk(element, path, position.next), handle, depth - 1));
    }
    return Collections.unmodifiableList(elements);
  }

  /** The integers at a path through the variants of {@code array}, all of which have it. */
  private static long[] ints(Value.ArrayValue array, int next, List<String> path) {
    long[] values = new long[array.size()];
    for (int k = 0; k < values.length; k++) {
      values[k] = ((Value.IntValue) required(walk(array.get(k), path, next))).value();
    }
    return values;
  }

  private static double[] floats(Value.ArrayValue array, int next, List<String> path) {
    double[] values = new double[array.size()];
    for (int k = 0; k < values.length; k++) {
      values[k] = ((Value.FloatValue) required(walk(array.get(k), path, next))).value();
    }
    return values;
  }

  private static Value required(@Nullable Position position) {
    if (position == null) {
      throw new IllegalStateException("the schema gives a value at each position");
    }
    return position.value;
  }

  /** A value that is no array, as Java has it. */
  static Object plain(Value value) {
    return switch (value) {
      case Value.IntValue(long number) -> number;
      case Value.BigIntValue(BigInteger number) -> number;
      case Value.FloatValue(double number) -> number;
      case Value.BoolValue(boolean bool) -> bool;
      case Value.StringValue(String text) -> text;
      default -> value;
    };
  }
}
