package dev.gecode.iris;

/**
 * The class of a language error: which party or phase the failed invariant belongs to.
 *
 * <p>A later language version can add classes, so a {@code switch} over them needs a default
 * branch.
 */
public enum ErrorClass {
  /** The reader spec is malformed or ill-typed; no input was read. */
  SOURCE("source"),
  /** The caller asked for something the reader spec cannot do, such as another version. */
  CALLER("caller"),
  /** The input does not match what the reader spec reads. */
  INPUT("input"),
  /** The input's sections, choices or keys are out of order, missing or repeated. */
  STRUCTURE("structure"),
  /** An expression of the reader spec failed on the values read. */
  EVALUATION("evaluation"),
  /** A check of the reader spec is false. */
  CHECK("check"),
  /** The data cannot be written in the requested document. */
  EXPORT("export");

  private final String text;

  ErrorClass(String text) {
    this.text = text;
  }

  /** {@return the spelling of the class in error documents, such as {@code "input"}} */
  public String text() {
    return text;
  }

  /** {@return the spelling of the class in error documents, as {@link #text} gives it} */
  @Override
  public String toString() {
    return text;
  }
}
