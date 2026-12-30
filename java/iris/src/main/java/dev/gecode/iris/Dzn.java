package dev.gecode.iris;

import dev.gecode.iris.internal.read.Work;
import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Writes data as dzn for MiniZinc, by the section on dzn of {@code spec/1.0/data.md}.
 *
 * <p>The translation is planned once from the schema, whatever the values are. Each top-level field
 * gets an assignment. A scalar, a record of scalars, a simple choice and an array of any of them
 * keep their native form. Every other array is a repeated level: its elements split into a column
 * for each scalar, and each level below the first gets an array of offsets that its columns share.
 */
final class Dzn {
  /** The words that name nothing in MiniZinc. */
  private static final Set<String> KEYWORDS =
      Set.of(
          "ann",
          "annotation",
          "any",
          "array",
          "bool",
          "case",
          "constraint",
          "default",
          "diff",
          "div",
          "else",
          "elseif",
          "endif",
          "enum",
          "false",
          "float",
          "function",
          "if",
          "in",
          "include",
          "int",
          "intersect",
          "let",
          "list",
          "maximize",
          "minimize",
          "mod",
          "not",
          "of",
          "op",
          "opt",
          "output",
          "par",
          "predicate",
          "record",
          "satisfy",
          "set",
          "solve",
          "string",
          "subset",
          "superset",
          "symdiff",
          "test",
          "then",
          "true",
          "tuple",
          "type",
          "union",
          "var",
          "where",
          "xor");

  /** Every element of an array, as a step of a path between the names of fields. */
  private static final String EACH = "[]";

  private final Work work;
  private final List<Assignment> assignments = new ArrayList<>();
  private final Set<String> names = new HashSet<>();
  private final StringBuilder out = new StringBuilder();

  /** Whether a string written has a NUL, which no MiniZinc string holds. */
  private boolean nul;

  private Dzn(Work work) {
    this.work = work;
  }

  /**
   * How an assignment writes the values that its path reaches.
   *
   * @param name the name in MiniZinc
   * @param path the fields and {@link #EACH} from the root record
   * @param source what it writes of them
   */
  private record Assignment(String name, List<String> path, Source source) {}

  /** What an assignment writes. */
  private sealed interface Source {
    /** The one value. */
    record Single(Element element) implements Source {}

    /** The elements of the one array. */
    record Elements(Element element) implements Source {}

    /** The one matrix. */
    record Matrix() implements Source {}

    /** The number of elements before each array, and then of all. */
    record Offsets() implements Source {}

    /** Every value, as an array. */
    record Column(Element element) implements Source {}
  }

  /** The native form of a value. */
  private sealed interface Element {
    /** A scalar, or {@code <>} for an absent one. */
    record Scalar() implements Element {}

    /** A record of scalars. */
    record Fields() implements Element {}

    /**
     * A choice whose arms are records of scalars, as a record of its tag and fields.
     *
     * @param names the fields of all arms, in the order of their first declaration
     * @param arms the fields that each tag has
     */
    record Choice(List<String> names, Map<String, Set<String>> arms) implements Element {}

    /** No native form. */
    record None() implements Element {}
  }

  /**
   * Returns {@code data} as dzn.
   *
   * @throws IrisException if the schema or a name has no form in MiniZinc, or else if a string has
   *     none
   * @throws ResourceStopException if {@code work} does not suffice
   */
  static String write(Value.RecordValue data, Work work) {
    var dzn = new Dzn(work);
    for (Schema.FieldSchema field : data.schema().fields()) {
      dzn.top(field.name(), field.schema());
    }
    dzn.assignments.forEach(assignment -> dzn.assignment(assignment, data));
    if (dzn.nul) {
      List<PathElement> path = new ArrayList<>();
      dzn.findNul(data, path);
      throw failure(ErrorCode.E_EXPORT_VALUE, "a MiniZinc string cannot hold NUL", path);
    }
    return dzn.out.toString();
  }

  // Planning.

  private void top(String name, Schema schema) {
    List<String> path = List.of(name);
    switch (schema) {
      case Schema.MatrixSchema matrix -> assign(name, path, new Source.Matrix());
      case Schema.ArraySchema(Schema item) -> {
        List<String> each = extended(path, EACH);
        Element element = element(item, each);
        if (element instanceof Element.None) {
          level(name, item, each);
        } else {
          assign(name, path, new Source.Elements(element));
        }
      }
      default -> {
        Element element = element(schema, path);
        if (element instanceof Element.None) {
          throw unsupported("dzn has no form for this value", path);
        }
        assign(name, path, new Source.Single(element));
      }
    }
  }

  /** Plans the values of {@code schema} inside a repeated level. */
  private void level(String name, Schema schema, List<String> path) {
    switch (schema) {
      case Schema.RecordSchema record when !record.fields().isEmpty() -> {
        for (Schema.FieldSchema field : record.fields()) {
          level(name + "_" + field.name(), field.schema(), extended(path, field.name()));
        }
      }
      case Schema.ArraySchema(Schema item) -> {
        assign(name + "_offsets", path, new Source.Offsets());
        // Only the fields of a record have names of their own.
        String values = item instanceof Schema.RecordSchema ? name : name + "_values";
        level(values, item, extended(path, EACH));
      }
      default -> {
        Element element = element(schema, path);
        if (element instanceof Element.None) {
          throw unsupported("dzn has no form for this value inside a repeated record", path);
        }
        assign(name, path, new Source.Column(element));
      }
    }
  }

  private void assign(String name, List<String> path, Source source) {
    requireIdentifier(name, path);
    if (!names.add(name)) {
      throw failure(
          ErrorCode.E_EXPORT_NAME, "the name '" + name + "' is already exported", fields(path));
    }
    assignments.add(new Assignment(name, path, source));
  }

  private static Element element(Schema schema, List<String> path) {
    return switch (schema) {
      case Schema.RecordSchema(var fields) when fields.isEmpty() ->
          throw unsupported("dzn has no form for an empty record", path);
      case Schema.RecordSchema(var fields)
          when fields.stream().allMatch(field -> isScalar(field.schema())) -> {
        fields.forEach(field -> requireIdentifier(field.name(), extended(path, field.name())));
        yield new Element.Fields();
      }
      case Schema.VariantSchema(var arms) -> choice(arms, path);
      default -> isScalar(schema) ? new Element.Scalar() : new Element.None();
    };
  }

  private static Element.Choice choice(List<Schema.ArmSchema> arms, List<String> path) {
    Map<String, Class<?>> types = new LinkedHashMap<>();
    Map<String, Set<String>> fields = new LinkedHashMap<>();
    for (Schema.ArmSchema arm : arms) {
      Set<String> has = new HashSet<>();
      for (Schema.FieldSchema field : arm.record().fields()) {
        List<String> at = extended(path, field.name());
        if (field.name().equals("tag")) {
          throw failure(
              ErrorCode.E_EXPORT_NAME, "a field of a choice cannot be named 'tag'", fields(at));
        }
        requireIdentifier(field.name(), at);
        if (!isScalar(field.schema())) {
          throw unsupported("dzn has only scalar fields in a choice", path);
        }
        Class<?> type = required(field.schema()).getClass();
        Class<?> earlier = types.putIfAbsent(field.name(), type);
        if (earlier != null && earlier != type) {
          throw unsupported(
              "the arms of the choice give '" + field.name() + "' different types", path);
        }
        has.add(field.name());
      }
      fields.put(arm.tag(), has);
    }
    return new Element.Choice(List.copyOf(types.keySet()), fields);
  }

  private static Schema required(Schema schema) {
    return schema instanceof Schema.OptionalSchema(Schema element) ? element : schema;
  }

  /** Returns whether {@code schema} is that of a scalar, which may be optional. */
  private static boolean isScalar(Schema schema) {
    return switch (required(schema)) {
      case Schema.IntSchema ints -> true;
      case Schema.BigIntSchema bigs -> true;
      case Schema.FloatSchema floats -> true;
      case Schema.BoolSchema bools -> true;
      case Schema.StringSchema strings -> true;
      default -> false;
    };
  }

  private static void requireIdentifier(String name, List<String> path) {
    boolean valid = !name.isEmpty() && !KEYWORDS.contains(name);
    for (int k = 0; k < name.length() && valid; k++) {
      char c = name.charAt(k);
      boolean letter = (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z');
      valid = letter || (k > 0 && ((c >= '0' && c <= '9') || c == '_'));
    }
    if (!valid) {
      throw failure(
          ErrorCode.E_EXPORT_NAME,
          "'" + name + "' is not a nonreserved MiniZinc identifier",
          fields(path));
    }
  }

  private static List<String> extended(List<String> path, String step) {
    List<String> longer = new ArrayList<>(path);
    longer.add(step);
    return longer;
  }

  /** Returns the schema path of {@code path}: its fields alone. */
  @SuppressWarnings("ReferenceEquality") // A field cannot be spelled like it either.
  private static List<PathElement> fields(List<String> path) {
    return path.stream()
        .filter(step -> step != EACH)
        .<PathElement>map(PathElement.Name::new)
        .toList();
  }

  private static IrisException unsupported(String message, List<String> path) {
    return failure(ErrorCode.E_EXPORT_SCHEMA, message, fields(path));
  }

  private static IrisException failure(ErrorCode code, String message, List<PathElement> path) {
    return new IrisException(new IrisError(code, message, null, null, path, null, List.of()));
  }

  // Writing.

  private void assignment(Assignment assignment, Value.RecordValue data) {
    out.append(assignment.name()).append(" = ");
    switch (assignment.source()) {
      case Source.Single(Element element) -> element(project(data, assignment.path()), element);
      case Source.Elements(Element element) ->
          list(data, extended(assignment.path(), EACH), element);
      case Source.Column(Element element) -> list(data, assignment.path(), element);
      case Source.Matrix() -> matrix(project(data, assignment.path()));
      case Source.Offsets() -> {
        out.append("[0");
        offsets(project(data, assignment.path()), levels(assignment.path()), 0);
        out.append(']');
      }
    }
    out.append(";\n");
  }

  private void list(Value.RecordValue data, List<String> path, Element element) {
    out.append('[');
    list(project(data, path), levels(path), element, out.length());
    out.append(']');
  }

  /** Writes the values {@code levels} arrays down in {@code value} to the list at {@code start}. */
  private void list(Value value, int levels, Element element, int start) {
    if (levels == 0) {
      separate(start);
      element(value, element);
      return;
    }
    var array = (Value.ArrayValue) value;
    if (levels == 1 && element instanceof Element.Scalar && array.hasInts()) {
      if (array.size() > 0) {
        separate(start);
        array.join(out, ", ", 2, work);
      }
      return;
    }
    for (Value item : array) {
      work.charge(1);
      list(item, levels - 1, element, start);
    }
  }

  /** Writes what comes between two elements, unless the next is the first since {@code start}. */
  private void separate(int start) {
    if (out.length() > start) {
      out.append(", ");
    }
  }

  /** Returns the value that the fields of {@code path} select, inside all its arrays. */
  @SuppressWarnings("ReferenceEquality") // A field cannot be spelled like it either.
  private static Value project(Value.RecordValue data, List<String> path) {
    return data.project(path.stream().filter(step -> step != EACH).toArray(String[]::new));
  }

  /** Returns how many arrays {@code path} goes through. */
  private static int levels(List<String> path) {
    return Collections.frequency(path, EACH);
  }

  /** Writes the total size of the arrays {@code levels} arrays down in {@code value} so far. */
  private long offsets(Value value, int levels, long before) {
    long total = before;
    var array = (Value.ArrayValue) value;
    if (levels == 0) {
      work.charge(1);
      total += array.size();
      out.append(", ").append(total);
      return total;
    }
    for (Value item : array) {
      work.charge(1);
      total = offsets(item, levels - 1, total);
    }
    return total;
  }

  private void matrix(Value value) {
    var matrix = (Value.MatrixValue) value;
    out.append("array2d(1..").append(matrix.rows());
    out.append(", 1..").append(matrix.columns()).append(", [");
    int start = out.length();
    for (Value.ArrayValue row : matrix) {
      if (row.hasInts() && row.size() > 0) {
        separate(start);
        row.join(out, ", ", 1, work);
      } else {
        for (Value cell : row) {
          separate(start);
          scalar(cell);
        }
      }
    }
    out.append("])");
  }

  private void element(Value value, Element element) {
    switch (element) {
      case Element.Scalar() -> scalar(value);
      case Element.Fields() -> {
        var record = (Value.RecordValue) value;
        String separator = "(";
        for (int k = 0; k < record.names().size(); k++) {
          out.append(separator).append(record.names().get(k)).append(": ");
          separator = ", ";
          scalar(record.field(k));
        }
        out.append(')');
      }
      case Element.Choice(List<String> all, Map<String, Set<String>> arms) -> {
        var variant = (Value.VariantValue) value;
        Set<String> has = arms.getOrDefault(variant.tag(), Set.of());
        out.append("(tag: ");
        string(variant.tag());
        for (String name : all) {
          out.append(", ").append(name).append(": ");
          if (has.contains(name)) {
            scalar(variant.record().get(name));
          } else {
            work.charge(1);
            out.append("<>");
          }
        }
        out.append(')');
      }
      case Element.None() -> throw new IllegalStateException("no native form: " + value);
    }
  }

  private void scalar(Value value) {
    work.charge(1);
    switch (value) {
      case Value.IntValue(long number) -> out.append(number);
      case Value.BigIntValue(BigInteger number) -> {
        work.chargeConversion(number);
        out.append('"').append(number).append('"');
      }
      case Value.FloatValue(double number) -> number(number);
      case Value.BoolValue(boolean bool) -> out.append(bool);
      case Value.StringValue(String text) -> string(text);
      case Value.AbsentValue absent -> out.append("<>");
      default -> throw new IllegalStateException("no scalar: " + value);
    }
  }

  /**
   * Writes a decimal that reads back as {@code value}, with a point and a digit after it, and with
   * an exponent below 1e-4 and from 1e17 on, as the other implementations write it.
   */
  private void number(double value) {
    double magnitude = Math.abs(value);
    if (magnitude >= 1e16 && magnitude < 1e17) {
      out.append(new BigDecimal(value).toPlainString()).append(".0");
      return;
    }
    StringBuilder text = new StringBuilder();
    Json.number(text, value);
    int e = text.indexOf("e");
    if (e < 0) {
      out.append(text);
      return;
    }
    int exponent = Integer.parseInt(text, e + 1, text.length(), 10);
    out.append(text, 0, e).append(text.indexOf(".") < 0 ? ".0e" : "e");
    out.append(exponent < 0 ? '-' : '+').append(Math.abs(exponent) < 10 ? "0" : "");
    out.append(Math.abs(exponent));
  }

  private void string(String text) {
    work.charge(text.length());
    out.append('"');
    int plain = Json.plain(text);
    out.append(text, 0, plain);
    for (int k = plain; k < text.length(); k++) {
      char c = text.charAt(k);
      switch (c) {
        case '"' -> out.append("\\\"");
        case '\\' -> out.append("\\\\");
        case '\n' -> out.append("\\n");
        case '\t' -> out.append("\\t");
        default -> {
          nul |= c == 0;
          if (c < 0x20) {
            out.append("\\x").append(Character.forDigit(c >> 4, 16));
            out.append(Character.forDigit(c & 0xf, 16));
          } else {
            out.append(c);
          }
        }
      }
    }
    out.append('"');
  }

  /** Extends {@code path} to the first string with NUL in {@code value}, if it has one. */
  private boolean findNul(Value value, List<PathElement> path) {
    work.charge(1);
    return switch (value) {
      case Value.StringValue(String text) -> text.indexOf('\0') >= 0;
      case Value.VariantValue variant -> findNul(variant.record(), path);
      case Value.RecordValue record -> {
        for (String name : record.names()) {
          path.add(new PathElement.Name(name));
          if (findNul(record.get(name), path)) {
            yield true;
          }
          path.removeLast();
        }
        yield false;
      }
      case Value.ArrayValue array -> {
        for (int k = 0; k < array.size(); k++) {
          path.add(new PathElement.Index(k));
          if (findNul(array.get(k), path)) {
            yield true;
          }
          path.removeLast();
        }
        yield false;
      }
      default -> false;
    };
  }
}
