package dev.gecode.iris.build;

import dev.gecode.iris.Value;
import dev.gecode.iris.Values;
import java.util.Iterator;
import java.util.List;
import java.util.stream.IntStream;
import org.jspecify.annotations.Nullable;

/** The values at the end of a path, or on the way to it. */
final class PathValues implements Values {
  private final Views.@Nullable Position position;
  private final List<String> path;

  PathValues(Views.@Nullable Position position, List<String> path) {
    this.position = position;
    this.path = path;
  }

  @Override
  public boolean isPresent() {
    return position != null;
  }

  @Override
  public boolean isArray() {
    return position != null && position.value() instanceof Value.ArrayValue;
  }

  @Override
  public int size() {
    return array().size();
  }

  @Override
  public Values get(int index) {
    Value element = array().get(index);
    return new PathValues(Views.walk(element, path, present().next()), path);
  }

  @Override
  public Value value() {
    if (present().next() != path.size()) {
      throw new IllegalStateException(
          "'" + String.join(".", path) + "' has a value for each element of an array here");
    }
    return present().value();
  }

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
