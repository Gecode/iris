package dev.gecode.iris.build;

import dev.gecode.iris.Spec;

/**
 * The statements of a reader spec, from {@link Iris#builder}. {@link #source} prints them.
 *
 * <p>The builder still prints the Iris 0.1 language, which this package no longer reads, so {@link
 * #build} runs the builder's own checks and then refuses until spec builders write Iris 1.0.
 */
public final class Builder {
  /** The origin reported for the text a builder emits. */
  static final String ORIGIN = "builder.iris";

  private final State state;

  Builder(State state) {
    this.state = state;
  }

  /**
   * {@return the text of the reader spec, as {@code iris fmt} writes it with no line limit}
   *
   * @throws BuildException if a check of the whole spec fails, or an earlier statement failed one
   */
  public String source() {
    return printed().text();
  }

  /**
   * Prints the text and parses it.
   *
   * @return never
   * @throws BuildException if a check fails
   * @throws UnsupportedOperationException after the checks pass, until spec builders write Iris 1.0
   */
  // A seam that task v1-046 fills, so callers must keep compiling.
  @SuppressWarnings("DoNotCallSuggester")
  public Spec build() {
    printed();
    throw new UnsupportedOperationException(
        "spec builders do not write Iris 1.0 yet (task " + Views.TASK + ")");
  }

  private Printer.Printed printed() {
    if (state.issue != null) {
      throw state.issue;
    }
    Walk.check(state);
    return Printer.print(state);
  }
}
