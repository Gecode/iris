package dev.gecode.iris.build;

import java.util.List;

/**
 * A scalar reader with the value that stands in for a section or a parameter that is not given:
 * {@code int default 1} in an arm, and {@code int = 1} for a parameter.
 *
 * @param <K> the kind of value it reads
 */
public final class Defaulted<K extends ValueKind> implements ScalarPayload<K> {
  final Scalar<K> scalar;
  final List<Op> value;

  Defaulted(Scalar<K> scalar, List<Op> value) {
    this.scalar = scalar;
    this.value = value;
  }
}
