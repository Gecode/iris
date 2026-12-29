package dev.gecode.iris;

import dev.gecode.iris.internal.prepare.Plan;
import dev.gecode.iris.internal.prepare.Prepared;
import dev.gecode.iris.internal.prepare.Preparer;
import dev.gecode.iris.internal.prepare.Shape;
import dev.gecode.iris.internal.prepare.Type;
import dev.gecode.iris.internal.read.Executor;
import dev.gecode.iris.internal.read.InstanceSink;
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
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicReference;
import org.jspecify.annotations.Nullable;

/**
 * A prepared Iris 1.0 reader spec.
 *
 * <p>Parsing prepares the reader spec completely before any input is seen: it checks the encoding
 * and syntax, binds every name, resolves every path and checks types and reader contexts, so every
 * source error comes from {@link #parse}. A spec is immutable and keeps no state between reads, so
 * threads can share it and each read starts afresh.
 *
 * <p>An input is a file of one instance, or of several if the reader spec ends with an {@code
 * instances} statement. A read returns the only instance or the one that a {@link Selector}
 * selects, {@link #readAll(byte[])} returns all of them and {@link #catalog(byte[])} lists them.
 * Each reads the whole file, and an error anywhere fails it. A check that fails in an instance only
 * rejects that instance: a read of another one succeeds, and a catalog shows the rejection.
 *
 * <p>This package reads the whole language except parameters and libraries, including the constants
 * of the intrinsic {@code iris} library. Parsing refuses those forms, which a later task
 * implements, with an {@link UnsupportedOperationException} naming that task.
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

  /** {@return the schema of the data that every read returns, and of each instance} */
  public Schema.RecordSchema schema() {
    return prepared.shape().schema();
  }

  /**
   * Returns the schema of the keys of instances, by which a {@link Selector} can select one.
   *
   * @return an int or string schema, which is optional if an instance can lack its key, or null if
   *     the reader spec declares no key
   */
  public @Nullable Schema keySchema() {
    Plan.Instances instances = prepared.instances();
    Plan.Load key = instances == null ? null : instances.key();
    return switch (key == null ? null : key.type()) {
      case null -> null;
      case Type.Scalar scalar -> scalar.schema();
      case Shape shape -> shape.schema();
    };
  }

  /**
   * Reads an input without an origin that has one instance.
   *
   * @param input the bytes of the input
   * @return the data read
   * @throws IrisException for the first error, or if there are several instances or none
   */
  public Data read(byte[] input) {
    return readOne(input, null, null);
  }

  /**
   * Reads an input that has one instance.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @return the data read
   * @throws IrisException for the first error, or if there are several instances or none
   */
  public Data read(byte[] input, String origin) {
    return readOne(input, origin, null);
  }

  /**
   * Reads an input with parameters that has one instance.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param params the parameters, which must be empty until parameters arrive with a later task
   * @return the data read
   * @throws IrisException for the first error, or if there are several instances or none
   * @throws UnsupportedOperationException if there are parameters
   */
  public Data read(byte[] input, String origin, Params params) {
    requireNoParams(params);
    return readOne(input, origin, null);
  }

  /**
   * Reads an input without an origin that has one instance.
   *
   * @param input the text of the input
   * @return the data read
   * @throws IrisException for the first error, or if there are several instances or none
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Data read(String input) {
    return readOne(encode(input), null, null);
  }

  /**
   * Reads an input that has one instance.
   *
   * @param input the text of the input
   * @param origin the name of the input in errors
   * @return the data read
   * @throws IrisException for the first error, or if there are several instances or none
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Data read(String input, String origin) {
    return readOne(encode(input), origin, null);
  }

  /**
   * Reads a file that has one instance. Its path is the origin of the input.
   *
   * @param input the file
   * @return the data read
   * @throws IrisException for the first error, or if there are several instances or none
   * @throws UncheckedIOException if the file cannot be read
   */
  public Data read(Path input) {
    return readOne(bytes(input), input.toString(), null);
  }

  /**
   * Reads one instance of an input without an origin.
   *
   * @param input the bytes of the input
   * @param selector which instance to read
   * @return the instance
   * @throws IrisException for the first error in the file, if the selector fits no instance or
   *     several, or for the first check that the instance fails
   */
  public Data read(byte[] input, Selector selector) {
    return readOne(input, null, selector);
  }

  /**
   * Reads one instance of an input.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param selector which instance to read
   * @return the instance
   * @throws IrisException for the first error in the file, if the selector fits no instance or
   *     several, or for the first check that the instance fails
   */
  public Data read(byte[] input, String origin, Selector selector) {
    return readOne(input, origin, selector);
  }

  /**
   * Reads one instance of an input with parameters.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param params the parameters, which must be empty until parameters arrive with a later task
   * @param selector which instance to read
   * @return the instance
   * @throws IrisException for the first error in the file, if the selector fits no instance or
   *     several, or for the first check that the instance fails
   * @throws UnsupportedOperationException if there are parameters
   */
  public Data read(byte[] input, String origin, Params params, Selector selector) {
    requireNoParams(params);
    return readOne(input, origin, selector);
  }

  /**
   * Reads one instance of an input without an origin.
   *
   * @param input the text of the input
   * @param selector which instance to read
   * @return the instance
   * @throws IrisException for the first error in the file, if the selector fits no instance or
   *     several, or for the first check that the instance fails
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Data read(String input, Selector selector) {
    return readOne(encode(input), null, selector);
  }

  /**
   * Reads one instance of an input.
   *
   * @param input the text of the input
   * @param origin the name of the input in errors
   * @param selector which instance to read
   * @return the instance
   * @throws IrisException for the first error in the file, if the selector fits no instance or
   *     several, or for the first check that the instance fails
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Data read(String input, String origin, Selector selector) {
    return readOne(encode(input), origin, selector);
  }

  /**
   * Reads one instance of a file. Its path is the origin of the input.
   *
   * @param input the file
   * @param selector which instance to read
   * @return the instance
   * @throws IrisException for the first error in the file, if the selector fits no instance or
   *     several, or for the first check that the instance fails
   * @throws UncheckedIOException if the file cannot be read
   */
  public Data read(Path input, Selector selector) {
    return readOne(bytes(input), input.toString(), selector);
  }

  /**
   * Reads every instance of an input without an origin.
   *
   * @param input the bytes of the input
   * @return the instances in the order of the file
   * @throws IrisException for the first error in the file, or else for the first check that an
   *     instance fails
   */
  public Instances readAll(byte[] input) {
    return readEvery(input, null);
  }

  /**
   * Reads every instance of an input.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @return the instances in the order of the file
   * @throws IrisException for the first error in the file, or else for the first check that an
   *     instance fails
   */
  public Instances readAll(byte[] input, String origin) {
    return readEvery(input, origin);
  }

  /**
   * Reads every instance of an input with parameters.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param params the parameters, which must be empty until parameters arrive with a later task
   * @return the instances in the order of the file
   * @throws IrisException for the first error in the file, or else for the first check that an
   *     instance fails
   * @throws UnsupportedOperationException if there are parameters
   */
  public Instances readAll(byte[] input, String origin, Params params) {
    requireNoParams(params);
    return readEvery(input, origin);
  }

  /**
   * Reads every instance of an input without an origin.
   *
   * @param input the text of the input
   * @return the instances in the order of the file
   * @throws IrisException for the first error in the file, or else for the first check that an
   *     instance fails
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Instances readAll(String input) {
    return readEvery(encode(input), null);
  }

  /**
   * Reads every instance of an input.
   *
   * @param input the text of the input
   * @param origin the name of the input in errors
   * @return the instances in the order of the file
   * @throws IrisException for the first error in the file, or else for the first check that an
   *     instance fails
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Instances readAll(String input, String origin) {
    return readEvery(encode(input), origin);
  }

  /**
   * Reads every instance of a file. Its path is the origin of the input.
   *
   * @param input the file
   * @return the instances in the order of the file
   * @throws IrisException for the first error in the file, or else for the first check that an
   *     instance fails
   * @throws UncheckedIOException if the file cannot be read
   */
  public Instances readAll(Path input) {
    return readEvery(bytes(input), input.toString());
  }

  /**
   * Lists the instances of an input without an origin.
   *
   * @param input the bytes of the input
   * @return the index, key and first failed check of each instance, in the order of the file
   * @throws IrisException for the first error other than a check that an instance fails
   */
  public Catalog catalog(byte[] input) {
    return list(input, null);
  }

  /**
   * Lists the instances of an input.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @return the index, key and first failed check of each instance, in the order of the file
   * @throws IrisException for the first error other than a check that an instance fails
   */
  public Catalog catalog(byte[] input, String origin) {
    return list(input, origin);
  }

  /**
   * Lists the instances of an input with parameters.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param params the parameters, which must be empty until parameters arrive with a later task
   * @return the index, key and first failed check of each instance, in the order of the file
   * @throws IrisException for the first error other than a check that an instance fails
   * @throws UnsupportedOperationException if there are parameters
   */
  public Catalog catalog(byte[] input, String origin, Params params) {
    requireNoParams(params);
    return list(input, origin);
  }

  /**
   * Lists the instances of an input without an origin.
   *
   * @param input the text of the input
   * @return the index, key and first failed check of each instance, in the order of the file
   * @throws IrisException for the first error other than a check that an instance fails
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Catalog catalog(String input) {
    return list(encode(input), null);
  }

  /**
   * Lists the instances of an input.
   *
   * @param input the text of the input
   * @param origin the name of the input in errors
   * @return the index, key and first failed check of each instance, in the order of the file
   * @throws IrisException for the first error other than a check that an instance fails
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Catalog catalog(String input, String origin) {
    return list(encode(input), origin);
  }

  /**
   * Lists the instances of a file. Its path is the origin of the input.
   *
   * @param input the file
   * @return the index, key and first failed check of each instance, in the order of the file
   * @throws IrisException for the first error other than a check that an instance fails
   * @throws UncheckedIOException if the file cannot be read
   */
  public Catalog catalog(Path input) {
    return list(bytes(input), input.toString());
  }

  /** Reads the instance that {@code selector} selects, or the only one if it is null. */
  private Data readOne(byte[] input, @Nullable String origin, @Nullable Selector selector) {
    if (selector != null) {
      Selection.admit(selector, prepared);
    }
    Selection selection = new Selection(selector);
    run(input, origin, selection);
    return new Data(selection.result(), prepared.shape());
  }

  private Instances readEvery(byte[] input, @Nullable String origin) {
    List<Data> records = new ArrayList<>();
    AtomicReference<@Nullable IrisError> rejected = new AtomicReference<>();
    run(
        input,
        origin,
        (index, key, rejection, record) -> {
          if (rejection != null && rejected.compareAndSet(null, rejection)) {
            // The operation fails once the rest of the file is validated.
            records.clear();
          }
          if (rejected.get() == null) {
            records.add(new Data(record.get(), prepared.shape()));
          }
        });
    IrisError first = rejected.get();
    if (first != null) {
      throw new IrisException(first);
    }
    return new Instances(prepared.shape(), records);
  }

  private Catalog list(byte[] input, @Nullable String origin) {
    List<CatalogEntry> entries = new ArrayList<>();
    run(
        input,
        origin,
        (index, key, rejection, record) -> entries.add(new CatalogEntry(index, key, rejection)));
    return new Catalog(entries);
  }

  private void run(byte[] input, @Nullable String origin, InstanceSink sink) {
    Text text = new Text(input, origin);
    LargeStack.run(() -> Executor.run(prepared, text, sink));
  }

  private static byte[] bytes(Path input) {
    try {
      return Files.readAllBytes(input);
    } catch (IOException e) {
      throw unreadable(input, e);
    }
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
