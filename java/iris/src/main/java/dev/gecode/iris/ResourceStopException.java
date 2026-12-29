package dev.gecode.iris;

import org.jspecify.annotations.Nullable;

/**
 * Work that ended because it needs more than a limit allows, not because of an error in the reader
 * spec, the input or the call. There is no partial result.
 *
 * <p>A read stops at the {@link ReadOptions#maxWork maximum work} that its caller sets. Without
 * one, a read stops only when a result has more values of one kind than an array can hold.
 * Preparing a reader spec stops when it nests too deep or expands to too many readers.
 */
public final class ResourceStopException extends RuntimeException {
  private static final long serialVersionUID = 1L;

  /**
   * Creates a stop.
   *
   * @param message what ran out
   */
  public ResourceStopException(String message) {
    super(message);
  }

  /**
   * Creates a stop with a cause.
   *
   * @param message what ran out
   * @param cause the failure that showed it, or null
   */
  public ResourceStopException(String message, @Nullable Throwable cause) {
    super(message, cause);
  }
}
