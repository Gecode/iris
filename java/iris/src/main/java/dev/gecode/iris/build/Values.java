package dev.gecode.iris.build;

import dev.gecode.iris.Data;
import dev.gecode.iris.Value;
import java.util.Iterator;
import java.util.List;
import java.util.stream.IntStream;
import org.jspecify.annotations.Nullable;

/**
 * The values of a handle that leaves its type or its number of arrays open, one array at a time.
 *
 * <p>{@link Data#get} returns it for the handles of {@link Iris#dynamic} and of factories such as
 * {@link Iris#intN}. It is one of three things: nothing, where the field is absent; an array, whose
 * elements {@link #get} returns; or one {@link #value}.
 */
public final class Values implements Iterable<Values> {
  private final Views.@Nullable Position position;
  private final List<String> path;

  Values(Views.@Nullable Position position, List<String> path) {
    this.position = position;
    this.path = path;
  }

  /** {@return whether something was read here} */
  public boolean isPresent() {
    return position != null;
  }

  /** {@return whether this is an array} */
  public boolean isArray() {
    return position != null && position.value() instanceof Value.ArrayValue;
  }

  /**
   * {@return the number of elements}
   *
   * @throws IllegalStateException if this is no array
   */
  public int size() {
    return array().size();
  }

  /**
   * {@return an element}
   *
   * @param index its index, from 0
   * @throws IllegalStateException if this is no array
   * @throws IndexOutOfBoundsException if it has no such element
   */
  public Values get(int index) {
    Value element = array().get(index);
    return new Values(Views.walk(element, path, present().next()), path);
  }

  /**
   * {@return the value}
   *
   * <p>It can be an {@link Value.ArrayValue} only if the path ends at an array, whose elements
   * {@link #get} gives as well.
   *
   * @throws IllegalStateException if nothing was read here, or if this is an array of which the
   *     path names a field of each element
   */
  public Value value() {
    if (present().next() != path.size()) {
      throw new IllegalStateException(
          "'" + String.join(".", path) + "' has a value for each element of an array here");
    }
    return present().value();
  }

  /**
   * Iterates over the elements.
   *
   * @throws IllegalStateException if this is no array
   */
  @Override
  public Iterator<Values> iterator() {
    return IntStream.range(0, size()).mapToObj(this::get).iterator();
  }

  private Views.Position present() {
    if (position == null) {
      throw new IllegalStateException("'" + String.join(".", path) + "' is absent here");
    }
    return position;
  }

  private Value.ArrayValue array() {
    if (present().value() instanceof Value.ArrayValue array) {
      return array;
    }
    throw new IllegalStateException("'" + String.join(".", path) + "' is no array here");
  }

  /** {@return the values as JSON, with null for an absent one} */
  @Override
  public String toString() {
    if (position == null) {
      return "null";
    }
    if (position.next() == path.size()) {
      return position.value().toString();
    }
    StringBuilder out = new StringBuilder("[");
    for (Values element : this) {
      out.append(out.length() == 1 ? "" : ",").append(element);
    }
    return out.append(']').toString();
  }
}
