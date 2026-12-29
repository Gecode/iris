package dev.gecode.iris;

import dev.gecode.iris.internal.prepare.Prepared;
import dev.gecode.iris.internal.prepare.Preparer;
import dev.gecode.iris.internal.read.Executor;
import dev.gecode.iris.internal.syntax.LargeStack;
import dev.gecode.iris.internal.syntax.Parser;
import dev.gecode.iris.internal.syntax.Region;
import dev.gecode.iris.internal.syntax.Step;
import dev.gecode.iris.internal.syntax.Text;
import dev.gecode.iris.internal.syntax.Utf8;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * A prepared Iris 1.0 reader spec.
 *
 * <p>Parsing prepares the reader spec completely before any input is seen: it checks the encoding
 * and syntax, binds every name, resolves every path and checks types and reader contexts, so every
 * source error comes from {@link #parse}. A spec is immutable and keeps no state between reads, so
 * threads can share it and each read starts afresh.
 *
 * <p>This package reads the subset of the language that the opening job shop, DIMACS CNF, PSPLIB,
 * QAPLIB, tours with time windows, Nonogram, DIMACS colouring, TSPLIB and CVRPLIB need: int,
 * adjusted int, decimal, float and string scalars, blocks, bounded lines and line patterns,
 * conditional readers, counted, open, terminated and keyed arrays, full and packed matrices,
 * sections with labels, optional, repeated and keyed arms and defaults, the input settings, named
 * readers, discarded reads, local, computed and absent values, checked int and float arithmetic and
 * the aggregates. Parsing refuses any other form, which a later task implements, with an {@link
 * UnsupportedOperationException} naming that task.
 *
 * <p>Parsing and reading run on a shared pool of threads with large stacks, at most one per
 * available processor; further calls wait for a thread. A caller that is interrupted before or
 * while it waits throws {@link java.util.concurrent.CancellationException} with its interrupt
 * status set, and its work stops. A reader spec that nests readers, blocks or expressions more than
 * 256 deep is a resource stop, which parsing reports as an {@link IllegalStateException}.
 */
public final class Spec {
  private final Prepared prepared;

  private Spec(Prepared prepared) {
    this.prepared = prepared;
  }

  /**
   * Returns the one language version this package reads.
   *
   * @return the supported language version
   */
  public static String languageVersion() {
    return "1.0";
  }

  /**
   * Parses and prepares a reader spec without an origin.
   *
   * @param source the UTF-8 bytes of the reader spec
   * @return the prepared reader spec
   * @throws IrisException for the first source error
   * @throws UnsupportedOperationException for a form that a later task implements
   */
  public static Spec parse(byte[] source) {
    return prepare(source.clone(), null);
  }

  /**
   * Parses and prepares a reader spec.
   *
   * @param source the UTF-8 bytes of the reader spec
   * @param origin the name of the reader spec in errors
   * @return the prepared reader spec
   * @throws IrisException for the first source error
   * @throws UnsupportedOperationException for a form that a later task implements
   */
  public static Spec parse(byte[] source, String origin) {
    return prepare(source.clone(), origin);
  }

  /**
   * Parses and prepares a reader spec without an origin.
   *
   * @param source the text of the reader spec
   * @return the prepared reader spec
   * @throws IrisException for the first source error, which for an unpaired surrogate is the
   *     encoding error at its UTF-8 offset
   * @throws UnsupportedOperationException for a form that a later task implements
   */
  public static Spec parse(String source) {
    return parseText(source, null);
  }

  /**
   * Parses and prepares a reader spec.
   *
   * @param source the text of the reader spec
   * @param origin the name of the reader spec in errors
   * @return the prepared reader spec
   * @throws IrisException for the first source error, which for an unpaired surrogate is the
   *     encoding error at its UTF-8 offset
   * @throws UnsupportedOperationException for a form that a later task implements
   */
  public static Spec parse(String source, String origin) {
    return parseText(source, origin);
  }

  private static Spec parseText(String source, @Nullable String origin) {
    int surrogate = firstUnpairedSurrogate(source);
    if (surrogate >= 0) {
      byte[] prefix = source.substring(0, surrogate).getBytes(StandardCharsets.UTF_8);
      throw invalidUtf8(new Text(prefix, origin), prefix.length, prefix.length + 1);
    }
    return prepare(source.getBytes(StandardCharsets.UTF_8), origin);
  }

  private static Spec prepare(byte[] source, @Nullable String origin) {
    Text spec = new Text(source, origin);
    int invalid = Utf8.firstInvalid(source);
    if (invalid >= 0) {
      throw invalidUtf8(
          spec, invalid, invalid + Utf8.invalidLength(source, invalid, source.length));
    }
    return LargeStack.call(() -> new Spec(Preparer.prepare(spec, Parser.parse(spec))));
  }

  private static IrisException invalidUtf8(Text spec, int start, int end) {
    return new IrisException(
        new IrisError(
            ErrorCode.E_SPEC_UTF8,
            "the reader spec is not valid UTF-8",
            spec.span(start, end),
            null,
            null,
            null,
            List.of()));
  }

  /** {@return the schema of the data that every read returns} */
  public Schema.RecordSchema schema() {
    return prepared.shape().schema();
  }

  /**
   * Reads an input without an origin.
   *
   * @param input the bytes of the input
   * @return the data read
   * @throws IrisException for the first error
   */
  public Data read(byte[] input) {
    return run(input, null);
  }

  /**
   * Reads an input.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @return the data read
   * @throws IrisException for the first error
   */
  public Data read(byte[] input, String origin) {
    return run(input, origin);
  }

  /**
   * Reads an input with parameters.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param params the parameters, which must be empty until parameters arrive with a later task
   * @return the data read
   * @throws IrisException for the first error
   * @throws UnsupportedOperationException if there are parameters
   */
  public Data read(byte[] input, String origin, Params params) {
    requireNoParams(params);
    return run(input, origin);
  }

  /**
   * Reads an input without an origin.
   *
   * @param input the text of the input
   * @return the data read
   * @throws IrisException for the first error
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Data read(String input) {
    return run(encode(input), null);
  }

  /**
   * Reads an input.
   *
   * @param input the text of the input
   * @param origin the name of the input in errors
   * @return the data read
   * @throws IrisException for the first error
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Data read(String input, String origin) {
    return run(encode(input), origin);
  }

  /**
   * Reads a file. Its path is the origin of the input.
   *
   * @param input the file
   * @return the data read
   * @throws IrisException for the first error
   * @throws UncheckedIOException if the file cannot be read
   */
  public Data read(Path input) {
    byte[] bytes;
    try {
      bytes = Files.readAllBytes(input);
    } catch (IOException e) {
      throw unreadable(input, e);
    }
    return run(bytes, input.toString());
  }

  private Data run(byte[] input, @Nullable String origin) {
    Text text = new Text(input, origin);
    return new Data(LargeStack.call(() -> Executor.run(prepared, text)), prepared.shape());
  }

  private static void requireNoParams(Params params) {
    if (!params.values().isEmpty()) {
      throw Step.SEVEN.refuse("reading with parameters", new Region(0, 0));
    }
  }

  private static byte[] encode(String input) {
    int surrogate = firstUnpairedSurrogate(input);
    if (surrogate >= 0) {
      throw new IllegalArgumentException("unpaired surrogate at index " + surrogate);
    }
    return input.getBytes(StandardCharsets.UTF_8);
  }

  /** Returns the index of the first surrogate in {@code text} without its pair, or -1. */
  private static int firstUnpairedSurrogate(String text) {
    int index = 0;
    while (index < text.length()) {
      int codePoint = text.codePointAt(index);
      if (codePoint >= Character.MIN_SURROGATE && codePoint <= Character.MAX_SURROGATE) {
        return index;
      }
      index += Character.charCount(codePoint);
    }
    return -1;
  }

  /**
   * Wraps the failure to read a file in an exception whose message starts with the path, which not
   * every {@link IOException} names: reading a directory, for one, reports only "Is a directory".
   */
  private static UncheckedIOException unreadable(Path input, IOException e) {
    String message = e.getMessage();
    String reason =
        message == null || message.equals(input.toString())
            ? e.getClass().getSimpleName()
            : message;
    return new UncheckedIOException(input + ": " + reason, e);
  }
}
