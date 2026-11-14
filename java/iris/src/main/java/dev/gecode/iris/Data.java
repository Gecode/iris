package dev.gecode.iris;

import dev.gecode.iris.internal.read.CanonicalJson;
import dev.gecode.iris.internal.read.Dzn;
import dev.gecode.iris.internal.read.Stored;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.SequencedMap;
import org.jspecify.annotations.Nullable;

/** The entries that a read or a catalog produced, in definition order (§3.1). */
public final class Data {
  private final SequencedMap<String, Stored> stored;
  private final List<Entry> entries;
  private final Map<String, Value> values;

  Data(SequencedMap<String, Stored> stored) {
    this.stored = stored;
    List<Entry> list = new ArrayList<>(stored.size());
    Map<String, Value> byName = new HashMap<>();
    stored.forEach((name, value) -> {
      Value wrapped = Value.ArrayValue.of(value);
      list.add(new Entry(name, wrapped));
      byName.put(name, wrapped);
    });
    this.entries = Collections.unmodifiableList(list);
    this.values = byName;
  }

  /**
   * An entry.
   *
   * @param name the name
   * @param value the value
   */
  public record Entry(String name, Value value) {}

  /** {@return the entries, in definition order} */
  public List<Entry> entries() {
    return entries;
  }

  /**
   * Finds an entry.
   *
   * @param name the name of the entry
   * @return its value, or null if there is none
   */
  public @Nullable Value find(String name) {
    return values.get(name);
  }

  /**
   * Gets an entry.
   *
   * @param name the name of the entry
   * @return its value
   * @throws IllegalStateException if there is no such entry
   */
  public Value get(String name) {
    Value value = values.get(name);
    if (value == null) {
      throw new IllegalStateException("no value named '" + name + "'");
    }
    return value;
  }

  /**
   * Gets an entry through its handle, as the Java type that the handle promises: {@code long} for
   * an {@code IntField<Long>}, {@code List<long[]>} for an {@code IntField<List<long[]>>}, and null
   * for an absent entry of an optional handle.
   *
   * @param <V> the type of the entry's value
   * @param field the handle of the entry
   * @return its value
   * @throws IllegalStateException if the entry is missing, or has another type or depth than the
   *     handle promises
   */
  public <V extends @Nullable Object> V get(Field<V> field) {
    return field.readFrom(this);
  }

  /** {@return the canonical data document (§3.3), with its final newline} */
  public String toJson() {
    return CanonicalJson.data(stored);
  }

  /**
   * Returns the dzn document (appendix B), which is empty for data without entries.
   *
   * <p>Read data has only Iris names, which appendix B.2 spells. The renderer quotes any other name
   * that MiniZinc can quote (nonempty, without an apostrophe, line feed, carriage return, or NUL).
   *
   * @return the dzn document
   * @throws IllegalArgumentException if an entry name cannot be quoted
   */
  public String toDzn() {
    return Dzn.data(stored);
  }
}
