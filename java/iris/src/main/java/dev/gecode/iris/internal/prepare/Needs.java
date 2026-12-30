package dev.gecode.iris.internal.prepare;

import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * What the passed checks of a record require of a value in the result: that it is present, which
 * arm it has, and the same of the values below it. A record collects this from all of its checks
 * and changes the shape of each field once.
 */
final class Needs {
  /** What the checks require of the fields of a record, or of the arms of a variant, by name. */
  private final Map<String, Needs> members = new HashMap<>();

  /** What they require of every element of an array. */
  private @Nullable Needs elements;

  /** The arm that the first check that tells one leaves, or null. */
  private @Nullable String tag;

  /**
   * Requires the value at {@code steps} below this one, and those above it, up to an element that a
   * literal index selects: all elements have one shape.
   */
  void add(List<Facts.Step> steps) {
    Needs at = this;
    for (Facts.Step step : steps) {
      switch (step) {
        case Facts.Step.Member(String name) ->
            at = at.members.computeIfAbsent(name, member -> new Needs());
        case Facts.Step.Each each -> {
          if (at.elements == null) {
            at.elements = new Needs();
          }
          at = at.elements;
        }
        case Facts.Step.Index index -> {
          return;
        }
        case Facts.Step.Tag(String known) -> {
          if (at.tag == null) {
            at.tag = known;
          }
        }
        // No shape shows what a scalar or size is, and that a value is present is another fact.
        case Facts.Step.Equal equal -> throw unshown(steps);
        case Facts.Step.Unequal unequal -> throw unshown(steps);
        case Facts.Step.Size size -> throw unshown(steps);
        case Facts.Step.AtLeast bound -> throw unshown(steps);
        case Facts.Step.AtMost bound -> throw unshown(steps);
        case Facts.Known known -> throw unshown(steps);
      }
    }
  }

  private static IllegalStateException unshown(List<Facts.Step> steps) {
    return new IllegalStateException("no requirement: " + steps);
  }

  /** Returns {@code shape} with what is required of its value. */
  Shape apply(Shape shape) {
    return switch (shape) {
      case Shape.IndexedShape indexed ->
          new Shape.IndexedShape(indexed.index(), apply(indexed.element()), false);
      case Shape.ChosenShape chosen ->
          new Shape.ChosenShape(chosen.index(), chosen.arms().map(this::apply));
      case Shape.RecordShape record -> fields(record);
      case Shape.VariantShape variant -> {
        VariantArms arms =
            members.isEmpty()
                ? variant.arms()
                : VariantArms.of(
                    variant.arms().stream()
                        .map(arm -> new Shape.ArmShape(arm.tag(), fields(arm.record())))
                        .toList());
        // The arm that an earlier check in an inner record leaves stays.
        int only = tag == null || variant.only() >= 0 ? variant.only() : variant.arm(tag);
        yield new Shape.VariantShape(variant.index(), arms, variant.starts(), only);
      }
      case Shape.ArrayShape array when elements != null ->
          new Shape.ArrayShape(
              array.offsets(), elements.apply(array.element()), array.starts(), array.projected());
      case Shape.Rows rows -> rows;
      case Shape.ScalarShape scalar -> scalar;
      case Shape.MissingShape missing -> missing;
    };
  }

  /** Returns {@code record} with what is required of its fields; it can lack some of them. */
  private Shape.RecordShape fields(Shape.RecordShape record) {
    if (members.isEmpty()) {
      return record;
    }
    Shape[] fields = record.fields().toArray(Shape[]::new);
    for (int k = 0; k < fields.length; k++) {
      Needs needs = members.get(record.names().get(k));
      if (needs != null) {
        fields[k] = needs.apply(fields[k]);
      }
    }
    return new Shape.RecordShape(record.names(), List.of(fields), record.starts());
  }
}
