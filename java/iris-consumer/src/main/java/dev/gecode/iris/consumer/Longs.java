package dev.gecode.iris.consumer;

import dev.gecode.iris.Value;
import java.util.ArrayList;
import java.util.List;

/** Copies ints of read data into lists. */
final class Longs {
  private Longs() {}

  static List<Long> of(Value.ArrayValue array) {
    List<Long> values = new ArrayList<>();
    for (long value : array.toLongArray()) {
      values.add(value);
    }
    return values;
  }

  static List<List<Long>> lists(Value.ArrayValue arrays) {
    List<List<Long>> lists = new ArrayList<>();
    for (int k = 0; k < arrays.size(); k++) {
      lists.add(of(arrays.getArray(k)));
    }
    return lists;
  }

  static List<List<Long>> rows(Value.MatrixValue matrix) {
    List<List<Long>> rows = new ArrayList<>();
    for (Value.ArrayValue row : matrix) {
      rows.add(of(row));
    }
    return rows;
  }
}
