package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.Schema;
import dev.gecode.iris.internal.prepare.Facts.Path;
import dev.gecode.iris.internal.prepare.Facts.Step;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * The types that the fields of a record have in a result, once all of its statements are prepared:
 * a field that a path computes has the type of the value there, and what the checks tell narrows
 * it.
 *
 * <p>Many fields can repeat one value, so its type is derived once, and shapes that do not change
 * stay the same objects.
 */
final class Settlement {
  /** A shape as a type with the content {@code schema} restricts it. */
  private record Restricted(Schema schema, Shape shape) {}

  private final Map<Path, Path> origins;
  private final Map<Path, Facts.Value> values;
  private final Decision.Source known;

  /** The types of the values that fields repeat, by their paths. */
  private final Map<Path, Schema> types = new HashMap<>();

  private final IdentityHashMap<Shape, Schema> schemas = new IdentityHashMap<>();

  /** The latest restriction of each record and variant. */
  private final IdentityHashMap<Shape, Restricted> restrictions = new IdentityHashMap<>();

  /**
   * Prepares to settle the fields of one record.
   *
   * @param origins the paths that computed fields and local values repeat, by their names
   * @param values the fields and local values by their names
   * @param known what holds in every result
   */
  Settlement(Map<Path, Path> origins, Map<Path, Facts.Value> values, Decision.Source known) {
    this.origins = origins;
    this.values = values;
    this.known = known;
  }

  /**
   * Returns the shape in a result of the field {@code name}, whose reader delivers {@code shape}.
   */
  Shape field(Path name, Shape shape) {
    Path origin = origins.get(name);
    Schema type = origin == null ? null : type(origin);
    return narrow(type == null ? shape : restricted(shape, type), name);
  }

  /**
   * Returns {@code shape}, that of the value at {@code path}, with what the facts tell of it:
   * required values, and of a variant with a known tag that arm alone. A fact about one element
   * makes its array required, but not the type that all elements have.
   */
  private Shape narrow(Shape shape, Path path) {
    // Every fact about a value inside comes with the presence of this one.
    return Facts.isPresent(path, known) ? narrowPresent(shape, path) : shape;
  }

  private Shape narrowPresent(Shape shape, Path path) {
    return switch (shape) {
      case Shape.IndexedShape indexed ->
          new Shape.IndexedShape(indexed.index(), narrowPresent(indexed.element(), path), false);
      case Shape.ChosenShape chosen ->
          new Shape.ChosenShape(chosen.index(), chosen.arms().map(arm -> narrowPresent(arm, path)));
      case Shape.RecordShape record -> narrowFields(record, path, fields(path));
      case Shape.VariantShape variant -> {
        // The arm that a check in an inner record leaves stays.
        String tag = variant.only() >= 0 ? null : Facts.tag(path, known);
        int only = tag == null ? variant.only() : variant.arm(tag);
        Set<String> fields = fields(path);
        yield new Shape.VariantShape(
            variant.index(),
            fields.isEmpty()
                ? variant.arms()
                : variant.arms().map(only, record -> narrowFields(record, path, fields)),
            variant.starts(),
            only);
      }
      case Shape.ArrayShape array ->
          new Shape.ArrayShape(
              array.offsets(),
              narrow(array.element(), path.then(new Step.Each())),
              array.starts(),
              array.projected());
      case Shape.Rows rows -> rows;
      case Shape.ScalarShape scalar -> scalar;
      case Shape.MissingShape missing -> missing;
    };
  }

  /** Returns the names of the fields of the value at {@code path} that facts speak of. */
  private Set<String> fields(Path path) {
    Set<String> fields = new LinkedHashSet<>();
    known.covering(path).forEach(at -> fields.addAll(known.fields(at)));
    return fields;
  }

  private Shape.RecordShape narrowFields(Shape.RecordShape record, Path path, Set<String> fields) {
    Shape.RecordShape narrowed = record;
    if (!fields.isEmpty()) {
      List<Shape> shapes = new ArrayList<>(record.fields());
      for (String name : fields) {
        int index = record.names().indexOf(name);
        if (index >= 0) {
          shapes.set(index, narrow(shapes.get(index), path.then(new Step.Member(name))));
        }
      }
      narrowed = record.with(shapes);
    }
    return narrowed;
  }

  /**
   * Returns the type that the value at {@code place} has in every result, or null for a parameter,
   * whose type no fact changes.
   */
  private @Nullable Schema type(Path place) {
    Schema type = types.get(place);
    if (type == null) {
      Path name = place.prefix(0);
      Facts.Value value = values.get(name);
      if (value == null) {
        return null;
      }
      Shape delivered = value.delivered();
      boolean required = !delivered.optional();
      Path origin = origins.get(name);
      Schema repeated = origin == null ? null : type(origin);
      if (repeated != null) {
        delivered = restricted(delivered, repeated);
        required = !(repeated instanceof Schema.OptionalSchema);
      }
      type = reach(value.declared(), delivered, required, name, place.steps());
      types.put(place, type);
    }
    return type;
  }

  /**
   * Returns the type of the values that {@code steps} select from the value at {@code at}.
   *
   * @param declared the shape of that value in expressions
   * @param delivered the shape that its reader delivers
   * @param required whether it is present by its type
   */
  private Schema reach(
      Shape declared, Shape delivered, boolean required, Path at, List<Step> steps) {
    Schema schema;
    if (steps.isEmpty()) {
      schema = Shape.required(schemas.computeIfAbsent(narrow(delivered, at), Shape::schema));
    } else {
      List<Step> rest = steps.subList(1, steps.size());
      schema =
          switch (steps.getFirst()) {
            case Step.Member(String name) -> member(declared, delivered, at, name, rest);
            case Step.Open open ->
                new Schema.ArraySchema(
                    element(declared, delivered, at.then(new Step.Each()), rest));
            case Step.Index index -> element(declared, delivered, at.then(index), rest);
            default -> throw new IllegalStateException("not in a place: " + steps);
          };
    }
    return required || schema instanceof Schema.OptionalSchema || Facts.isPresent(at, known)
        ? schema
        : new Schema.OptionalSchema(schema);
  }

  /** Continues {@link #reach} in the elements of an array, at {@code at}. */
  private Schema element(Shape declared, Shape delivered, Path at, List<Step> steps) {
    Shape element = Shape.element(delivered.content());
    return reach(Shape.element(declared.content()), element, !element.optional(), at, steps);
  }

  /** Continues {@link #reach} in the field {@code name} of the value at {@code at}. */
  private Schema member(Shape declared, Shape delivered, Path at, String name, List<Step> steps) {
    Path member = at.then(new Step.Member(name));
    if (!(declared.content() instanceof Shape.VariantShape variant)) {
      Shape field = delivered.content().select(name);
      return reach(
          selected(declared.content().select(name)),
          selected(field),
          !selected(field).optional(),
          member,
          steps);
    }
    String tag = Facts.tag(at, known);
    ChosenArms fields = selected(variant, name, tag);
    if (fields == null) {
      // The known arm lacks the field, so that no result has a value here.
      fields = variant.arms().select(name, -1);
    }
    ChosenArms chosen = selected(fields);
    Shape.VariantShape left = (Shape.VariantShape) delivered.content();
    // A check that contradicts the reader names an arm that it never delivers, or one that lacks
    // the field.
    boolean never = tag != null && left.only() >= 0 && left.only() != left.arm(tag);
    ChosenArms possible = never ? null : selected(left, name, tag);
    ChosenArms guaranteed = possible == null ? chosen : possible;
    Shape field = chosen.present().getFirst();
    // Where the arms deliver different guarantees, only the type that they declare holds.
    Shape common = guaranteed.agrees() ? guaranteed.present().getFirst() : field;
    return reach(field, common, !guaranteed.optional(), member, steps);
  }

  /** Returns the field {@code name} of the arms that the tag leaves possible, or null. */
  private static @Nullable ChosenArms selected(
      Shape.VariantShape variant, String name, @Nullable String tag) {
    int only = variant.only() >= 0 || tag == null ? variant.only() : variant.arm(tag);
    return variant.arms().select(name, only);
  }

  /** Returns the field that a prepared path names, which exists. */
  private static <T> T selected(@Nullable T field) {
    if (field == null) {
      throw new IllegalStateException("no such field");
    }
    return field;
  }

  /**
   * Returns {@code shape} with what {@code schema}, a type of the same values, guarantees: values
   * that are present, and variants with one arm.
   */
  private Shape restricted(Shape shape, Schema schema) {
    boolean optional = schema instanceof Schema.OptionalSchema;
    Schema content = Shape.required(schema);
    return switch (shape) {
      case Shape.IndexedShape indexed ->
          new Shape.IndexedShape(
              indexed.index(), restricted(indexed.element(), schema), indexed.absent() && optional);
      case Shape.ChosenShape chosen -> {
        ChosenArms arms = optional ? chosen.arms() : chosen.arms().required();
        yield new Shape.ChosenShape(chosen.index(), arms.map(arm -> restricted(arm, schema)));
      }
      case Shape.RecordShape record -> restrictedContent(record, content);
      case Shape.VariantShape variant -> restrictedContent(variant, content);
      case Shape.ArrayShape array when content instanceof Schema.ArraySchema(Schema element) ->
          new Shape.ArrayShape(
              array.offsets(),
              restricted(array.element(), element),
              array.starts(),
              array.projected());
      default -> shape;
    };
  }

  /** Returns {@code shape}, a record or variant, with what {@code schema} guarantees. */
  private Shape restrictedContent(Shape shape, Schema schema) {
    Restricted latest = restrictions.get(shape);
    if (latest == null || !latest.schema().equals(schema)) {
      Shape restricted =
          switch (shape) {
            case Shape.RecordShape record -> restricted(record, (Schema.RecordSchema) schema);
            case Shape.VariantShape variant -> restricted(variant, (Schema.VariantSchema) schema);
            default -> throw new IllegalStateException("no record or variant: " + shape);
          };
      latest = new Restricted(schema, restricted);
      restrictions.put(shape, latest);
    }
    return latest.shape();
  }

  private Shape.RecordShape restricted(Shape.RecordShape record, Schema.RecordSchema schema) {
    List<Shape> shapes = new ArrayList<>(record.fields().size());
    for (int k = 0; k < record.fields().size(); k++) {
      shapes.add(restricted(record.fields().get(k), schema.fields().get(k).schema()));
    }
    return record.with(shapes);
  }

  private Shape.VariantShape restricted(Shape.VariantShape variant, Schema.VariantSchema schema) {
    var arms = schema.arms().iterator();
    int only =
        schema.arms().size() < variant.arms().size()
            ? variant.arm(schema.arms().getFirst().tag())
            : variant.only();
    return new Shape.VariantShape(
        variant.index(),
        variant.arms().map(only, record -> restricted(record, arms.next().record())),
        variant.starts(),
        only);
  }
}
