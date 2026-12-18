package dev.gecode.iris.build;

import dev.gecode.iris.Data;
import org.jspecify.annotations.Nullable;

/** Typed access to data through a handle. */
final class Views {
  /** The task that makes typed handles read Iris 1.0 data. */
  static final String TASK = "v1-046";

  private Views() {}

  /**
   * The value of {@code handle}'s entry as the Java type the handle promises.
   *
   * @throws UnsupportedOperationException until typed handles read Iris 1.0 data
   */
  // A seam that task v1-046 fills, so callers must keep compiling.
  @SuppressWarnings("DoNotCallSuggester")
  static @Nullable Object read(Handle handle, Data data) {
    throw new UnsupportedOperationException(
        "typed handles do not read Iris 1.0 data yet (task " + TASK + "); use Data.root()");
  }
}
