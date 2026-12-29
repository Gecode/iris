package dev.gecode.iris.build;

import org.jspecify.annotations.Nullable;

/**
 * What a {@code {}} of a {@link Pattern} stands for: a scalar reader, and the field it reads into
 * if there is one. {@link Iris#capture} and {@link Iris#ignored} make them.
 */
public final class Capture {
  final @Nullable Handle handle;
  final Scalar<?> scalar;

  Capture(@Nullable Handle handle, Scalar<?> scalar) {
    this.handle = handle;
    this.scalar = scalar;
  }
}
