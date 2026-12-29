package dev.gecode.iris.build;

import dev.gecode.iris.IrisException;
import dev.gecode.iris.Span;
import dev.gecode.iris.internal.access.CallSites;
import java.io.Serial;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/**
 * Thrown when a reader spec cannot be built: a builder check failed, or the language rejected the
 * emitted text.
 *
 * <p>{@link #kind} names the check. A check that one statement can fail throws at that statement's
 * call; the checks of the whole reader spec throw from {@link Builder#build}. Either way {@link
 * #callSite} names the line of the caller's code that made the statement, and {@link #getMessage}
 * ends with it.
 */
public final class BuildException extends RuntimeException {
  @Serial private static final long serialVersionUID = 1L;

  /** The check that failed. */
  public enum Kind {
    /** A statement in a block that does not take it, such as an arm outside sections. */
    SCOPE,
    /** A local, an index or a type of another builder. */
    PROVENANCE,
    /** Something that Iris text cannot spell, such as a name with a blank. */
    PRINTABLE,
    /** A name out of reach or shadowed here, or a handle that is no field of the open block. */
    REFERENCE,
    /** A handle that is not optional, of a field that a read can leave absent. */
    PRESENCE,
    /** A handle with another value type or number of arrays than its field. */
    HANDLE,
    /** The language rejected the emitted text; {@link #failure} gives its error. */
    LANGUAGE
  }

  /** The check that failed. */
  private final Kind kind;

  /** What went wrong, without the call sites. */
  private final String reason;

  /** The line of the caller's code that made the statement, if one was found. */
  private final @Nullable StackTraceElement callSite;

  /** A second line that the reason speaks of. */
  private final @Nullable StackTraceElement otherCallSite;

  /** The emitted text, once there is one. */
  private final @Nullable String text;

  private BuildException(
      Kind kind,
      String reason,
      @Nullable StackTraceElement callSite,
      @Nullable StackTraceElement otherCallSite,
      @Nullable String text,
      @Nullable IrisException failure) {
    super(message(kind, reason, callSite, otherCallSite, text, failure), failure);
    this.kind = kind;
    this.reason = reason;
    this.callSite = callSite;
    this.otherCallSite = otherCallSite;
    this.text = text;
  }

  static BuildException check(
      Kind kind,
      String reason,
      StackTraceElement callSite,
      @Nullable StackTraceElement otherCallSite) {
    return new BuildException(kind, reason, callSite, otherCallSite, null, null);
  }

  /** The failure of a check of the whole reader spec, whose text is {@code text}. */
  static BuildException result(Kind kind, String reason, StackTraceElement callSite, String text) {
    return new BuildException(kind, reason, callSite, null, text, null);
  }

  static BuildException language(
      IrisException failure, String text, @Nullable StackTraceElement callSite) {
    return new BuildException(
        Kind.LANGUAGE, failure.error().message(), callSite, null, text, failure);
  }

  /**
   * {@return the message: the error code of a {@link Kind#LANGUAGE} failure, the reason, the
   * emitted line if there is one, and the call sites}
   */
  @Override
  public String getMessage() {
    return Objects.requireNonNull(super.getMessage());
  }

  /** {@return the check that failed} */
  public Kind kind() {
    return kind;
  }

  /**
   * {@return the reason, without the error code, the emitted line and the call sites that {@link
   * #getMessage} adds}
   */
  public String reason() {
    return reason;
  }

  /**
   * {@return the line of the caller's code that made the failing statement, or null if no caller is
   * known}
   */
  public @Nullable StackTraceElement callSite() {
    return callSite;
  }

  /**
   * {@return a second line of the caller's code that the reason speaks of, such as the definition
   * that hides a name, or null}
   */
  public @Nullable StackTraceElement otherCallSite() {
    return otherCallSite;
  }

  /** {@return the emitted text, or null if a statement failed before there was one} */
  public @Nullable String text() {
    return text;
  }

  /** {@return the language error, when the language rejected the emitted text, or null} */
  public @Nullable IrisException failure() {
    return getCause() instanceof IrisException failure ? failure : null;
  }

  /** {@return the line of emitted text that the language error points at, or null} */
  public @Nullable String emittedLine() {
    return emittedLine(text, line(failure()));
  }

  /** The line of the emitted text that {@code failure} points at, or 0. */
  static long line(@Nullable IrisException failure) {
    Span span = failure == null ? null : failure.error().specSpan();
    return span == null || !Builder.ORIGIN.equals(span.origin()) ? 0 : span.line();
  }

  private static @Nullable String emittedLine(@Nullable String text, long line) {
    return text == null || line < 1 ? null : text.lines().skip(line - 1).findFirst().orElse(null);
  }

  private static String message(
      Kind kind,
      String reason,
      @Nullable StackTraceElement callSite,
      @Nullable StackTraceElement otherCallSite,
      @Nullable String text,
      @Nullable IrisException failure) {
    StringBuilder out = new StringBuilder();
    if (failure != null) {
      out.append(failure.code().text()).append(": ");
    }
    out.append(kind == Kind.LANGUAGE ? reason : CallSites.escapeControls(reason));
    String line = emittedLine(text, line(failure));
    if (line != null) {
      out.append(String.format("\n%6d | ", line(failure)));
      out.append(CallSites.escapeControls(line));
    }
    if (callSite != null) {
      out.append("\ncall site: ").append(CallSites.escapeControls(callSite.toString()));
    }
    if (otherCallSite != null) {
      out.append("\nother call site: ");
      out.append(CallSites.escapeControls(otherCallSite.toString()));
    }
    return out.toString();
  }
}
