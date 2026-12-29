package dev.gecode.iris.internal.prepare;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * Facts in the order in which they were established, which finds the first one with a key without a
 * scan.
 *
 * <p>A list can start with the facts that another one has now. It sees none that the other gets
 * later, and shares the rest instead of copying them.
 */
final class FactList {
  /** The list whose first {@link #shared} facts come before those of this list, or null. */
  private final @Nullable FactList base;

  private final int shared;

  /** The facts of this list alone. */
  private final List<Facts.Path> facts = new ArrayList<>();

  /** The place in {@link #facts} of the first fact with each key. */
  private final Map<Facts.Path, Integer> first = new HashMap<>();

  /** An empty list. */
  FactList() {
    this.base = null;
    this.shared = 0;
  }

  /** A list that starts with the facts that {@code base} has now. */
  FactList(FactList base) {
    // An unchanged list only stands for the one it starts with.
    this.base = base.facts.isEmpty() ? base.base : base;
    this.shared = base.size();
  }

  int size() {
    return shared + facts.size();
  }

  void add(Facts.Path fact) {
    first.putIfAbsent(fact.key(), facts.size());
    facts.add(fact);
  }

  /** Forgets the facts after the first {@code kept}, which are all of this list alone. */
  void truncate(int kept) {
    while (size() > kept) {
      Facts.Path last = facts.removeLast();
      first.remove(last.key(), facts.size());
    }
  }

  /** Returns the first fact that has one of {@code keys}, or null. */
  Facts.@Nullable Path first(List<Facts.Path> keys) {
    return first(keys, size());
  }

  private Facts.@Nullable Path first(List<Facts.Path> keys, int visible) {
    if (base != null) {
      Facts.Path earlier = base.first(keys, Math.min(shared, visible));
      if (earlier != null) {
        return earlier;
      }
    }
    int found = visible - shared;
    for (Facts.Path key : keys) {
      found = Math.min(found, first.getOrDefault(key, found));
    }
    return found < visible - shared ? facts.get(found) : null;
  }
}
