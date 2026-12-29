package dev.gecode.iris.internal.read;

import java.util.ArrayList;
import java.util.List;

/**
 * The strings or big integers of a read, which its values index. The literals of the reader spec,
 * and then the values of the prefix, come first and are shared by the instances of a file, each of
 * which adds its own after them.
 *
 * @param <T> the type of the values
 */
final class Pool<T> {
  private List<T> shared;
  private List<T> own = new ArrayList<>();

  /** Makes a pool that starts with {@code literals}, which nothing changes. */
  Pool(List<T> literals) {
    this.shared = literals;
  }

  private Pool(List<T> shared, List<T> own) {
    this.shared = shared;
    this.own = own;
  }

  T get(long index) {
    int at = (int) index;
    return at < shared.size() ? shared.get(at) : own.get(at - shared.size());
  }

  /** Adds {@code value} and returns its index. */
  long add(T value) {
    own.add(value);
    return shared.size() + own.size() - 1L;
  }

  /** Returns every value added so far, with the shared ones, as another pool starts with them. */
  List<T> all() {
    share();
    return shared;
  }

  /** Shares every value added so far, as those of the prefix, with the pools taken later. */
  void share() {
    if (!own.isEmpty()) {
      List<T> all = new ArrayList<>(shared.size() + own.size());
      all.addAll(shared);
      all.addAll(own);
      shared = all;
      own = new ArrayList<>();
    }
  }

  /** Returns the pool of a complete record, and goes on with the shared values alone. */
  Pool<T> take() {
    Pool<T> taken = new Pool<>(shared, own);
    own = new ArrayList<>();
    return taken;
  }

  /** Removes the values that are not shared. */
  void clear() {
    own.clear();
  }
}
