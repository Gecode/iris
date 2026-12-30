package dev.gecode.iris.internal.prepare;

import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * Facts in the order in which they were established, which finds the first one with a key, and of
 * the bounds with a key the tightest one, without a scan.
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

  /** The place in {@link #facts} of the first fact with each key but that of a bound. */
  private final Map<Facts.Path, Integer> first = new HashMap<>();

  /** The places of the bounds with each key that are tighter than all before them. */
  private final Map<Facts.Path, List<Integer>> bounds = new HashMap<>();

  /**
   * The names of the fields that a fact has given a value, by the path of their record or variant.
   * One can stay after its fact is forgotten.
   */
  private final Map<Facts.Path, Set<String>> fields = new HashMap<>();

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
    if (fact.bound() == null) {
      first.putIfAbsent(fact.key(), facts.size());
      if (!fact.steps().isEmpty()
          && fact.steps().getLast() instanceof Facts.Step.Member(String name)) {
        fields.computeIfAbsent(fact.value(), path -> new LinkedHashSet<>()).add(name);
      }
    } else {
      List<Integer> tightest = bounds.computeIfAbsent(fact.key(), key -> new ArrayList<>());
      if (tightest.isEmpty() || fact.tighter(facts.get(tightest.getLast()))) {
        tightest.add(facts.size());
      }
    }
    facts.add(fact);
  }

  /** Adds the facts of {@code later}, but those that it shares, after these. */
  void addAll(FactList later) {
    later.facts.forEach(this::add);
  }

  /** Forgets the facts after the first {@code kept}, which are all of this list alone. */
  void truncate(int kept) {
    while (size() > kept) {
      Facts.Path last = facts.removeLast();
      List<Integer> tightest = last.bound() == null ? null : bounds.get(last.key());
      if (tightest == null) {
        first.remove(last.key(), facts.size());
      } else if (!tightest.isEmpty() && tightest.getLast() == facts.size()) {
        tightest.removeLast();
      }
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

  /**
   * Returns the names of the fields of the value at {@code path} that a fact can speak of: all that
   * one does, and perhaps some of facts that this list has forgotten or never had.
   */
  Set<String> fields(Facts.Path path) {
    Set<String> found = new LinkedHashSet<>();
    for (FactList list = this; list != null; list = list.base) {
      found.addAll(list.fields.getOrDefault(path, Set.of()));
    }
    return found;
  }

  /** Returns the tightest bound that has {@code key}, or null. */
  Facts.@Nullable Path bound(Facts.Path key) {
    return bound(key, size());
  }

  private Facts.@Nullable Path bound(Facts.Path key, int visible) {
    Facts.Path earlier = base == null ? null : base.bound(key, Math.min(shared, visible));
    List<Integer> tightest = bounds.getOrDefault(key, List.of());
    int found = Collections.binarySearch(tightest, visible - shared);
    int before = found < 0 ? -found - 1 : found;
    return Facts.Path.tightest(earlier, before == 0 ? null : facts.get(tightest.get(before - 1)));
  }
}
