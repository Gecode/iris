package dev.gecode.iris.internal.syntax;

/**
 * The step of the Java reader that implements a part of the language this package recognizes but
 * cannot yet prepare or read, with its task in the development plan.
 */
public enum Step {
  /** Settings, named readers, sentinels, patterns, local values and aggregates. */
  ONE("v1-037"),
  /** Matrices, adjustments and explicit check locations. */
  TWO("v1-038"),
  /** Sections, vocabularies, sparse keys and presence. */
  THREE("v1-039"),
  /** Conditional readers, decimals, floats, dense keys and packed layouts. */
  FOUR("v1-040"),
  /** Ordered choices and exact big integers. */
  FIVE("v1-041"),
  /** Whole-file operations, selectors, instances and character rows. */
  SIX("v1-042"),
  /** Libraries, parameters and dzn export. */
  SEVEN("v1-043");

  private final String task;

  Step(String task) {
    this.task = task;
  }

  /** {@return the task of the development plan that implements the step} */
  public String task() {
    return task;
  }

  /** Returns the exception that refuses {@code feature}, naming this step's task. */
  public UnsupportedOperationException refuse(String feature) {
    return new UnsupportedOperationException(
        feature + " is not implemented in the Java reader yet (task " + task + ")");
  }
}
