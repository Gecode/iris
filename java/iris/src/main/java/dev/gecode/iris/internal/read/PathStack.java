package dev.gecode.iris.internal.read;

import dev.gecode.iris.PathElement;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * The result path of the value being read: field names and array indices. Errors copy it; reading
 * pushes and pops without allocating per element.
 */
final class PathStack {
  private @Nullable String[] names = new String[8];
  private long[] indices = new long[8];
  private int size;

  int size() {
    return size;
  }

  void push(String name) {
    grow();
    names[size++] = name;
  }

  void push(long index) {
    grow();
    names[size] = null;
    indices[size++] = index;
  }

  void pop() {
    size--;
  }

  private void grow() {
    if (size == names.length) {
      names = Arrays.copyOf(names, size * 2);
      indices = Arrays.copyOf(indices, size * 2);
    }
  }

  /** Returns the first {@code length} elements of the path. */
  List<PathElement> prefix(int length) {
    List<PathElement> path = new ArrayList<>(length);
    for (int k = 0; k < length; k++) {
      String name = names[k];
      path.add(name != null ? new PathElement.Name(name) : new PathElement.Index(indices[k]));
    }
    return path;
  }

  /** Returns the whole path. */
  List<PathElement> toList() {
    return prefix(size);
  }
}
