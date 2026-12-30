package dev.gecode.iris.internal.prepare;

import java.util.AbstractList;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.RandomAccess;
import java.util.function.UnaryOperator;
import org.jspecify.annotations.Nullable;

/**
 * The arms of a variant in order, which finds an arm by its tag, and the arms that have a field by
 * its name, without a scan of all arms. Every shape of one variant shares them, whichever arm it
 * leaves.
 */
public final class VariantArms extends AbstractList<Shape.ArmShape> implements RandomAccess {
  private final List<Shape.ArmShape> arms;
  private final Map<String, Integer> tags;

  /** What selecting each field gives while any arm is possible, once a field is selected. */
  private volatile @Nullable Map<String, ChosenArms> fields;

  private VariantArms(List<Shape.ArmShape> arms) {
    this.arms = List.copyOf(arms);
    this.tags = HashMap.newHashMap(arms.size());
    for (int k = 0; k < arms.size(); k++) {
      tags.putIfAbsent(arms.get(k).tag(), k);
    }
  }

  /** Returns {@code arms}, copied unless it is such a list already. */
  static VariantArms of(List<Shape.ArmShape> arms) {
    return arms instanceof VariantArms known ? known : new VariantArms(arms);
  }

  @Override
  public Shape.ArmShape get(int index) {
    return arms.get(index);
  }

  @Override
  public int size() {
    return arms.size();
  }

  /** Returns the number of the arm {@code tag}, or -1 if there is none. */
  int arm(String tag) {
    return tags.getOrDefault(tag, -1);
  }

  /**
   * Returns the arms with {@code change} applied, in order, to the records of those that are
   * possible.
   *
   * @param only the number of the only possible arm, or -1 if any arm is possible
   */
  VariantArms map(int only, UnaryOperator<Shape.RecordShape> change) {
    List<Shape.ArmShape> changed = new ArrayList<>(arms);
    for (int k = Math.max(only, 0); k < (only < 0 ? arms.size() : only + 1); k++) {
      Shape.ArmShape arm = arms.get(k);
      changed.set(k, new Shape.ArmShape(arm.tag(), change.apply(arm.record())));
    }
    return new VariantArms(changed);
  }

  /**
   * Returns the shapes of the field {@code name} in the arms, or null if no possible arm has it.
   *
   * @param only the number of the only possible arm, or -1 if any arm is possible
   */
  @Nullable ChosenArms select(String name, int only) {
    if (only < 0) {
      return fields().get(name);
    }
    Shape field = arms.get(only).record().select(name);
    return field == null
        ? null
        : new ChosenArms(
            new int[] {only}, List.of(field), new ChosenArms.Lacking(this, name, true));
  }

  private Map<String, ChosenArms> fields() {
    Map<String, ChosenArms> known = fields;
    if (known == null) {
      known = selections();
      fields = known;
    }
    return known;
  }

  private Map<String, ChosenArms> selections() {
    Map<String, List<Integer>> having = new HashMap<>();
    for (int k = 0; k < arms.size(); k++) {
      for (String name : arms.get(k).record().names()) {
        having.computeIfAbsent(name, field -> new ArrayList<>()).add(k);
      }
    }
    Map<String, ChosenArms> selections = HashMap.newHashMap(having.size());
    having.forEach((name, numbers) -> {
      List<Shape> shapes = new ArrayList<>(numbers.size());
      for (int number : numbers) {
        Shape.RecordShape record = arms.get(number).record();
        shapes.add(record.fields().get(record.names().indexOf(name)));
      }
      selections.put(
          name,
          new ChosenArms(
              numbers.stream().mapToInt(Integer::intValue).toArray(),
              shapes,
              new ChosenArms.Lacking(this, name, false)));
    });
    return selections;
  }
}
