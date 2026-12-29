package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.Schema;
import dev.gecode.iris.internal.syntax.Ast;
import java.util.ArrayList;
import java.util.List;
import java.util.OptionalInt;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * Where the values of a result are stored: in columns, one per scalar field path, with one column
 * of offsets per array level.
 *
 * <p>A shape is read at a row. A scalar's value is its column's entry at the row. A record's fields
 * are at the record's own row. The elements of an array at row {@code r} are the rows from entry
 * {@code r} up to entry {@code r + 1} of its offsets column, which starts with 0. Projecting a
 * field through an array keeps the array's offsets and replaces its element by the field's shape,
 * so a projection reads the same columns without copying. The values of an optional or keyed
 * section are stored in the order they are read, and a column of rows finds them; its entry is -1
 * where the value is absent. The two readers of a conditional store their values in columns of
 * their own, and a column of entries tells which of them holds the value, and where. The arms of a
 * choice are stored in the same way.
 *
 * <p>The start columns, which exist only for a reader spec with checks, hold where each record or
 * array starts in the input, for the witnesses of failed checks; -1 names no start column.
 */
public sealed interface Shape extends Type {
  /** {@return the schema of the values} */
  Schema schema();

  /**
   * Returns the shape of field {@code name}, projected through every array level.
   *
   * @return the shape, or null if the values have no such field
   */
  @Nullable Shape select(String name);

  /** {@return whether the values are records, or arrays of records at some level} */
  default boolean hasFields() {
    Shape at = content();
    while (at instanceof Rows rows) {
      at = rows.element().content();
    }
    return at instanceof RecordShape || at instanceof VariantShape;
  }

  /** {@return whether a value can be absent} */
  default boolean optional() {
    return false;
  }

  /** {@return the shape of a present value: a scalar, record, variant, array or matrix} */
  default Shape content() {
    return this;
  }

  /**
   * Returns the table of the {@code layouts} reader that reads the value, whichever reader of a
   * conditional that is, or null if there is none.
   */
  default @Nullable List<CellLayout> layouts() {
    return null;
  }

  /**
   * {@return the shapes that a present value can have: one, unless several readers of a conditional
   * or arms of a choice store it}
   */
  default List<Shape> alternatives() {
    return List.of(this);
  }

  /**
   * Returns the shape of an element of {@code array}, an array or a matrix's rows, before it is
   * known which reader of a conditional read the array.
   */
  static Shape element(Shape array) {
    List<Shape> elements =
        array.alternatives().stream().map(alternative -> ((Rows) alternative).element()).toList();
    return elements.size() == 1 ? elements.getFirst() : new ChosenShape(-1, elements);
  }

  /**
   * Returns whether the arms of a choice that have the field that {@code shape} selects give it one
   * type. They can still disagree on whether its value is present.
   */
  static boolean agrees(Shape shape) {
    return switch (shape) {
      case ScalarShape scalar -> true;
      case RecordShape record -> true;
      case VariantShape variant -> true;
      case MissingShape missing -> true;
      case Rows rows -> agrees(rows.element());
      case IndexedShape indexed -> agrees(indexed.element());
      case ChosenShape chosen -> {
        Schema first = required(chosen.present().schema());
        yield chosen.arms().stream()
            .allMatch(arm ->
                arm instanceof MissingShape
                    || (agrees(arm) && required(arm.schema()).equals(first)));
      }
    };
  }

  private static Schema required(Schema schema) {
    return schema instanceof Schema.OptionalSchema(Schema element) ? element : schema;
  }

  /** Returns whether two tables give each word one cell order, in whichever order they list it. */
  private static boolean sameTable(List<CellLayout> one, @Nullable List<CellLayout> other) {
    return other != null && Set.copyOf(one).equals(Set.copyOf(other));
  }

  /** Returns {@code shape}, the shape of a value that can be absent, without that. */
  static Shape present(Shape shape) {
    return switch (shape) {
      case IndexedShape indexed ->
          new IndexedShape(indexed.index(), present(indexed.element()), false);
      case ChosenShape chosen ->
          new ChosenShape(
              chosen.index(),
              chosen.arms().stream()
                  .filter(arm -> !(arm instanceof MissingShape))
                  .map(Shape::present)
                  .toList());
      default -> shape;
    };
  }

  /** Returns {@code shape}, the shape of a variant, with arm {@code arm} alone. */
  static Shape known(Shape shape, int arm) {
    return switch (shape) {
      case VariantShape variant ->
          new VariantShape(variant.index(), variant.arms(), variant.starts(), arm);
      case IndexedShape indexed ->
          new IndexedShape(indexed.index(), known(indexed.element(), arm), indexed.absent());
      case ChosenShape chosen ->
          new ChosenShape(
              chosen.index(), chosen.arms().stream().map(one -> known(one, arm)).toList());
      default -> shape;
    };
  }

  /**
   * A word of a {@code layouts} reader.
   *
   * @param word the word
   * @param order the cell order it names
   */
  record CellLayout(String word, Ast.CellOrder order) {}

  /**
   * A scalar.
   *
   * @param column the column of its values
   * @param type the type of its values
   * @param places the decimal places of an int that an exact decimal reader reads, or -1
   * @param layouts the table of a word that a {@code layouts} reader reads, or null
   */
  record ScalarShape(int column, Type.Scalar type, int places, @Nullable List<CellLayout> layouts)
      implements Shape {
    /** A scalar with neither decimal places nor a table of layouts. */
    public ScalarShape(int column, Type.Scalar type) {
      this(column, type, -1, null);
    }

    @Override
    public Schema schema() {
      return places < 0 ? type.schema() : new Schema.IntSchema(OptionalInt.of(places));
    }

    @Override
    public Type.Scalar scalar() {
      return type;
    }

    @Override
    public @Nullable Shape select(String name) {
      return null;
    }
  }

  /**
   * A value stored at another row, which can be absent.
   *
   * @param index the value column that holds, at each row, the row of the value, or -1 if it is
   *     absent
   * @param element the shape of the value at that row
   * @param absent whether an entry can be -1, which a check can rule out for a value of the result
   */
  record IndexedShape(int index, Shape element, boolean absent) implements Shape {
    @Override
    public Schema schema() {
      Schema schema = element.schema();
      return absent && !(schema instanceof Schema.OptionalSchema)
          ? new Schema.OptionalSchema(schema)
          : schema;
    }

    @Override
    public Type.@Nullable Scalar scalar() {
      return element.scalar();
    }

    @Override
    public @Nullable Shape select(String name) {
      Shape selected = element.select(name);
      return selected == null ? null : new IndexedShape(index, selected, absent);
    }

    @Override
    public boolean optional() {
      return absent || element.optional();
    }

    @Override
    public Shape content() {
      return element.content();
    }

    @Override
    public @Nullable List<CellLayout> layouts() {
      return element.layouts();
    }

    @Override
    public List<Shape> alternatives() {
      return element.alternatives();
    }
  }

  /**
   * A value that one of several readers stored, in columns of its own.
   *
   * @param index the value column that holds, at each row, which arm holds the value and at which
   *     row, as {@link #entry} packs them; or -1 if the shape only describes values of an
   *     expression, whose places name their arm
   * @param arms the shapes of the arms, whose schemas agree except on whether a value is present;
   *     at least one of them has a value
   */
  record ChosenShape(int index, List<Shape> arms) implements Shape {
    /** Copies the list. */
    public ChosenShape {
      arms = List.copyOf(arms);
    }

    /** Packs the number of an arm and the row of its value. */
    public static long entry(int arm, int row) {
      return ((long) arm << 32) | row;
    }

    /** Returns the number of the arm that {@code entry} names; its low half is the row. */
    public static int arm(long entry) {
      return (int) (entry >>> 32);
    }

    /** Returns the shape of the first arm that can have a value. */
    private Shape present() {
      for (Shape arm : arms) {
        if (!(arm instanceof MissingShape)) {
          return arm;
        }
      }
      throw new IllegalStateException("no arm has a value: " + this);
    }

    @Override
    public Schema schema() {
      Schema schema = present().schema();
      return optional() && !(schema instanceof Schema.OptionalSchema)
          ? new Schema.OptionalSchema(schema)
          : schema;
    }

    @Override
    public Type.@Nullable Scalar scalar() {
      return present().scalar();
    }

    @Override
    public @Nullable Shape select(String name) {
      List<Shape> selected = new ArrayList<>(arms.size());
      for (Shape arm : arms) {
        Shape field = arm.select(name);
        if (field == null) {
          return null;
        }
        selected.add(field);
      }
      return new ChosenShape(index, selected);
    }

    @Override
    public boolean optional() {
      return arms.stream().anyMatch(Shape::optional);
    }

    @Override
    public Shape content() {
      return present().content();
    }

    @Override
    public @Nullable List<CellLayout> layouts() {
      List<CellLayout> first = present().layouts();
      return first != null
              && !optional()
              && arms.stream()
                  .allMatch(arm -> arm instanceof MissingShape || sameTable(first, arm.layouts()))
          ? first
          : null;
    }

    @Override
    public List<Shape> alternatives() {
      return arms.stream()
          .filter(arm -> !(arm instanceof MissingShape))
          .flatMap(arm -> arm.alternatives().stream())
          .distinct()
          .toList();
    }
  }

  /**
   * The record of the arm that a choice selected.
   *
   * @param index the value column that holds, at each row, which arm it is and the row of its
   *     record, as {@link ChosenShape#entry} packs them
   * @param arms the arms in order
   * @param starts the start column of the variant, or -1
   * @param only the number of the arm that a check or an enclosing test leaves, or -1 for any arm
   */
  record VariantShape(int index, List<ArmShape> arms, int starts, int only) implements Shape {
    /** Copies the list. */
    public VariantShape {
      arms = List.copyOf(arms);
    }

    @Override
    public Schema.VariantSchema schema() {
      List<ArmShape> possible = only < 0 ? arms : List.of(arms.get(only));
      return new Schema.VariantSchema(
          possible.stream()
              .map(arm -> new Schema.ArmSchema(arm.tag(), arm.record().schema()))
              .toList());
    }

    @Override
    public Type.@Nullable Scalar scalar() {
      return null;
    }

    /** Returns the number of the arm {@code tag}, or -1 if there is none. */
    public int arm(String tag) {
      for (int k = 0; k < arms.size(); k++) {
        if (arms.get(k).tag().equals(tag)) {
          return k;
        }
      }
      return -1;
    }

    /**
     * Returns the shape of the field in whichever arm the value has, which can lack it. If a test
     * leaves one arm, the value has no field where it has another: only the location of a failed
     * check, whose condition the test is, can select it there.
     */
    @Override
    public @Nullable Shape select(String name) {
      List<Shape> selected = new ArrayList<>(arms.size());
      boolean found = false;
      for (int k = 0; k < arms.size(); k++) {
        RecordShape record = arms.get(k).record();
        boolean excluded = only >= 0 && k != only;
        Shape field = excluded ? null : record.select(name);
        found |= field != null;
        selected.add(field == null ? new MissingShape(record, name, excluded) : field);
      }
      return found ? new ChosenShape(index, selected) : null;
    }
  }

  /**
   * An arm of a variant.
   *
   * @param tag its tag
   * @param record the shape of its record
   */
  record ArmShape(String tag, RecordShape record) {}

  /**
   * A field that the arm of a choice does not have, whose value is always absent.
   *
   * @param record the record of the arm
   * @param name the field name
   * @param excluded whether a test excludes the arm, so that no value has it where the test holds
   */
  record MissingShape(RecordShape record, String name, boolean excluded) implements Shape {
    @Override
    public Schema schema() {
      throw new IllegalStateException("never typed: " + this);
    }

    @Override
    public Type.@Nullable Scalar scalar() {
      return null;
    }

    @Override
    public Shape select(String field) {
      return this;
    }

    @Override
    public boolean optional() {
      return !excluded;
    }
  }

  /** The shape of a value with elements that an index selects: an array, or a matrix's rows. */
  sealed interface Rows extends Shape permits ArrayShape, MatrixShape, FlatShape {
    /** {@return the column of the offsets of the elements} */
    int offsets();

    /** {@return the shape of each element} */
    Shape element();

    /** {@return the start column of the value, or -1} */
    int starts();

    @Override
    default Type.@Nullable Scalar scalar() {
      return null;
    }
  }

  /**
   * An array.
   *
   * @param offsets the column of its offsets
   * @param element the shape of its elements
   * @param starts the start column of the array, or -1
   * @param projected whether the elements are fields of the array's elements
   */
  record ArrayShape(int offsets, Shape element, int starts, boolean projected) implements Rows {
    /** An array with its own elements. */
    public ArrayShape(int offsets, Shape element, int starts) {
      this(offsets, element, starts, false);
    }

    @Override
    public Schema schema() {
      return new Schema.ArraySchema(element.schema());
    }

    @Override
    public @Nullable Shape select(String name) {
      Shape selected = element.select(name);
      return selected == null ? null : new ArrayShape(offsets, selected, starts, true);
    }
  }

  /**
   * The array that {@code flatten} gathers while an expression is evaluated. Its elements keep
   * their places, and the array itself has none.
   *
   * @param offsets the column of its offsets
   * @param element the shape of its elements
   */
  record FlatShape(int offsets, Shape element) implements Rows {
    @Override
    public int starts() {
      return -1;
    }

    @Override
    public Schema schema() {
      return new Schema.ArraySchema(element.schema());
    }

    @Override
    public @Nullable Shape select(String name) {
      Shape selected = element.select(name);
      return selected == null ? null : new FlatShape(offsets, selected);
    }
  }

  /**
   * A matrix, stored as the array of its rows, whose cells follow each other row by row.
   *
   * @param offsets the column of the offsets of its rows
   * @param element the shape of a row, an array of scalars
   * @param columns the value column of its number of columns, which a matrix without rows keeps
   * @param starts the start column of the matrix, or -1
   */
  record MatrixShape(int offsets, ArrayShape element, int columns, int starts) implements Rows {
    @Override
    public Schema.MatrixSchema schema() {
      return new Schema.MatrixSchema(element.element().schema());
    }

    @Override
    public @Nullable Shape select(String name) {
      return null;
    }
  }

  /**
   * A record.
   *
   * @param names the field names in order
   * @param fields the shape of each field
   * @param starts the start column of the record, or -1
   */
  record RecordShape(List<String> names, List<Shape> fields, int starts) implements Shape {
    /** Copies the lists. */
    public RecordShape {
      names = List.copyOf(names);
      fields = List.copyOf(fields);
    }

    @Override
    public Schema.RecordSchema schema() {
      List<Schema.FieldSchema> schemas = new ArrayList<>(names.size());
      for (int k = 0; k < names.size(); k++) {
        schemas.add(new Schema.FieldSchema(names.get(k), fields.get(k).schema()));
      }
      return new Schema.RecordSchema(schemas);
    }

    @Override
    public Type.@Nullable Scalar scalar() {
      return null;
    }

    @Override
    public @Nullable Shape select(String name) {
      int index = names.indexOf(name);
      return index < 0 ? null : fields.get(index);
    }
  }
}
