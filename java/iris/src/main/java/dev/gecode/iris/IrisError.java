package dev.gecode.iris;

import dev.gecode.iris.internal.access.CallSites;
import java.io.Serializable;
import java.util.List;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/**
 * A language error, with the members of the Specification's structured error document.
 *
 * <p>The code, its class, the spans, the path, the instance and the context are machine contracts;
 * the message is for people and may change. {@link #toJson} writes the canonical error document,
 * which has every component but the call site.
 *
 * @param code the registered code
 * @param message the diagnostic text, without a location
 * @param specSpan the span in the reader spec, or null if none applies
 * @param inputSpan the span in the input, or null if none applies
 * @param path the result path the error concerns, or null if none applies; an empty path selects
 *     the root
 * @param instance the zero-based instance the error belongs to, or null outside an instance
 * @param context the witnesses around the selected one, outermost first
 * @param callSite the line of the program that made the statement which the error belongs to, if
 *     the reader spec comes from a spec builder and the error has a place in it, or null
 */
public record IrisError(
    ErrorCode code,
    String message,
    @Nullable Span specSpan,
    @Nullable Span inputSpan,
    @Nullable List<PathElement> path,
    @Nullable Long instance,
    List<Witness> context,
    @Nullable StackTraceElement callSite)
    implements Serializable {
  /** Copies the lists, so that the error is immutable. */
  public IrisError {
    Objects.requireNonNull(code);
    Objects.requireNonNull(message);
    path = path == null ? null : List.copyOf(path);
    context = List.copyOf(context);
  }

  /**
   * Creates an error without a call site.
   *
   * @param code the registered code
   * @param message the diagnostic text, without a location
   * @param specSpan the span in the reader spec, or null if none applies
   * @param inputSpan the span in the input, or null if none applies
   * @param path the result path the error concerns, or null if none applies
   * @param instance the zero-based instance the error belongs to, or null outside an instance
   * @param context the witnesses around the selected one, outermost first
   */
  public IrisError(
      ErrorCode code,
      String message,
      @Nullable Span specSpan,
      @Nullable Span inputSpan,
      @Nullable List<PathElement> path,
      @Nullable Long instance,
      List<Witness> context) {
    this(code, message, specSpan, inputSpan, path, instance, context, null);
  }

  /**
   * Returns this error with the call that made the statement at its place in the reader spec, or
   * this error itself if {@code sites} has none.
   */
  IrisError located(CallSites sites) {
    StackTraceElement site = specSpan == null ? null : sites.at(Math.toIntExact(specSpan.line()));
    return site == null
        ? this
        : new IrisError(code, message, specSpan, inputSpan, path, instance, context, site);
  }

  /**
   * A witness of a failed check that encloses or selects the reported one.
   *
   * @param path the result path of the witness
   * @param inputSpan the input span of the witness, or null if it has none
   */
  public record Witness(List<PathElement> path, @Nullable Span inputSpan) implements Serializable {
    /** Copies the path, so that the witness is immutable. */
    public Witness {
      path = List.copyOf(path);
    }
  }

  /** {@return the class of the code} */
  public ErrorClass errorClass() {
    return code.errorClass();
  }

  /** {@return the canonical error document, on one line with its final newline} */
  public String toJson() {
    StringBuilder out = new StringBuilder();
    writeJson(out);
    return out.append('\n').toString();
  }

  /** Appends the canonical error document without a final newline. */
  void writeJson(StringBuilder out) {
    out.append("{\"iris\":\"1.0\",\"code\":\"");
    out.append(code.text()).append("\",\"class\":\"").append(code.errorClass().text());
    out.append("\",\"message\":");
    Json.string(out, message);
    out.append(",\"spec_span\":");
    writeSpan(out, specSpan);
    out.append(",\"input_span\":");
    writeSpan(out, inputSpan);
    out.append(",\"path\":");
    if (path == null) {
      out.append("null");
    } else {
      writePath(out, path);
    }
    out.append(",\"instance\":").append(instance);
    out.append(",\"context\":[");
    for (int k = 0; k < context.size(); k++) {
      Witness witness = context.get(k);
      out.append(k == 0 ? "{\"path\":" : ",{\"path\":");
      writePath(out, witness.path());
      out.append(",\"input_span\":");
      writeSpan(out, witness.inputSpan());
      out.append('}');
    }
    out.append("]}");
  }

  private static void writeSpan(StringBuilder out, @Nullable Span span) {
    if (span == null) {
      out.append("null");
    } else {
      span.writeJson(out);
    }
  }

  private static void writePath(StringBuilder out, List<PathElement> path) {
    out.append('[');
    for (int k = 0; k < path.size(); k++) {
      if (k > 0) {
        out.append(',');
      }
      switch (path.get(k)) {
        case PathElement.Name(String name) -> Json.string(out, name);
        case PathElement.Index(long index) -> out.append(index);
      }
    }
    out.append(']');
  }
}
