package dev.gecode.iris.processor;

import dev.gecode.iris.Schema;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * A Java record that {@link dev.gecode.iris.RecordReader} reads a record of the results into.
 *
 * @param name its simple name
 * @param path the path of the field that holds the record, empty for the root
 * @param components a component for each field
 */
record RecordType(String name, String path, List<Component> components) {
  /**
   * The most JVM parameter slots that the components of a record may take, where a {@code long} and
   * a {@code double} take two: a method takes at most 255 slots, and a constructor spends one on
   * the object it constructs.
   */
  static final int MOST_SLOTS = 254;

  /** The longest name of a class file, which leaves room for what file systems allow. */
  private static final int LONGEST_CLASS_FILE = 240;

  /**
   * A record component.
   *
   * @param field the name of the field that it reads
   * @param type its type
   * @param identifier its name
   */
  record Component(String field, String type, String identifier) {
    /** {@return the annotation that names the field, or null if the component has its name} */
    @Nullable String annotation() {
      return identifier.equals(field) ? null : "@FieldPath(" + Literals.quoted(field) + ")";
    }

    private int slots() {
      return type.equals("long") || type.equals("double") ? 2 : 1;
    }
  }

  /**
   * How a Java type is written where it is required, as a type argument, and where it may be null.
   */
  private record Written(String required, String argument, String nullable) {
    static Written primitive(String primitive, String boxed) {
      return new Written(primitive, "java.lang." + boxed, "java.lang.@Nullable " + boxed);
    }

    static Written named(String scope, String name) {
      return new Written(scope + name, scope + name, scope + "@Nullable " + name);
    }

    static Written array(String element) {
      return new Written(element + "[]", element + "[]", element + " @Nullable []");
    }

    Written orNull() {
      return new Written(nullable, nullable, nullable);
    }
  }

  /** Makes the records of one reader spec. */
  private static final class Maker {
    private final String root;

    /** The name of each nested record by its path. */
    private final Map<String, String> names = new HashMap<>();

    /** The finished records, each after those that it is nested in. */
    private final List<RecordType> records = new ArrayList<>();

    Maker(String root, Schema.RecordSchema schema) {
      this.root = root;
      List<String> paths = new ArrayList<>();
      paths(schema, "", paths);
      Set<String> bases = new HashSet<>();
      paths.forEach(path -> bases.add(key(base(path))));
      // Class files whose names differ only in case are one file on some systems.
      Set<String> taken = new HashSet<>();
      taken.add(key(root));
      for (String path : paths) {
        String base = base(path);
        String name = base;
        while (IMPORTS.containsKey(name)
            || (!name.equals(base) && bases.contains(key(name)))
            || !taken.add(key(name))) {
          name += "Record";
        }
        names.put(path, name);
      }
    }

    private static String base(String path) {
      return Names.upperCamelCase(path.replace('.', '_'));
    }

    private static String key(String name) {
      return name.toLowerCase(Locale.ROOT);
    }

    /** Adds the paths of the records below {@code schema} outside choices to {@code paths}. */
    private static void paths(Schema.RecordSchema schema, String prefix, List<String> paths) {
      for (Schema.FieldSchema field : schema.fields()) {
        Schema leaf = field.schema();
        while (leaf instanceof Schema.OptionalSchema || leaf instanceof Schema.ArraySchema) {
          leaf =
              leaf instanceof Schema.OptionalSchema(Schema present)
                  ? present
                  : ((Schema.ArraySchema) leaf).element();
        }
        if (leaf instanceof Schema.RecordSchema record) {
          String path = prefix + field.name();
          paths.add(path);
          paths(record, path + ".", paths);
        }
      }
    }

    /**
     * Adds the record of {@code schema} and those nested in it, and returns whether Java can have
     * it; if not, it adds none.
     */
    boolean add(String name, String path, Schema.RecordSchema schema) {
      if (!path.isEmpty()
          && root.length() + 1 + name.length() + ".class".length() > LONGEST_CLASS_FILE) {
        return false;
      }
      int before = records.size();
      records.add(new RecordType(name, path, List.of()));
      List<String> identifiers =
          Names.components(schema.fields().stream().map(Schema.FieldSchema::name).toList());
      List<Component> components = new ArrayList<>();
      for (Schema.FieldSchema field : schema.fields()) {
        String fieldPath = path.isEmpty() ? field.name() : path + "." + field.name();
        components.add(
            new Component(
                field.name(),
                written(field.schema(), fieldPath).required(),
                identifiers.get(components.size())));
      }
      if (components.stream().mapToInt(Component::slots).sum() > MOST_SLOTS) {
        records.subList(before, records.size()).clear();
        return false;
      }
      records.set(before, new RecordType(name, path, components));
      return true;
    }

    private Written written(Schema schema, String path) {
      return switch (schema) {
        case Schema.IntSchema ints -> Written.primitive("long", "Long");
        case Schema.FloatSchema floats -> Written.primitive("double", "Double");
        case Schema.BoolSchema bools -> Written.primitive("boolean", "Boolean");
        case Schema.BigIntSchema bigs -> Written.named("", "BigInteger");
        case Schema.StringSchema strings -> Written.named("java.lang.", "String");
        case Schema.MatrixSchema matrix -> Written.named("Value.", "MatrixValue");
        case Schema.VariantSchema variant -> Written.named("Value.", "VariantValue");
        case Schema.OptionalSchema(Schema present) -> written(present, path).orNull();
        case Schema.ArraySchema(Schema.IntSchema ints) -> Written.array("long");
        case Schema.ArraySchema(Schema.FloatSchema floats) -> Written.array("double");
        case Schema.ArraySchema(Schema element) ->
            Written.named("", "List<" + written(element, path).argument() + ">");
        case Schema.RecordSchema record -> {
          String name = names.getOrDefault(path, "");
          yield add(name, path, record)
              ? Written.named("", name)
              : Written.named("Value.", "RecordValue");
        }
      };
    }
  }

  /**
   * The classes that the source of a record can import, by their simple names, which no nested
   * record has.
   */
  static final Map<String, String> IMPORTS =
      Map.of(
          "BigInteger", "java.math.BigInteger",
          "FieldPath", "dev.gecode.iris.FieldPath",
          "List", "java.util.List",
          "Nullable", "org.jspecify.annotations.Nullable",
          "Value", "dev.gecode.iris.Value");

  /**
   * {@return the record {@code name} for {@code schema}, then each record nested in it; empty if
   * the root record has more components than Java allows}
   *
   * <p>A field whose record has too many components, or a class name too long for a file, has the
   * type {@code Value.RecordValue}.
   */
  static List<RecordType> of(String name, Schema.RecordSchema schema) {
    var maker = new Maker(name, schema);
    maker.add(name, "", schema);
    return maker.records;
  }
}
