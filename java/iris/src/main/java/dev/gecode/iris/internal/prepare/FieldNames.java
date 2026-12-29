package dev.gecode.iris.internal.prepare;

import java.util.AbstractList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.RandomAccess;
import org.jspecify.annotations.Nullable;

/** The field names of a record in order, which finds the place of a name without a scan. */
public final class FieldNames extends AbstractList<String> implements RandomAccess {
  /** The most names that a scan finds as fast as a map does. */
  private static final int FEW = 8;

  private final List<String> names;

  /** The place of each name, or null for a few names. */
  private final @Nullable Map<String, Integer> places;

  private FieldNames(List<String> names) {
    this.names = List.copyOf(names);
    if (names.size() <= FEW) {
      this.places = null;
      return;
    }
    Map<String, Integer> all = HashMap.newHashMap(names.size());
    for (int k = 0; k < names.size(); k++) {
      all.putIfAbsent(names.get(k), k);
    }
    this.places = all;
  }

  /** Returns {@code names}, copied unless it is such a list already. */
  static FieldNames of(List<String> names) {
    return names instanceof FieldNames known ? known : new FieldNames(names);
  }

  @Override
  public String get(int index) {
    return names.get(index);
  }

  @Override
  public int size() {
    return names.size();
  }

  @Override
  public int indexOf(@Nullable Object name) {
    if (name == null) {
      return -1;
    }
    return places == null ? names.indexOf(name) : places.getOrDefault(name, -1);
  }

  @Override
  public boolean contains(@Nullable Object name) {
    return indexOf(name) >= 0;
  }
}
