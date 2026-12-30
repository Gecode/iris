package dev.gecode.iris;

import java.io.UncheckedIOException;
import java.lang.annotation.Annotation;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.reflect.AccessibleObject;
import java.lang.reflect.AnnotatedParameterizedType;
import java.lang.reflect.AnnotatedType;
import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.RecordComponent;
import java.lang.reflect.Type;
import java.math.BigInteger;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import org.jspecify.annotations.Nullable;

/**
 * Reads data into records of type {@code R}. {@link Spec#reader} makes one and checks the record's
 * components against the schema of the reader spec, so a read can fail only as {@link
 * Spec#read(byte[])} does, or in a constructor of a record.
 *
 * <p>It reads the only instance of a file, the one that a {@link Selector} selects or, with {@link
 * #readAll(byte[])}, every one, as the spec does. {@link #of} converts data that was read already.
 *
 * <p>A reader is immutable, so threads can share it.
 *
 * @param <R> the record type
 */
public final class RecordReader<R extends Record> {
  /**
   * The most JVM parameter slots of a constructor that a method handle can call, where a {@code
   * long} or {@code double} takes two: a method takes at most 255, a constructor spends one on the
   * object it constructs, and a method handle's invoker one on the handle, as {@link MethodHandle}
   * documents. A record whose components take more, which can only be 254, is constructed through
   * {@link Constructor#newInstance}.
   */
  private static final int MOST_METHOD_HANDLE_SLOTS = 253;

  private final Spec spec;
  private final Class<R> type;
  private final Conversion conversion;

  private RecordReader(Spec spec, Class<R> type, Conversion conversion) {
    this.spec = spec;
    this.type = type;
    this.conversion = conversion;
  }

  /** Makes the Java value of a value whose schema was checked. */
  @FunctionalInterface
  private interface Conversion {
    @Nullable Object convert(Value value);
  }

  /** Calls a canonical constructor with the value of each component. */
  @FunctionalInterface
  private interface Construction {
    Object construct(@Nullable Object[] arguments) throws Throwable;
  }

  /**
   * A Java type to read a value as.
   *
   * @param type the type
   * @param nullable whether an absent value can read as null
   * @param annotated the type with its annotations, or null for the element type of an array
   */
  private record Target(Type type, boolean nullable, @Nullable AnnotatedType annotated) {
    /** {@return the element type of an array or a list, or null for another type} */
    @Nullable Target element() {
      if (type == long[].class) {
        return new Target(long.class, false, null);
      }
      if (type == double[].class) {
        return new Target(double.class, false, null);
      }
      if (annotated instanceof AnnotatedParameterizedType list
          && type instanceof ParameterizedType generic
          && generic.getRawType() == List.class) {
        AnnotatedType element = list.getAnnotatedActualTypeArguments()[0];
        boolean nullable =
            Arrays.stream(element.getAnnotations()).anyMatch(RecordReader::isNullable);
        return new Target(element.getType(), nullable, element);
      }
      return null;
    }
  }

  /**
   * The component that a conversion is for, as messages name it.
   *
   * @param part the component
   * @param path the full path of the field that it reads
   * @param schema the schema of the record that the component's record reads
   * @param names the path from that record
   */
  private record Subject(
      RecordComponent part, String path, Schema.RecordSchema schema, List<String> names) {
    private String describe() {
      return "the component '"
          + part.getName()
          + "' of "
          + part.getDeclaringRecord().getSimpleName();
    }

    IllegalArgumentException missing() {
      return new IllegalArgumentException(
          describe() + " reads the field '" + path + "', which no read of the spec produces");
    }

    /** How the Java type of the field is described. */
    private String readsAs() {
      String type = javaType(schema, names, 0);
      return type.contains("RecordValue") ? type + ", or a record class in its place" : type;
    }

    IllegalArgumentException mismatch() {
      return new IllegalArgumentException(
          describe()
              + " has type "
              + typeName(part.getAnnotatedType())
              + ", but the field '"
              + path
              + "' reads as "
              + readsAs());
    }

    IllegalArgumentException absent() {
      return new IllegalArgumentException(
          describe()
              + " has type "
              + typeName(part.getAnnotatedType())
              + ", but the field '"
              + path
              + "' may be absent, so it reads as "
              + readsAs());
    }
  }

  /** Checks {@code type} against the schema of {@code spec}, as {@link Spec#reader} says. */
  static <R extends Record> RecordReader<R> create(
      Spec spec, Class<R> type, MethodHandles.Lookup lookup) {
    if (!type.isRecord()) {
      throw new IllegalArgumentException(type.getName() + " is not a record class");
    }
    return new RecordReader<>(spec, type, record(type, spec.schema(), "", lookup));
  }

  /** The conversion of records of {@code schema}, at {@code prefix}, into {@code type}. */
  private static Conversion record(
      Class<?> type, Schema.RecordSchema schema, String prefix, MethodHandles.Lookup lookup) {
    RecordComponent[] parts = type.getRecordComponents();
    Annotation[][] parameterAnnotations = canonicalParameterAnnotations(type);
    var components = new Conversion[parts.length];
    for (int k = 0; k < parts.length; k++) {
      RecordComponent part = parts[k];
      FieldPath given = part.getAnnotation(FieldPath.class);
      String path = given == null ? part.getName() : given.value();
      List<String> names = List.of(path.split("\\.", -1));
      boolean nullable =
          !part.getType().isPrimitive() && isAnnotatedNullable(part, parameterAnnotations[k]);
      components[k] =
          conversion(
              new Target(part.getGenericType(), nullable, part.getAnnotatedType()),
              schema,
              0,
              new Subject(part, prefix + path, schema, names),
              lookup);
    }
    Construction constructor = canonicalConstructor(type, lookup);
    return value -> {
      @Nullable Object[] arguments = new Object[components.length];
      for (int k = 0; k < arguments.length; k++) {
        arguments[k] = components[k].convert(value);
      }
      try {
        return constructor.construct(arguments);
      } catch (RuntimeException | Error e) {
        throw e;
      } catch (Throwable e) {
        // A canonical constructor cannot declare a checked exception.
        throw new IllegalStateException(e);
      }
    };
  }

  /**
   * The conversion of a value of {@code schema} into {@code target}, after following the names of
   * the subject's path from the name {@code next}.
   */
  private static Conversion conversion(
      Target target, Schema schema, int next, Subject subject, MethodHandles.Lookup lookup) {
    if (schema instanceof Schema.OptionalSchema(Schema present)) {
      if (!target.nullable()) {
        throw subject.absent();
      }
      Conversion inner = conversion(target, present, next, subject, lookup);
      return value -> value instanceof Value.AbsentValue ? null : inner.convert(value);
    }
    boolean arrived = next == subject.names().size();
    if (arrived && isValueType(target.type(), schema)) {
      return value -> value;
    }
    if (schema instanceof Schema.ArraySchema(Schema elementSchema)) {
      Target element = target.element();
      if (element == null) {
        throw subject.mismatch();
      }
      return elements(
          target.type(), conversion(element, elementSchema, next, subject, lookup), arrived);
    }
    if (arrived) {
      return leaf(target.type(), schema, subject, lookup);
    }
    String name = subject.names().get(next);
    return switch (schema) {
      case Schema.RecordSchema record -> {
        Schema field = record.field(name).orElseThrow(subject::missing);
        Conversion inner = conversion(target, field, next + 1, subject, lookup);
        yield value -> inner.convert(((Value.RecordValue) value).get(name));
      }
      case Schema.VariantSchema variant -> {
        Map<String, Conversion> arms = new HashMap<>();
        for (Schema.ArmSchema arm : variant.arms()) {
          Schema field = arm.record().field(name).orElse(null);
          if (field != null) {
            arms.put(arm.tag(), conversion(target, field, next + 1, subject, lookup));
          }
        }
        if (arms.isEmpty()) {
          throw subject.missing();
        }
        if (arms.size() < variant.arms().size() && !target.nullable()) {
          throw subject.absent();
        }
        yield value -> {
          var chosen = (Value.VariantValue) value;
          Conversion inner = arms.get(chosen.tag());
          return inner == null ? null : inner.convert(chosen.record().get(name));
        };
      }
      default -> throw subject.missing();
    };
  }

  /**
   * The conversion of an array into {@code type}, which is a list or an array of numbers.
   *
   * @param whole whether the elements are the numbers of an array of numbers themselves
   */
  private static Conversion elements(Type type, Conversion element, boolean whole) {
    if (type == long[].class) {
      return value -> {
        var array = (Value.ArrayValue) value;
        if (whole) {
          return array.toLongArray();
        }
        long[] numbers = new long[array.size()];
        for (int k = 0; k < numbers.length; k++) {
          numbers[k] = (long) present(element.convert(array.get(k)));
        }
        return numbers;
      };
    }
    if (type == double[].class) {
      return value -> {
        var array = (Value.ArrayValue) value;
        if (whole) {
          return array.toDoubleArray();
        }
        double[] numbers = new double[array.size()];
        for (int k = 0; k < numbers.length; k++) {
          numbers[k] = (double) present(element.convert(array.get(k)));
        }
        return numbers;
      };
    }
    return value -> {
      var array = (Value.ArrayValue) value;
      List<@Nullable Object> list = new ArrayList<>(array.size());
      for (Value item : array) {
        list.add(element.convert(item));
      }
      return Collections.unmodifiableList(list);
    };
  }

  private static Object present(@Nullable Object value) {
    if (value == null) {
      throw new IllegalStateException("the schema gives a value at each position");
    }
    return value;
  }

  /** The conversion of a value that is no array into {@code type}. */
  private static Conversion leaf(
      Type type, Schema schema, Subject subject, MethodHandles.Lookup lookup) {
    return switch (schema) {
      case Schema.IntSchema ints when type == long.class || type == Long.class ->
          value -> ((Value.IntValue) value).value();
      case Schema.BigIntSchema bigs when type == BigInteger.class ->
          value -> ((Value.BigIntValue) value).value();
      case Schema.FloatSchema floats when type == double.class || type == Double.class ->
          value -> ((Value.FloatValue) value).value();
      case Schema.BoolSchema bools when type == boolean.class || type == Boolean.class ->
          value -> ((Value.BoolValue) value).value();
      case Schema.StringSchema strings when type == String.class ->
          value -> ((Value.StringValue) value).value();
      case Schema.RecordSchema record
          when type instanceof Class<?> javaRecord
              && javaRecord.isRecord()
              && !Value.class.isAssignableFrom(javaRecord) ->
          record(javaRecord, record, subject.path() + ".", lookup);
      default -> throw subject.mismatch();
    };
  }

  /** Whether {@code type} is {@link Value} or the kind of value that {@code schema} describes. */
  private static boolean isValueType(Type type, Schema schema) {
    return type == Value.class || type == valueClass(schema);
  }

  private static Class<? extends Value> valueClass(Schema schema) {
    return switch (schema) {
      case Schema.IntSchema ints -> Value.IntValue.class;
      case Schema.BigIntSchema bigs -> Value.BigIntValue.class;
      case Schema.FloatSchema floats -> Value.FloatValue.class;
      case Schema.BoolSchema bools -> Value.BoolValue.class;
      case Schema.StringSchema strings -> Value.StringValue.class;
      case Schema.ArraySchema array -> Value.ArrayValue.class;
      case Schema.MatrixSchema matrix -> Value.MatrixValue.class;
      case Schema.OptionalSchema optional -> Value.class;
      case Schema.RecordSchema record -> Value.RecordValue.class;
      case Schema.VariantSchema variant -> Value.VariantValue.class;
    };
  }

  /**
   * Names the Java type that the field at {@code names}, from the name {@code next}, reads as, such
   * as {@code List<long[]>}.
   */
  private static String javaType(Schema schema, List<String> names, int next) {
    boolean arrived = next == names.size();
    return switch (schema) {
      case Schema.OptionalSchema(Schema element) -> nullable(javaType(element, names, next));
      case Schema.ArraySchema(Schema element) -> {
        String inner = javaType(element, names, next);
        yield inner.equals("long") || inner.equals("double")
            ? inner + "[]"
            : "List<" + boxed(inner) + ">";
      }
      case Schema.RecordSchema record when !arrived ->
          record
              .field(names.get(next))
              .map(field -> javaType(field, names, next + 1))
              .orElse("nothing");
      case Schema.VariantSchema variant when !arrived -> {
        List<String> types =
            variant.arms().stream()
                .flatMap(arm -> arm.record().field(names.get(next)).stream())
                .map(field -> javaType(field, names, next + 1))
                .toList();
        String type =
            types.stream().distinct().count() == 1 ? types.getFirst() : "Value in some arm";
        yield types.size() < variant.arms().size() ? nullable(type) : type;
      }
      case Schema.IntSchema ints -> "long";
      case Schema.BigIntSchema bigs -> "BigInteger";
      case Schema.FloatSchema floats -> "double";
      case Schema.BoolSchema bools -> "boolean";
      case Schema.StringSchema strings -> "String";
      case Schema.MatrixSchema matrix -> "Value.MatrixValue";
      case Schema.RecordSchema record -> "Value.RecordValue";
      case Schema.VariantSchema variant -> "Value.VariantValue";
    };
  }

  private static String nullable(String type) {
    if (type.startsWith("@Nullable ") || type.contains(" @Nullable []")) {
      return type;
    }
    return type.endsWith("[]")
        ? type.substring(0, type.length() - 2) + " @Nullable []"
        : "@Nullable " + boxed(type);
  }

  private static String boxed(String type) {
    return switch (type) {
      case "long" -> "Long";
      case "double" -> "Double";
      case "boolean" -> "Boolean";
      default -> type;
    };
  }

  /** Names {@code type} with simple names, as messages compare it with {@link #javaType}. */
  private static String typeName(AnnotatedType type) {
    String name;
    if (type instanceof AnnotatedParameterizedType generic
        && generic.getType() instanceof ParameterizedType raw
        && raw.getRawType() instanceof Class<?> rawClass) {
      name =
          rawClass.getSimpleName()
              + Arrays.stream(generic.getAnnotatedActualTypeArguments())
                  .map(RecordReader::typeName)
                  .collect(Collectors.joining(", ", "<", ">"));
    } else if (type.getType() instanceof Class<?> simple) {
      Class<?> outer = simple.getDeclaringClass();
      name = (outer == Value.class ? "Value." : "") + simple.getSimpleName();
    } else {
      name = type.getType().getTypeName();
    }
    return Arrays.stream(type.getAnnotations()).anyMatch(RecordReader::isNullable)
        ? nullable(name)
        : name;
  }

  /**
   * Tests whether {@code part} or its type is annotated {@code Nullable}: JSpecify's annotation, or
   * any other of that simple name that the class file keeps for run time. A declaration annotation
   * that cannot target a record component is propagated to the accessor, the field or the canonical
   * constructor's parameter instead, so those are checked too.
   */
  private static boolean isAnnotatedNullable(
      RecordComponent part, Annotation[] parameterAnnotations) {
    return Arrays.stream(part.getAnnotatedType().getAnnotations())
            .anyMatch(RecordReader::isNullable)
        || Arrays.stream(part.getAnnotations()).anyMatch(RecordReader::isNullable)
        || Arrays.stream(part.getAccessor().getAnnotations()).anyMatch(RecordReader::isNullable)
        || Arrays.stream(field(part).getAnnotations()).anyMatch(RecordReader::isNullable)
        || Arrays.stream(parameterAnnotations).anyMatch(RecordReader::isNullable);
  }

  /** Returns the annotations of each parameter of the canonical constructor of {@code type}. */
  private static Annotation[][] canonicalParameterAnnotations(Class<?> type) {
    try {
      return type.getDeclaredConstructor(componentTypes(type)).getParameterAnnotations();
    } catch (NoSuchMethodException e) {
      throw new IllegalStateException("a record class has a canonical constructor", e);
    }
  }

  private static Class<?>[] componentTypes(Class<?> type) {
    return Arrays.stream(type.getRecordComponents())
        .map(RecordComponent::getType)
        .toArray(Class<?>[]::new);
  }

  /** Returns the private field that holds the value of {@code part}. */
  private static java.lang.reflect.Field field(RecordComponent part) {
    try {
      return part.getDeclaringRecord().getDeclaredField(part.getName());
    } catch (NoSuchFieldException e) {
      throw new IllegalStateException("a record has a field for each component", e);
    }
  }

  private static boolean isNullable(Annotation annotation) {
    return annotation.annotationType().getSimpleName().equals("Nullable");
  }

  /**
   * Returns a call of the canonical constructor of {@code type}: through a method handle, or for a
   * constructor of more slots than a method handle can call, through {@link
   * Constructor#newInstance} as the lookup class calls it.
   */
  private static Construction canonicalConstructor(Class<?> type, MethodHandles.Lookup lookup) {
    Class<?>[] componentTypes = componentTypes(type);
    int slots = 0;
    for (Class<?> componentType : componentTypes) {
      slots += componentType == long.class || componentType == double.class ? 2 : 1;
    }
    try {
      if (slots <= MOST_METHOD_HANDLE_SLOTS) {
        MethodHandle constructor =
            lookup.findConstructor(type, MethodType.methodType(void.class, componentTypes));
        // One adapter that takes the arguments as an array costs less for each record than
        // invokeWithArguments, which makes it anew.
        MethodHandle spread =
            constructor
                .asType(constructor.type().generic())
                .asSpreader(Object[].class, componentTypes.length);
        return arguments -> (Object) spread.invokeExact(arguments);
      }
      // Reflection checks neither that the lookup's module reads the record's, nor the class's
      // access, both of which findConstructor checks.
      lookup.accessClass(type);
      return reflectiveConstructor(type.getDeclaredConstructor(componentTypes), slots, lookup);
    } catch (IllegalAccessException e) {
      throw new IllegalArgumentException(
          "the lookup cannot access the canonical constructor of " + type.getName(), e);
    } catch (NoSuchMethodException e) {
      throw new IllegalStateException("a record class has a canonical constructor", e);
    }
  }

  /**
   * Returns a call of {@code constructor} through {@link Constructor#newInstance}, which checks
   * access against its caller: a method handle that {@code lookup} finds for it has the lookup
   * class as its caller, so the record's module need not open its package here either.
   */
  private static Construction reflectiveConstructor(
      Constructor<?> constructor, int slots, MethodHandles.Lookup lookup)
      throws IllegalAccessException {
    String name = constructor.getDeclaringClass().getName();
    MethodHandle canAccess;
    MethodHandle newInstance;
    try {
      canAccess =
          lookup.findVirtual(
              AccessibleObject.class,
              "canAccess",
              MethodType.methodType(boolean.class, Object.class));
      newInstance =
          lookup
              .findVirtual(
                  Constructor.class,
                  "newInstance",
                  MethodType.methodType(Object.class, Object[].class))
              .bindTo(constructor)
              .asFixedArity();
    } catch (IllegalAccessException e) {
      throw new IllegalArgumentException(
          "the components of "
              + name
              + " take "
              + slots
              + " parameter slots, more than the "
              + MOST_METHOD_HANDLE_SLOTS
              + " that a method handle can pass, so the lookup needs original access, as"
              + " MethodHandles.lookup() has",
          e);
    } catch (NoSuchMethodException e) {
      throw new IllegalStateException("reflection has canAccess and newInstance", e);
    }
    boolean accessible;
    try {
      accessible = (boolean) canAccess.invokeExact((AccessibleObject) constructor, (Object) null);
    } catch (Throwable e) {
      throw new IllegalStateException("canAccess of a constructor does not fail", e);
    }
    if (!accessible) {
      throw new IllegalAccessException(
          lookup.lookupClass().getName() + " cannot access the canonical constructor of " + name);
    }
    return arguments -> {
      try {
        return (Object) newInstance.invokeExact(arguments);
      } catch (InvocationTargetException e) {
        Throwable thrown = e.getCause();
        throw thrown == null ? e : thrown;
      }
    };
  }

  /**
   * Makes the record of data that the reader's spec read, such as an instance of {@link
   * Spec#readAll(byte[])}.
   *
   * @param data the data
   * @return the record
   * @throws IllegalArgumentException if the data has another schema than the spec
   */
  public R of(Data data) {
    if (!data.schema().equals(spec.schema())) {
      throw new IllegalArgumentException("the data has another schema than the reader's spec");
    }
    return construct(data);
  }

  /**
   * Reads an input without an origin or options.
   *
   * @param input the bytes of the input
   * @return the record of the data read
   * @throws IrisException for the first error
   */
  public R read(byte[] input) {
    return construct(spec.read(input));
  }

  /**
   * Reads an input without options.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @return the record of the data read
   * @throws IrisException for the first error
   */
  public R read(byte[] input, String origin) {
    return construct(spec.read(input, origin));
  }

  /**
   * Reads an input.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param options the parameters and the limit of the read
   * @return the record of the data read
   * @throws IrisException for the first error
   * @throws ResourceStopException if the read needs more than the options allow
   */
  public R read(byte[] input, String origin, ReadOptions options) {
    return construct(spec.read(input, origin, options));
  }

  /**
   * Reads an input without an origin or options.
   *
   * @param input the text of the input
   * @return the record of the data read
   * @throws IrisException for the first error
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public R read(String input) {
    return construct(spec.read(input));
  }

  /**
   * Reads an input without options.
   *
   * @param input the text of the input
   * @param origin the name of the input in errors
   * @return the record of the data read
   * @throws IrisException for the first error
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public R read(String input, String origin) {
    return construct(spec.read(input, origin));
  }

  /**
   * Reads a file without options. Its path is the origin of the input.
   *
   * @param input the file
   * @return the record of the data read
   * @throws IrisException for the first error
   * @throws UncheckedIOException if the file cannot be read
   */
  public R read(Path input) {
    return construct(spec.read(input));
  }

  /**
   * Reads a file. Its path is the origin of the input.
   *
   * @param input the file
   * @param options the parameters and the limit of the read
   * @return the record of the data read
   * @throws IrisException for the first error
   * @throws ResourceStopException if the read needs more than the options allow
   * @throws UncheckedIOException if the file cannot be read
   */
  public R read(Path input, ReadOptions options) {
    return construct(spec.read(input, options));
  }

  /**
   * Reads one instance of an input without an origin or options.
   *
   * @param input the bytes of the input
   * @param selector which instance to read
   * @return the record of the instance
   * @throws IrisException for the first error in the file, if the selector fits no instance or
   *     several, or for the first check that the instance fails
   */
  public R read(byte[] input, Selector selector) {
    return construct(spec.read(input, selector));
  }

  /**
   * Reads one instance of an input without options.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param selector which instance to read
   * @return the record of the instance
   * @throws IrisException for the first error in the file, if the selector fits no instance or
   *     several, or for the first check that the instance fails
   */
  public R read(byte[] input, String origin, Selector selector) {
    return construct(spec.read(input, origin, selector));
  }

  /**
   * Reads one instance of an input.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param selector which instance to read
   * @param options the parameters and the limit of the read
   * @return the record of the instance
   * @throws IrisException for the first error in the file, if the selector fits no instance or
   *     several, or for the first check that the instance fails
   * @throws ResourceStopException if the read needs more than the options allow
   */
  public R read(byte[] input, String origin, Selector selector, ReadOptions options) {
    return construct(spec.read(input, origin, selector, options));
  }

  /**
   * Reads one instance of an input without an origin or options.
   *
   * @param input the text of the input
   * @param selector which instance to read
   * @return the record of the instance
   * @throws IrisException for the first error in the file, if the selector fits no instance or
   *     several, or for the first check that the instance fails
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public R read(String input, Selector selector) {
    return construct(spec.read(input, selector));
  }

  /**
   * Reads one instance of an input without options.
   *
   * @param input the text of the input
   * @param origin the name of the input in errors
   * @param selector which instance to read
   * @return the record of the instance
   * @throws IrisException for the first error in the file, if the selector fits no instance or
   *     several, or for the first check that the instance fails
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public R read(String input, String origin, Selector selector) {
    return construct(spec.read(input, origin, selector));
  }

  /**
   * Reads one instance of a file without options. Its path is the origin of the input.
   *
   * @param input the file
   * @param selector which instance to read
   * @return the record of the instance
   * @throws IrisException for the first error in the file, if the selector fits no instance or
   *     several, or for the first check that the instance fails
   * @throws UncheckedIOException if the file cannot be read
   */
  public R read(Path input, Selector selector) {
    return construct(spec.read(input, selector));
  }

  /**
   * Reads one instance of a file. Its path is the origin of the input.
   *
   * @param input the file
   * @param selector which instance to read
   * @param options the parameters and the limit of the read
   * @return the record of the instance
   * @throws IrisException for the first error in the file, if the selector fits no instance or
   *     several, or for the first check that the instance fails
   * @throws ResourceStopException if the read needs more than the options allow
   * @throws UncheckedIOException if the file cannot be read
   */
  public R read(Path input, Selector selector, ReadOptions options) {
    return construct(spec.read(input, selector, options));
  }

  /**
   * Reads every instance of an input without an origin or options.
   *
   * @param input the bytes of the input
   * @return the records of the instances in the order of the file, as an unmodifiable list
   * @throws IrisException for the first error in the file, or else for the first check that an
   *     instance fails
   */
  public List<R> readAll(byte[] input) {
    return constructAll(spec.readAll(input));
  }

  /**
   * Reads every instance of an input without options.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @return the records of the instances in the order of the file, as an unmodifiable list
   * @throws IrisException for the first error in the file, or else for the first check that an
   *     instance fails
   */
  public List<R> readAll(byte[] input, String origin) {
    return constructAll(spec.readAll(input, origin));
  }

  /**
   * Reads every instance of an input.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param options the parameters and the limit of the read
   * @return the records of the instances in the order of the file, as an unmodifiable list
   * @throws IrisException for the first error in the file, or else for the first check that an
   *     instance fails
   * @throws ResourceStopException if the read needs more than the options allow
   */
  public List<R> readAll(byte[] input, String origin, ReadOptions options) {
    return constructAll(spec.readAll(input, origin, options));
  }

  /**
   * Reads every instance of an input without an origin or options.
   *
   * @param input the text of the input
   * @return the records of the instances in the order of the file, as an unmodifiable list
   * @throws IrisException for the first error in the file, or else for the first check that an
   *     instance fails
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public List<R> readAll(String input) {
    return constructAll(spec.readAll(input));
  }

  /**
   * Reads every instance of an input without options.
   *
   * @param input the text of the input
   * @param origin the name of the input in errors
   * @return the records of the instances in the order of the file, as an unmodifiable list
   * @throws IrisException for the first error in the file, or else for the first check that an
   *     instance fails
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public List<R> readAll(String input, String origin) {
    return constructAll(spec.readAll(input, origin));
  }

  /**
   * Reads every instance of a file without options. Its path is the origin of the input.
   *
   * @param input the file
   * @return the records of the instances in the order of the file, as an unmodifiable list
   * @throws IrisException for the first error in the file, or else for the first check that an
   *     instance fails
   * @throws UncheckedIOException if the file cannot be read
   */
  public List<R> readAll(Path input) {
    return constructAll(spec.readAll(input));
  }

  /**
   * Reads every instance of a file. Its path is the origin of the input.
   *
   * @param input the file
   * @param options the parameters and the limit of the read
   * @return the records of the instances in the order of the file, as an unmodifiable list
   * @throws IrisException for the first error in the file, or else for the first check that an
   *     instance fails
   * @throws ResourceStopException if the read needs more than the options allow
   * @throws UncheckedIOException if the file cannot be read
   */
  public List<R> readAll(Path input, ReadOptions options) {
    return constructAll(spec.readAll(input, options));
  }

  private R construct(Data data) {
    return type.cast(present(conversion.convert(data.root())));
  }

  private List<R> constructAll(Instances instances) {
    return instances.asList().stream().map(this::construct).toList();
  }
}
