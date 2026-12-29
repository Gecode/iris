package dev.gecode.iris.internal.syntax;

/** The refusal of a form that the Java reader cannot prepare yet, which names its task. */
public final class Refusal extends UnsupportedOperationException {
  private static final long serialVersionUID = 1L;

  @SuppressWarnings("serial")
  private final Region region;

  Refusal(String message, Region region) {
    super(message);
    this.region = region;
  }

  /** {@return where the form is} */
  public Region region() {
    return region;
  }
}
