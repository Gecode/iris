package dev.gecode.iris.internal.access;

import java.util.Objects;

/** The check of the handles that a caller passes. */
public final class Handles {
  private Handles() {}

  /**
   * Returns {@code handle}.
   *
   * <p>A null one is most likely a static field used before its initializer ran, which the message
   * says, since the exception of the dereference names only a field inside this library.
   *
   * @throws NullPointerException if it is null
   */
  public static <T> T require(T handle) {
    return Objects.requireNonNull(
        handle,
        "the handle or expression is null; a static field is null until its initializer has run, so"
            + " declare handles above the reader spec that uses them");
  }
}
