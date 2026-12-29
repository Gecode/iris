package dev.gecode.iris.build;

import dev.gecode.iris.Schema;
import java.util.ArrayList;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * Whether a handle fits the schema of a result.
 *
 * <p>Below an arm of a variant, a field that the arm lacks and a field below a value that is no
 * record are absent there. The value type and the depth must agree with every arm that has the
 * field, or only with the arm that a builder made the handle in.
 */
final class Fit {
  /**
   * Why a handle does not fit.
   *
   * @param presence whether only its presence is wrong
   * @param reason the reason
   */
  record Misfit(boolean presence, String reason) {}

  /** A value that a path reaches, below {@code arrays} arrays. */
  private record Leaf(HandleType type, int arrays) {}

  private final List<String> path;
  private final List<Leaf> leaves = new ArrayList<>();

  /** Whether the path leads through a variant. */
  private boolean variants;

  private Fit(List<String> path) {
    this.path = path;
  }

  /**
   * Returns why {@code handle} does not fit {@code schema}, or null if it does.
   *
   * @param arms the tags of the arms that the handle was made in, outermost first; every arm of a
   *     variant further in counts
   */
  static @Nullable Misfit check(Handle handle, Schema schema, List<String> arms) {
    Fit fit = new Fit(handle.path());
    String name = "'" + handle.text() + "'";
    if (!fit.reach(schema, 0, arms, 0, false)) {
      return new Misfit(false, name + " names no field of the result");
    }
    for (Leaf leaf : fit.leaves) {
      boolean type = handle.type() == HandleType.DYNAMIC || handle.type() == leaf.type;
      if (!type || (handle.depth() != null && handle.depth() != leaf.arrays)) {
        return new Misfit(
            false,
            name
                + " is "
                + Handle.describe(leaf.type, leaf.arrays)
                + ", but its handle is for "
                + handle.describe());
      }
    }
    if (!handle.optional() && !fit.present(schema, 0)) {
      return new Misfit(
          true, name + " can be absent after a successful read, so it needs an optional handle");
    }
    return null;
  }

  /** Whether {@code path} leads from {@code schema} to its values without a variant on the way. */
  static boolean direct(Schema schema, List<String> path) {
    Fit fit = new Fit(path);
    return fit.reach(schema, 0, List.of(), 0, false) && !fit.variants;
  }

  /** Collects the values at the path from {@code at} on, or returns false if it names nothing. */
  private boolean reach(Schema schema, int at, List<String> arms, int arrays, boolean inArm) {
    switch (schema) {
      case Schema.OptionalSchema(Schema element) -> {
        return reach(element, at, arms, arrays, inArm);
      }
      case Schema.ArraySchema(Schema element) -> {
        return reach(element, at, arms, arrays + 1, inArm);
      }
      default -> {
        if (at == path.size()) {
          leaves.add(new Leaf(HandleType.of(schema), arrays));
          return true;
        }
      }
    }
    String name = path.get(at);
    return switch (schema) {
      case Schema.RecordSchema record -> {
        Schema field = record.field(name).orElse(null);
        yield field == null ? inArm : reach(field, at + 1, arms, arrays, inArm);
      }
      case Schema.VariantSchema variant -> {
        variants = true;
        String tag = arms.isEmpty() ? null : arms.getFirst();
        List<String> inner = arms.isEmpty() ? arms : arms.subList(1, arms.size());
        for (Schema.ArmSchema arm : variant.arms()) {
          Schema field = arm.record().field(name).orElse(null);
          if (field != null
              && (tag == null || tag.equals(arm.tag()))
              && !reach(field, at + 1, inner, arrays, true)) {
            yield false;
          }
        }
        yield true;
      }
      default -> inArm;
    };
  }

  /**
   * Whether every successful read gives a value at each position of the path from {@code at} on.
   */
  private boolean present(Schema schema, int at) {
    return switch (schema) {
      case Schema.OptionalSchema optional -> false;
      case Schema.ArraySchema(Schema element) -> present(element, at);
      case Schema.RecordSchema record ->
          at == path.size()
              || record.field(path.get(at)).map(field -> present(field, at + 1)).orElse(false);
      case Schema.VariantSchema variant ->
          at == path.size()
              || variant.arms().stream()
                  .allMatch(arm ->
                      arm.record()
                          .field(path.get(at))
                          .map(field -> present(field, at + 1))
                          .orElse(false));
      default -> at == path.size();
    };
  }
}
