package dev.gecode.iris.build;

import java.util.ArrayList;
import java.util.List;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/**
 * A comprehension over the elements of an array, which {@link Iris#over} begins and {@link #all},
 * {@link #any} or {@link #sum} finishes: {@code over(xs).filter(x -> x.gt(0)).sum(x -> x)} is
 * {@code sum(x in xs where x > 0: x)}.
 *
 * @param <S> the type of the elements
 */
public final class Over<S> {
  private final Expr<S> domain;
  private final @Nullable String name;
  private final @Nullable Function<S, BoolOperand> filter;

  Over(Expr<S> domain, @Nullable String name, @Nullable Function<S, BoolOperand> filter) {
    this.domain = domain;
    this.name = name;
    this.filter = filter;
  }

  /**
   * Names the binder in the text, which otherwise gets a name of its own.
   *
   * @param binder the name
   * @return the comprehension with that name
   */
  public Over<S> named(String binder) {
    Names.check(binder);
    return new Over<>(domain, binder, filter);
  }

  /**
   * Keeps only the elements that pass a test, {@code where test}.
   *
   * @param test the test of an element
   * @return the comprehension with that test instead of any before
   */
  public Over<S> filter(Function<S, BoolOperand> test) {
    return new Over<>(domain, name, test);
  }

  /**
   * {@return {@code all(x in xs: test)}}
   *
   * @param test the test of an element
   */
  public BoolExpr all(Function<S, BoolOperand> test) {
    return new Terms.BoolTerm(finish("all", test));
  }

  /**
   * {@return {@code any(x in xs: test)}}
   *
   * @param test the test of an element
   */
  public BoolExpr any(Function<S, BoolOperand> test) {
    return new Terms.BoolTerm(finish("any", test));
  }

  /**
   * {@return {@code sum(x in xs: value)}}
   *
   * @param <N> the type of the sum
   * @param value the value of an element
   */
  public <N> N sum(Function<S, ? extends NumericExpr<N>> value) {
    // The type of the body is known once it has run.
    Object identity = new Object();
    NumericExpr<N> body = value.apply(binder(identity));
    return Terms.typed(body, finish("sum", identity, Terms.ops(body)));
  }

  private S binder(Object identity) {
    List<String> field = Terms.field(Terms.ops(domain));
    return Terms.typed(domain, List.of(new Op.Binder(identity, field)));
  }

  private List<Op> finish(String function, Function<S, BoolOperand> test) {
    Object identity = new Object();
    return finish(function, identity, Terms.ops(test.apply(binder(identity))));
  }

  private List<Op> finish(String function, Object identity, List<Op> body) {
    List<Op> ops = new ArrayList<>(Terms.ops(domain));
    if (filter != null) {
      ops.addAll(Terms.ops(filter.apply(binder(identity))));
    }
    ops.addAll(body);
    ops.add(new Op.Comprehension(function, identity, name, filter != null));
    return List.copyOf(ops);
  }
}
