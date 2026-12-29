package dev.gecode.iris.internal.read;

import dev.gecode.iris.ResourceStopException;
import java.util.Arrays;

/**
 * A growable column of longs. It grows by half its size when full, so appending is amortized
 * constant time, and it is never sized from a count in the input.
 */
final class Column {
  /** The most entries a column holds, a little below the largest Java array. */
  private static final int MOST = Integer.MAX_VALUE - 8;

  private long[] values = new long[4];
  private int size;

  void add(long value) {
    if (size == values.length) {
      if (size == MOST) {
        throw new ResourceStopException("a column of the result is full");
      }
      values = Arrays.copyOf(values, (int) Math.min(MOST, size + (long) (size >> 1) + 1));
    }
    values[size++] = value;
  }

  /** Sets entry {@code index}, which is at most the size, appending it if it is the size. */
  void put(int index, long value) {
    if (index == size) {
      add(value);
    } else if (index < size) {
      values[index] = value;
    } else {
      throw new IllegalStateException("entry " + index + " of a column of " + size);
    }
  }

  /** Removes every entry. */
  void clear() {
    size = 0;
  }

  long get(int index) {
    return values[index];
  }

  int size() {
    return size;
  }
}
