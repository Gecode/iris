package dev.gecode.iris.internal.prepare;

import java.util.AbstractList;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.RandomAccess;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Function;
import java.util.stream.IntStream;
import org.jspecify.annotations.Nullable;

/**
 * The shapes that the arms of a {@link Shape.ChosenShape} have, by the number of the arm. An arm of
 * a variant that lacks the selected field has a {@link Shape.MissingShape}, which this list makes
 * only when it is asked for: what is derived from the shapes costs the arms that have the field,
 * not all arms of the variant, and is derived once.
 */
public final class ChosenArms extends AbstractList<Shape> implements RandomAccess {
  /** The numbers of the arms that have a value, in order. */
  private final int[] numbers;

  /** The shapes of those arms. */
  private final List<Shape> present;

  /** What the other arms have, or null if there are none. */
  private final @Nullable Lacking lacking;

  private final boolean optional;

  /** The arms with a field of their values selected, by its name. */
  private final Map<String, ChosenArms> selected = new ConcurrentHashMap<>();

  private volatile @Nullable List<Shape> alternatives;
  private volatile @Nullable Shape element;
  private volatile @Nullable ChosenArms required;
  private volatile @Nullable Boolean agrees;

  /**
   * The field that some arms of a variant lack.
   *
   * @param arms all arms of the variant
   * @param name the name of the field
   * @param excluded whether a test excludes those arms
   */
  record Lacking(VariantArms arms, String name, boolean excluded) {
    Shape.MissingShape shape(int arm) {
      return new Shape.MissingShape(arms.get(arm).record(), name, excluded);
    }
  }

  ChosenArms(int[] numbers, List<Shape> present, @Nullable Lacking lacking) {
    this.numbers = numbers;
    this.present = List.copyOf(present);
    this.lacking = lacking;
    boolean absent =
        lacking != null && !lacking.excluded() && numbers.length < lacking.arms().size();
    this.optional = absent || present.stream().anyMatch(Shape::optional);
  }

  /** Returns {@code arms}, copied unless it is such a list already. */
  static ChosenArms of(List<Shape> arms) {
    return arms instanceof ChosenArms known
        ? known
        : new ChosenArms(IntStream.range(0, arms.size()).toArray(), arms, null);
  }

  @Override
  public Shape get(int index) {
    int place = lacking == null ? index : Arrays.binarySearch(numbers, index);
    return place < 0 && lacking != null ? lacking.shape(index) : present.get(place);
  }

  @Override
  public int size() {
    return lacking == null ? present.size() : lacking.arms().size();
  }

  /** {@return the shapes of the arms that have a value, of which there is at least one} */
  List<Shape> present() {
    return present;
  }

  /** {@return whether a value can be absent} */
  boolean optional() {
    return optional;
  }

  /** Returns the arms with {@code change} applied to those that have a value. */
  ChosenArms map(Function<Shape, Shape> change) {
    return new ChosenArms(numbers, present.stream().map(change).toList(), lacking);
  }

  /** Returns the arms with the field {@code name} of their values, or null if one lacks it. */
  @Nullable ChosenArms select(String name) {
    ChosenArms known = selected.get(name);
    if (known != null) {
      return known;
    }
    List<Shape> fields = new ArrayList<>(present.size());
    for (Shape arm : present) {
      Shape field = arm.select(name);
      if (field == null) {
        return null;
      }
      fields.add(field);
    }
    var made = new ChosenArms(numbers, fields, lacking);
    selected.put(name, made);
    return made;
  }

  /** {@return the shapes that a present value can have} */
  List<Shape> alternatives() {
    List<Shape> known = alternatives;
    if (known == null) {
      known = present.stream().flatMap(arm -> arm.alternatives().stream()).distinct().toList();
      alternatives = known;
    }
    return known;
  }

  /** {@return the shape of an element of the arrays that the arms have} */
  Shape element() {
    Shape known = element;
    if (known == null) {
      List<Shape> elements =
          alternatives().stream().map(array -> ((Shape.Rows) array).element()).toList();
      known = elements.size() == 1 ? elements.getFirst() : new Shape.ChosenShape(-1, elements);
      element = known;
    }
    return known;
  }

  /** {@return the arms that have a value, each of which is present} */
  ChosenArms required() {
    ChosenArms known = required;
    if (known == null) {
      known = of(present.stream().map(Shape::present).toList());
      required = known;
    }
    return known;
  }

  /** {@return whether the arms give their values one type} */
  boolean agrees() {
    Boolean known = agrees;
    if (known == null) {
      var first = Shape.required(present.getFirst().schema());
      known =
          present.stream()
              .allMatch(arm -> Shape.agrees(arm) && Shape.required(arm.schema()).equals(first));
      agrees = known;
    }
    return known;
  }
}
