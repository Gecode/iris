package dev.gecode.iris.roundtrip;

import dev.gecode.iris.Data;
import dev.gecode.iris.Field;
import dev.gecode.iris.Value;
import dev.gecode.iris.Values;
import dev.gecode.iris.build.DynField;
import java.lang.reflect.AnnotatedParameterizedType;
import java.lang.reflect.AnnotatedType;
import java.lang.reflect.Modifier;
import java.lang.reflect.RecordComponent;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.stream.IntStream;
import org.jspecify.annotations.Nullable;

/**
 * Compares what the handles of a class, or a record that a reader gives, have of data with what
 * untyped access gives. The round trip and the tests of {@code java/iris-views} use it.
 */
public final class Handles {
  private Handles() {}

  /**
   * The handles in the static fields of {@code type} that are not private, in order.
   *
   * @param type a class with handles
   * @return its handles
   */
  public static List<Handle> of(Class<?> type) {
    List<Handle> handles = new ArrayList<>();
    for (var field : type.getDeclaredFields()) {
      if (Modifier.isPrivate(field.getModifiers())) {
        continue;
      }
      field.setAccessible(true);
      try {
        if (field.get(null) instanceof Field<?> handle) {
          handles.add(new Handle(field.getName(), new JavaType(field.getAnnotatedType()), handle));
        }
      } catch (IllegalAccessException e) {
        throw new IllegalStateException(e);
      }
    }
    return handles;
  }

  /**
   * The type that a property declares for a handle. Its text is that of the values, so that a
   * builder's {@code IntField<Long>} and a view's {@code Field<Long>} are equal.
   */
  public interface HandleType {
    /**
     * Throws unless a value has the type that the handle declares for it.
     *
     * @param value what {@code data.get} gives
     */
    void check(@Nullable Object value);
  }

  /** The type of a Java field. */
  private record JavaType(AnnotatedType type) implements HandleType {
    @Override
    public void check(@Nullable Object value) {
      if (type instanceof AnnotatedParameterizedType declared) {
        conforms(declared.getAnnotatedActualTypeArguments()[0], value);
      }
    }

    @Override
    public String toString() {
      if (type instanceof AnnotatedParameterizedType declared) {
        return declared.getAnnotatedActualTypeArguments()[0].toString();
      }
      return type.getType() == DynField.class ? Values.class.getName() : type.toString();
    }
  }

  /**
   * A handle in a field of a generated class.
   *
   * @param name the name of the Java field
   * @param type the type that the field declares
   * @param field the handle
   */
  public record Handle(String name, HandleType type, Field<?> field) {
    /**
     * How the handle and untyped access differ on {@code data}, or null. The value must also have
     * the declared type, with null only where that is nullable.
     *
     * @param data what a read gave
     * @return the difference, or null
     */
    public @Nullable String difference(Data data) {
      try {
        Object value = data.get(field);
        type.check(value);
        String typed = typed(value);
        String untyped = untyped(data.root(), List.of(field.path().split("\\.")), false);
        return typed.equals(untyped) ? null : typed + " is not " + untyped;
      } catch (RuntimeException e) {
        return e.toString();
      }
    }

    @Override
    public String toString() {
      return type + " " + name + " = " + field;
    }
  }

  /**
   * How a record that a {@code RecordReader} gives and untyped access differ, or null.
   *
   * @param data what a read gave
   * @param record what a record reader gives of the same input
   * @return the difference, or null
   */
  public static @Nullable String difference(Data data, Record record) {
    return difference("", data.root(), record);
  }

  /** How the component {@code actual} at {@code path} differs from {@code value}, or null. */
  private static @Nullable String difference(String path, Value value, @Nullable Object actual) {
    List<Value> expected = new ArrayList<>();
    List<@Nullable Object> parts = new ArrayList<>();
    List<String> names = new ArrayList<>();
    if (value instanceof Value.RecordValue parent && actual instanceof Record record) {
      for (String name : parent.names()) {
        names.add("." + name);
        expected.add(parent.get(name));
      }
      for (RecordComponent component : record.getClass().getRecordComponents()) {
        try {
          component.getAccessor().setAccessible(true);
          parts.add(component.getAccessor().invoke(record));
        } catch (ReflectiveOperationException e) {
          return path + ": " + e;
        }
      }
    } else if (value instanceof Value.ArrayValue array && actual instanceof List<?> list) {
      array.forEach(expected::add);
      parts.addAll(list);
      IntStream.range(0, expected.size()).forEach(index -> names.add("[" + index + "]"));
    } else {
      String typed = typed(actual);
      String untyped = untyped(value, List.of(), false);
      return typed.equals(untyped) ? null : path + ": " + typed + " is not " + untyped;
    }
    if (parts.size() != expected.size()) {
      return path + ": " + parts.size() + " parts in place of " + expected.size();
    }
    for (int index = 0; index < parts.size(); index++) {
      String found = difference(path + names.get(index), expected.get(index), parts.get(index));
      if (found != null) {
        return found;
      }
    }
    return null;
  }

  /** Throws unless {@code value} has the type {@code type}. */
  private static void conforms(AnnotatedType type, @Nullable Object value) {
    if (value == null) {
      if (!type.isAnnotationPresent(Nullable.class)) {
        throw new IllegalStateException("null is no " + type);
      }
      return;
    }
    if (type instanceof AnnotatedParameterizedType list) {
      for (Object element : (List<?>) value) {
        conforms(list.getAnnotatedActualTypeArguments()[0], element);
      }
    } else if (!((Class<?>) type.getType()).isInstance(value)) {
      throw new IllegalStateException(value.getClass() + " is no " + type);
    }
  }

  /** The text of a value that a handle gives. */
  private static String typed(@Nullable Object value) {
    return switch (value) {
      case null -> "absent";
      case long[] ints -> Arrays.toString(ints);
      case double[] floats -> Arrays.toString(floats);
      case BigInteger[] ints -> Arrays.toString(ints);
      case List<?> list -> list.stream().map(Handles::typed).toList().toString();
      case Values values when !values.isPresent() -> "absent";
      case Values values when values.isArray() -> {
        List<String> elements = new ArrayList<>();
        values.forEach(element -> elements.add(typed(element)));
        yield elements.toString();
      }
      case Values values -> typed(values.value());
      case Value leaf -> untyped(leaf, List.of(), false);
      default -> value.toString();
    };
  }

  /**
   * The text of the values at {@code path} below {@code value}, each array on the way a list. A
   * field that the selected arm of a choice lacks is absent, and so is one below a value that is no
   * record there.
   */
  private static String untyped(Value value, List<String> path, boolean inArm) {
    return switch (value) {
      case Value.AbsentValue _ -> "absent";
      case Value.ArrayValue array -> {
        List<String> elements = new ArrayList<>();
        array.forEach(element -> elements.add(untyped(element, path, inArm)));
        yield elements.toString();
      }
      case Value.VariantValue variant when path.isEmpty() ->
          variant.tag() + untyped(variant.record(), path, false);
      case Value.VariantValue variant -> untyped(variant.record(), path, true);
      case Value.RecordValue _ when path.isEmpty() -> value.toString();
      case Value.RecordValue parent -> {
        String name = path.getFirst();
        if (!parent.names().contains(name)) {
          if (inArm) {
            yield "absent";
          }
          throw new IllegalStateException("no field " + name);
        }
        yield untyped(parent.get(name), path.subList(1, path.size()), inArm);
      }
      case Value _ when !path.isEmpty() -> {
        if (inArm) {
          yield "absent";
        }
        throw new IllegalStateException("no record above " + path);
      }
      case Value.IntValue leaf -> Long.toString(leaf.value());
      case Value.FloatValue leaf -> Double.toString(leaf.value());
      case Value.BoolValue leaf -> Boolean.toString(leaf.value());
      case Value.StringValue leaf -> leaf.value();
      case Value.BigIntValue leaf -> leaf.value().toString();
      case Value.MatrixValue matrix -> matrix.rows() + "x" + matrix.columns() + matrix;
    };
  }
}
