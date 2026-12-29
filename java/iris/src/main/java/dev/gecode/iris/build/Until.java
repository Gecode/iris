package dev.gecode.iris.build;

import org.jspecify.annotations.Nullable;

/** Where sections end: at a line that matches a pattern, or at the end of the input. */
public final class Until {
  /** The pattern, or null for the end of the input. */
  final @Nullable Pattern pattern;

  Until(@Nullable Pattern pattern) {
    this.pattern = pattern;
  }
}
