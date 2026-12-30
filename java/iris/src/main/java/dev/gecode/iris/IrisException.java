package dev.gecode.iris;

import dev.gecode.iris.internal.access.CallSites;
import java.io.Serial;
import java.util.Objects;
import java.util.Optional;
import org.jspecify.annotations.Nullable;

/**
 * Thrown for a language error in a reader spec, in a call, or in an input that a reader spec reads.
 *
 * <p>{@link #error} gives the structured error. The message names its code, its location in the
 * input if it has one and otherwise in the reader spec, and its result path. An error of a reader
 * spec that a spec builder made also has a {@link #callSite}, with which the message ends.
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

  /**
   * Returns this exception with the call that made the statement at its place in the reader spec,
   * if {@code sites} has it. The stack trace stays as it is.
   */
  IrisException located(CallSites sites) {
    IrisError placed = error.located(sites);
    if (placed.callSite() == null) {
      return this;
    }
    var located = new IrisException(placed);
    located.setStackTrace(getStackTrace());
    return located;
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

  /**
   * {@return the line of the program that made the statement which the error belongs to, if the
   * reader spec comes from a spec builder and the error has a place in it: the {@link
   * IrisError#callSite} of the error}
   */
  public Optional<StackTraceElement> callSite() {
    return Optional.ofNullable(error.callSite());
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
    StackTraceElement callSite = error.callSite();
    if (callSite != null) {
      out.append("\ncall site: ").append(CallSites.escapeControls(callSite.toString()));
    }
    return out.toString();
  }
}
