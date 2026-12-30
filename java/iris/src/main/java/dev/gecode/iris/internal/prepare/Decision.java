package dev.gecode.iris.internal.prepare;

import java.math.BigInteger;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Deque;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Set;
import java.util.function.Consumer;
import java.util.function.Function;
import java.util.stream.Stream;
import org.jspecify.annotations.Nullable;

/**
 * How facts decide a bool. A named test is the same decision wherever it is used, so decisions form
 * a graph in which a chain of named tests can be long and each can use the one before it twice.
 * Therefore {@link #forEach} and {@link Decider} visit each decision once and do not recurse, and
 * they compare decisions by identity.
 */
sealed interface Decision {
  /** A bool that no fact decides. */
  Decision UNKNOWN = new Constant(null);

  /** A bool that is known without facts, or that no fact decides if {@code value} is null. */
  record Constant(@Nullable Boolean value) implements Decision {}

  /** The opposite of {@code operand}. */
  record Not(Decision operand) implements Decision {}

  /** Both of two bools, or one of them unless {@code and}. */
  record Logic(boolean and, Decision left, Decision right) implements Decision {}

  /** Whether the value at {@code path} is present. */
  record Present(Facts.Path path) implements Decision {}

  /** Whether the variant at {@code path} has the arm {@code tag}. */
  record Tag(Facts.Path path, String tag) implements Decision {}

  /**
   * Whether the scalar at {@code path} equals {@code literal}, or differs unless {@code equal}.
   *
   * @param integer the value of the literal if it is an integer, or null
   */
  record Equal(Facts.Path path, Plan.Const literal, @Nullable BigInteger integer, boolean equal)
      implements Decision {}

  /**
   * Whether the integer at {@code path} is {@code least} or greater, or less unless {@code holds}.
   */
  record AtLeast(Facts.Path path, BigInteger least, boolean holds) implements Decision {}

  /** The facts that decide a bool. */
  interface Source {
    /** Returns the first fact that has one of {@code keys}, or null. */
    Facts.@Nullable Path first(List<Facts.Path> keys);

    /** Returns the tightest bound that has {@code key}, or null. */
    Facts.@Nullable Path bound(Facts.Path key);

    /** Returns the names of the fields of the value at {@code path} that a fact speaks of. */
    Set<String> fields(Facts.Path path);

    /**
     * Returns the paths of the facts that tell of the value at {@code path}: itself, and where an
     * index selects an element, also those about every element, as far as facts have them.
     */
    default List<Facts.Path> covering(Facts.Path path) {
      if (!path.isIndexed()) {
        return List.of(path);
      }
      Facts.Path itself = path.prefix(0);
      List<Facts.Path> others = List.of();
      for (Facts.Step step : path.steps()) {
        List<Facts.Path> known = new ArrayList<>();
        others.forEach(other -> known.add(other.then(step)));
        if (step instanceof Facts.Step.Index) {
          known.add(itself.then(new Facts.Step.Each()));
          others.forEach(other -> known.add(other.then(new Facts.Step.Each())));
        }
        // What is known of a value comes with the presence of each value on the way to it, but a
        // size has no presence.
        if (!(step instanceof Facts.Step.Size)) {
          known.removeIf(other -> first(List.of(other)) == null);
        }
        itself = itself.then(step);
        others = known;
      }
      List<Facts.Path> covering = new ArrayList<>(List.of(itself));
      covering.addAll(others);
      return covering;
    }
  }

  /** Returns the decisions that {@code decision} is made of. */
  private static List<Decision> operands(Decision decision) {
    return switch (decision) {
      case Not(Decision operand) -> List.of(operand);
      case Logic(boolean and, Decision left, Decision right) -> List.of(left, right);
      case Constant constant -> List.of();
      case Present present -> List.of();
      case Tag tag -> List.of();
      case Equal equal -> List.of();
      case AtLeast order -> List.of();
    };
  }

  /**
   * Returns the keys of the facts of which the first decides {@code decision}, or none if its
   * operands or bounds alone decide it.
   *
   * @param paths returns the paths of the facts that tell of the value at a path
   */
  static List<Facts.Path> own(Decision decision, Function<Facts.Path, List<Facts.Path>> paths) {
    return switch (decision) {
      case Present(Facts.Path path) -> paths.apply(path);
      case Tag(Facts.Path path, String tag) ->
          paths.apply(path).stream().map(known -> known.then(Facts.Known.TAG)).toList();
      case Equal equal ->
          paths.apply(equal.path()).stream()
              .flatMap(known ->
                  Stream.of(
                      known.then(Facts.Known.VALUE),
                      known.then(new Facts.Step.Unequal(equal.literal()))))
              .toList();
      case AtLeast order -> List.of();
      case Constant constant -> List.of();
      case Not not -> List.of();
      case Logic logic -> List.of();
    };
  }

  /** Calls {@code visit} for {@code decision} and each decision that it is made of, once. */
  static void forEach(Decision decision, Consumer<Decision> visit) {
    Set<Decision> seen = Collections.newSetFromMap(new IdentityHashMap<>());
    Deque<Decision> pending = new ArrayDeque<>(List.of(decision));
    while (!pending.isEmpty()) {
      Decision next = pending.pop();
      if (seen.add(next)) {
        visit.accept(next);
        operands(next).forEach(pending::push);
      }
    }
  }

  /** Decides bools by one set of facts, each decision once. */
  final class Decider {
    private final Source facts;

    /** The bools decided so far, among them those that the facts leave open. */
    private final IdentityHashMap<Decision, Constant> decided = new IdentityHashMap<>();

    /** Those that the facts leave open. */
    private final List<Decision> undecided = new ArrayList<>();

    Decider(Source facts) {
      this.facts = facts;
    }

    /** Returns the value that {@code decision} has wherever the facts hold, or null. */
    @Nullable Boolean decide(Decision decision) {
      Deque<Decision> pending = new ArrayDeque<>(List.of(decision));
      while (!pending.isEmpty()) {
        Decision next = pending.peek();
        List<Decision> open = new ArrayList<>(operands(next));
        open.removeIf(decided::containsKey);
        if (open.isEmpty()) {
          pending.pop();
          var constant = new Constant(value(next));
          if (decided.put(next, constant) == null && constant.value() == null) {
            undecided.add(next);
          }
        } else {
          open.forEach(pending::push);
        }
      }
      return known(decision);
    }

    /** Forgets the bools that were open, which a new fact can decide. */
    void reopen() {
      undecided.forEach(decided::remove);
      undecided.clear();
    }

    private @Nullable Boolean known(Decision decision) {
      Constant constant = decided.get(decision);
      return constant == null ? null : constant.value();
    }

    /** Returns the value of {@code decision}, whose operands are decided. */
    private @Nullable Boolean value(Decision decision) {
      return switch (decision) {
        case Constant(Boolean value) -> value;
        case Not(Decision operand) -> {
          Boolean value = known(operand);
          yield value == null ? null : !value;
        }
        case Logic(boolean and, Decision one, Decision other) -> {
          Boolean left = known(one);
          Boolean right = known(other);
          Boolean decisive = !and;
          if (decisive.equals(left) || decisive.equals(right)) {
            yield decisive;
          }
          yield (left == null || right == null) ? null : !decisive;
        }
        case Present present -> facts.first(own(present, facts::covering)) == null ? null : true;
        case Tag test -> {
          Facts.Path fact = facts.first(own(test, facts::covering));
          yield fact == null
              ? null
              : fact.steps().getLast() instanceof Facts.Step.Tag(String tag)
                  && tag.equals(test.tag());
        }
        case Equal test -> {
          Boolean same = same(test);
          yield same == null ? null : same == test.equal();
        }
        case AtLeast order -> {
          BigInteger least = bound(order.path(), Facts.Known.LEAST);
          if (least != null && least.compareTo(order.least()) >= 0) {
            yield order.holds();
          }
          BigInteger greatest = bound(order.path(), Facts.Known.GREATEST);
          yield (greatest != null && greatest.compareTo(order.least()) < 0) ? !order.holds() : null;
        }
      };
    }

    /** Returns whether the scalar of {@code test} equals its literal, or null. */
    private @Nullable Boolean same(Equal test) {
      Facts.Path fact = facts.first(own(test, facts::covering));
      if (fact != null) {
        return fact.steps().getLast() instanceof Facts.Step.Equal(Plan.Const literal)
            && literal.equals(test.literal());
      }
      BigInteger value = test.integer();
      if (value == null) {
        return null;
      }
      BigInteger least = bound(test.path(), Facts.Known.LEAST);
      BigInteger greatest = bound(test.path(), Facts.Known.GREATEST);
      if ((least != null && value.compareTo(least) < 0)
          || (greatest != null && value.compareTo(greatest) > 0)) {
        return false;
      }
      // Both bounds are the literal.
      return (least != null && least.equals(greatest)) ? true : null;
    }

    private @Nullable BigInteger bound(Facts.Path value, Facts.Known side) {
      Facts.Path tightest = null;
      for (Facts.Path path : facts.covering(value)) {
        tightest = Facts.Path.tightest(tightest, facts.bound(path.then(side)));
      }
      return tightest == null ? null : tightest.bound();
    }
  }
}
