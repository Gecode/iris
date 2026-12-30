package dev.gecode.iris.processor;

import dev.gecode.iris.Schema;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * The handle of one field of a successful read, named and typed as {@code iris gen --lang java}
 * names and types it.
 *
 * <p>This ports the handles of {@code rust/iris-gen/src/view.rs} and their Java types in {@code
 * rust/iris-gen/src/java.rs}; the tests of {@code java/iris-views} compare the two.
 *
 * @param identifier the Java identifier
 * @param path the field names from the root, joined with {@code .}
 * @param type the type, such as {@code IntField<List<long[]>>}
 * @param factory the factory, such as {@code int2}
 * @param arguments the factory's arguments
 * @param whole whether the field can be absent as a whole, so that the call of the factory is the
 *     argument of {@code optional}
 */
record Handle(
    String identifier,
    String path,
    String type,
    String factory,
    List<String> arguments,
    boolean whole) {
  /** The deepest handle with a depth; deeper ones are dynamic. */
  private static final int DEEPEST_STATIC = 8;

  /** The deepest handle whose values are lists and arrays; deeper ones read {@code Values}. */
  private static final int DEEPEST_PLAIN = 3;

  /** What a handle's values are. */
  private enum Kind {
    INT("int", "IntField", "java.lang.", "Long", "long[]"),
    BIGINT("bigint", "BigIntField", "", "BigInteger", null),
    FLOAT("float", "FloatField", "java.lang.", "Double", "double[]"),
    BOOL("bool", "BoolField", "java.lang.", "Boolean", null),
    STRING("string", "StringField", "java.lang.", "String", null),
    RECORD("record", "RecordField", "Value.", "RecordValue", null),
    VARIANT("variant", "RecordField", "Value.", "VariantValue", null),
    INT_MATRIX("intMatrix", "IntMatrixField", "Value.", "MatrixValue", null),
    FLOAT_MATRIX("floatMatrix", "FloatMatrixField", "Value.", "MatrixValue", null),
    BIGINT_MATRIX("bigintMatrix", "BigIntMatrixField", "Value.", "MatrixValue", null);

    /** What a factory's name starts with. */
    final String prefix;

    /** The class of the handles. */
    final String field;

    /** The package or enclosing class of the type of one value. */
    final String scope;

    /** The type of one value. */
    final String element;

    /** The array of required values, or null if their list is a {@code List}. */
    final @Nullable String array;

    Kind(String prefix, String field, String scope, String element, @Nullable String array) {
      this.prefix = prefix;
      this.field = field;
      this.scope = scope;
      this.element = element;
      this.array = array;
    }

    static Kind of(Schema leaf) {
      return switch (leaf) {
        case Schema.IntSchema ints -> INT;
        case Schema.BigIntSchema bigs -> BIGINT;
        case Schema.FloatSchema floats -> FLOAT;
        case Schema.BoolSchema bools -> BOOL;
        case Schema.StringSchema strings -> STRING;
        case Schema.RecordSchema record -> RECORD;
        case Schema.VariantSchema variant -> VARIANT;
        case Schema.MatrixSchema(Schema.FloatSchema cell) -> FLOAT_MATRIX;
        case Schema.MatrixSchema(Schema.BigIntSchema cell) -> BIGINT_MATRIX;
        case Schema.MatrixSchema matrix -> INT_MATRIX;
        case Schema.ArraySchema array -> throw new IllegalArgumentException("an array is no leaf");
        case Schema.OptionalSchema optional ->
            throw new IllegalArgumentException("an optional value is no leaf");
      };
    }

    boolean hasFields() {
      return this == RECORD || this == VARIANT;
    }
  }

  /** The fields of one name in the records that one path reaches. */
  private static final class Member {
    /** The field's schemas, one for each record that has it. */
    final List<Schema> schemas = new ArrayList<>();
  }

  /**
   * What the schemas of one member agree on.
   *
   * @param leaves the schemas below arrays and optional wrappers
   * @param arrays the arrays above them
   * @param maybe whether a wrapper is optional
   * @param maybeBelow whether one below an array is
   */
  private record Shape(List<Schema> leaves, int arrays, boolean maybe, boolean maybeBelow) {
    /** {@return what the values are, or null if some are records and some variants} */
    @Nullable Kind kind() {
      List<Kind> kinds = leaves.stream().map(Kind::of).distinct().toList();
      return kinds.size() == 1 ? kinds.getFirst() : null;
    }
  }

  /**
   * Records that one path reaches, whose fields still need handles.
   *
   * @param arrays the arrays above them
   * @param maybe whether they can be absent
   * @param maybeBelow whether they can be absent below one of the arrays
   */
  private record Pending(
      List<Schema> records, String path, int arrays, boolean maybe, boolean maybeBelow) {}

  /**
   * {@return a handle for each field of the results that {@code root} describes: the fields of a
   * record in order, then those of each of its records}
   *
   * @throws NameClashException if two handles would have one name
   */
  static List<Handle> of(Schema.RecordSchema root) throws NameClashException {
    List<Handle> handles = new ArrayList<>();
    Map<String, String> owners = new HashMap<>();
    Deque<Pending> pending = new ArrayDeque<>();
    pending.push(new Pending(List.of(root), "", 0, false, false));
    while (!pending.isEmpty()) {
      Pending current = pending.pop();
      List<Schema.RecordSchema> records = records(current.records());
      List<Pending> children = new ArrayList<>();
      for (Map.Entry<String, Member> entry : members(records).entrySet()) {
        String path = current.path() + entry.getKey();
        String identifier = Names.handle(path.replace('.', '_'));
        String owner = owners.put(identifier, path);
        if (owner != null) {
          throw new NameClashException(owner, path, identifier);
        }
        List<Schema> schemas = entry.getValue().schemas;
        Shape shape = shape(schemas);
        if (shape == null) {
          handles.add(dynamic(identifier, path));
          continue;
        }
        int depth = current.arrays() + shape.arrays();
        boolean absent = schemas.size() < records.size() || shape.maybe();
        boolean maybe = current.maybe() || absent;
        boolean maybeBelow =
            current.maybeBelow() || shape.maybeBelow() || (current.arrays() > 0 && absent);
        Kind kind = shape.kind();
        handles.add(
            kind == null || depth > DEEPEST_STATIC
                ? dynamic(identifier, path)
                : typed(identifier, path, kind, depth, maybe, maybeBelow));
        if (kind == null || kind.hasFields()) {
          children.add(new Pending(shape.leaves(), path + ".", depth, maybe, maybeBelow));
        }
      }
      children.reversed().forEach(pending::push);
    }
    return handles;
  }

  /** {@return the records of {@code schemas}, which are records and variants} */
  private static List<Schema.RecordSchema> records(List<Schema> schemas) {
    List<Schema.RecordSchema> records = new ArrayList<>();
    for (Schema schema : schemas) {
      if (schema instanceof Schema.RecordSchema record) {
        records.add(record);
      } else if (schema instanceof Schema.VariantSchema variant) {
        variant.arms().forEach(arm -> records.add(arm.record()));
      }
    }
    return records;
  }

  /** {@return the members of {@code records} by name, in the order of their first appearance} */
  private static Map<String, Member> members(List<Schema.RecordSchema> records) {
    Map<String, Member> members = new LinkedHashMap<>();
    for (Schema.RecordSchema record : records) {
      for (Schema.FieldSchema field : record.fields()) {
        members.computeIfAbsent(field.name(), name -> new Member()).schemas.add(field.schema());
      }
    }
    return members;
  }

  /**
   * {@return the shape of {@code schemas}, or null if they disagree about the values or the arrays}
   *
   * <p>Records agree whatever their fields are, since a record value has those of the arm that was
   * read.
   */
  private static @Nullable Shape shape(List<Schema> schemas) {
    List<Schema> leaves = new ArrayList<>();
    int arrays = 0;
    boolean maybe = false;
    boolean maybeBelow = false;
    for (Schema schema : schemas) {
      Schema leaf = schema;
      int depth = 0;
      while (true) {
        if (leaf instanceof Schema.OptionalSchema(Schema present)) {
          maybe = true;
          maybeBelow |= depth > 0;
          leaf = present;
        } else if (leaf instanceof Schema.ArraySchema(Schema element)) {
          depth++;
          leaf = element;
        } else {
          break;
        }
      }
      if (leaves.isEmpty()) {
        arrays = depth;
      } else {
        Schema first = leaves.getFirst();
        boolean agrees =
            leaf.equals(first) || (Kind.of(leaf).hasFields() && Kind.of(first).hasFields());
        if (depth != arrays || !agrees) {
          return null;
        }
      }
      leaves.add(leaf);
    }
    return new Shape(leaves, arrays, maybe, maybeBelow);
  }

  private static Handle dynamic(String identifier, String path) {
    return new Handle(
        identifier, path, "DynField", "dynamic", List.of(Literals.quoted(path)), false);
  }

  private static Handle typed(
      String identifier, String path, Kind kind, int depth, boolean maybe, boolean maybeBelow) {
    String literal = Literals.quoted(path);
    if (depth > DEEPEST_PLAIN) {
      return new Handle(
          identifier,
          path,
          kind.field + "<Values>",
          kind.prefix + "N",
          List.of(literal, String.valueOf(depth)),
          false);
    }
    boolean whole = maybe && !maybeBelow;
    String factory;
    if (depth == 0) {
      factory = kind.prefix + "Field";
    } else if (maybeBelow) {
      factory = "optional" + Names.capitalized(kind.prefix) + depth;
    } else {
      factory = kind.prefix + depth;
    }
    String type;
    int lists = depth;
    if (kind.array != null && depth > 0 && !maybeBelow) {
      type = whole && depth == 1 ? kind.array.replace("[]", " @Nullable []") : kind.array;
      lists--;
    } else if (maybeBelow || (whole && depth == 0)) {
      type = kind.scope + "@Nullable " + kind.element;
    } else {
      type = kind.scope + kind.element;
    }
    for (int level = 1; level <= lists; level++) {
      boolean nullable = maybeBelow || (whole && level == lists);
      type = (nullable ? "@Nullable " : "") + "List<" + type + ">";
    }
    return new Handle(
        identifier, path, kind.field + "<" + type + ">", factory, List.of(literal), whole);
  }
}
