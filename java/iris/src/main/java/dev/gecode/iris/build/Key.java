package dev.gecode.iris.build;

import java.util.List;

/** The field that names an instance, which {@link Iris#key} gives to {@code instances}. */
public final class Key {
  final List<Op> path;

  Key(Expr<?> field) {
    this.path = Terms.ops(field);
  }
}
