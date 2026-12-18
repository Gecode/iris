package dev.gecode.iris;

import java.io.Serial;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/**
 * Thrown for a language error in a reader spec, in a call, or in an input that a reader spec reads.
 *
 * <p>{@link #error} gives the structured error. The message names its code, its location in the
 * input if it has one and otherwise in the reader spec, and its result path.
 */
public final class IrisException extends RuntimeException {
  @Serial private static final long serialVersionUID = 1L;

  /** The details, a record of serializable parts, which serialization carries. */
  private final IrisError error;

  /**
   * Creates an exception reporting {@code error}.
   *
   * @param error the structured error
   */
  public IrisException(IrisError error) {
    super(diagnostic(error));
    this.error = error;
  }

  /** {@return the structured error} */
  public IrisError error() {
    return error;
  }

  /** {@return the diagnostic: the code, the message, the location and the path} */
  @Override
  public String getMessage() {
    return Objects.requireNonNull(super.getMessage());
  }

  /** {@return the code of the error} */
  public ErrorCode code() {
    return error.code();
  }

  /** {@return the span the message shows: the input span if there is one, else the spec span} */
  public @Nullable Span span() {
    return error.inputSpan() != null ? error.inputSpan() : error.specSpan();
  }

  /** {@return the line of {@link #span}, or null if the error has no span} */
  public @Nullable Long line() {
    Span span = span();
    return span == null ? null : span.line();
  }

  /** {@return the column of {@link #span}, or null if the error has no span} */
  public @Nullable Long column() {
    Span span = span();
    return span == null ? null : span.column();
  }

  private static String diagnostic(IrisError error) {
    StringBuilder out = new StringBuilder(error.code().text()).append(": ").append(error.message());
    Span span = error.inputSpan() != null ? error.inputSpan() : error.specSpan();
    if (span != null) {
      out.append(" at ");
      if (span.origin() != null) {
        out.append(span.origin()).append(':');
      }
      out.append(span.line()).append(':').append(span.column());
    }
    if (error.path() != null && !error.path().isEmpty()) {
      out.append(" (").append(PathElement.text(error.path())).append(')');
    }
    return out.toString();
  }
}
