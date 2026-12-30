package dev.gecode.iris;

import dev.gecode.iris.internal.access.Access;
import dev.gecode.iris.internal.access.CallSites;
import dev.gecode.iris.internal.prepare.Plan;
import dev.gecode.iris.internal.prepare.Prepared;
import dev.gecode.iris.internal.prepare.Preparer;
import dev.gecode.iris.internal.prepare.Shape;
import dev.gecode.iris.internal.prepare.Type;
import dev.gecode.iris.internal.read.Arguments;
import dev.gecode.iris.internal.read.Executor;
import dev.gecode.iris.internal.read.InstanceSink;
import dev.gecode.iris.internal.read.Storage;
import dev.gecode.iris.internal.read.Work;
import dev.gecode.iris.internal.syntax.Declaration;
import dev.gecode.iris.internal.syntax.LargeStack;
import dev.gecode.iris.internal.syntax.Parser;
import dev.gecode.iris.internal.syntax.Text;
import dev.gecode.iris.internal.syntax.Utf8;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.lang.invoke.MethodHandles;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.Supplier;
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
 * <p>A reader spec can use the constants of each {@link Library} that it is parsed with. The values
 * of its parameters come with {@link ReadOptions}, which also sets the most work an operation may
 * do. Parameters and the selector are checked before the input is looked at.
 *
 * <p>The errors of a reader spec from a spec builder of {@code dev.gecode.iris.build} also name the
 * call that made their statement, {@link IrisError#callSite}, and so do the rejections of a
 * catalog.
 *
 * <p>Parsing and reading run on a shared pool of threads with large stacks, at most one per
 * available processor; further calls wait for a thread. A caller that is interrupted before or
 * while it waits throws {@link java.util.concurrent.CancellationException} with its interrupt
 * status set, and its work stops. A reader spec whose readers or expressions stand inside more than
 * 256 levels is a resource stop, which parsing reports as a {@link ResourceStopException}.
 */
public final class Spec {
  static {
    Access.grant((text, origin, libraries, sites) ->
        prepare(Unicode.encodeSource(text, origin), origin, libraries, sites));
  }

  private final Prepared prepared;

  /** The calls that made the statements, for a reader spec from a spec builder. */
  private final CallSites sites;

  private Spec(Prepared prepared, CallSites sites) {
    this.prepared = prepared;
    this.sites = sites;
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
   * @throws ResourceStopException if the reader spec nests too deep or expands to too many readers
   */
  public static Spec parse(byte[] source) {
    return prepare(source.clone(), null, List.of(), CallSites.NONE);
  }

  /**
   * Parses and prepares a reader spec.
   *
   * @param source the UTF-8 bytes of the reader spec
   * @param origin the name of the reader spec in errors
   * @return the prepared reader spec
   * @throws IrisException for the first source error
   * @throws ResourceStopException if the reader spec nests too deep or expands to too many readers
   */
  public static Spec parse(byte[] source, String origin) {
    return prepare(source.clone(), origin, List.of(), CallSites.NONE);
  }

  /**
   * Parses and prepares a reader spec without an origin.
   *
   * @param source the text of the reader spec
   * @return the prepared reader spec
   * @throws IrisException for the first source error, which for an unpaired surrogate is the
   *     encoding error at its UTF-8 offset
   * @throws ResourceStopException if the reader spec nests too deep or expands to too many readers
   */
  public static Spec parse(String source) {
    return prepare(Unicode.encodeSource(source, null), null, List.of(), CallSites.NONE);
  }

  /**
   * Parses and prepares a reader spec.
   *
   * @param source the text of the reader spec
   * @param origin the name of the reader spec in errors
   * @return the prepared reader spec
   * @throws IrisException for the first source error, which for an unpaired surrogate is the
   *     encoding error at its UTF-8 offset
   * @throws ResourceStopException if the reader spec nests too deep or expands to too many readers
   */
  public static Spec parse(String source, String origin) {
    return prepare(Unicode.encodeSource(source, origin), origin, List.of(), CallSites.NONE);
  }

  /**
   * Parses and prepares a reader spec with libraries.
   *
   * @param source the UTF-8 bytes of the reader spec
   * @param origin the name of the reader spec in errors
   * @param libraries the libraries whose constants it can use
   * @return the prepared reader spec
   * @throws IrisException for the first source error; one in the syntax of the reader spec comes
   *     before a library that cannot be registered, and that before the others
   * @throws ResourceStopException if the reader spec nests too deep or expands to too many readers
   */
  public static Spec parse(byte[] source, String origin, List<Library> libraries) {
    return prepare(source.clone(), origin, libraries, CallSites.NONE);
  }

  /**
   * Parses and prepares a reader spec with libraries.
   *
   * @param source the text of the reader spec
   * @param origin the name of the reader spec in errors
   * @param libraries the libraries whose constants it can use
   * @return the prepared reader spec
   * @throws IrisException for the first source error; one in the syntax of the reader spec comes
   *     before a library that cannot be registered, and that before the others
   * @throws ResourceStopException if the reader spec nests too deep or expands to too many readers
   */
  public static Spec parse(String source, String origin, List<Library> libraries) {
    return prepare(Unicode.encodeSource(source, origin), origin, libraries, CallSites.NONE);
  }

  private static Spec prepare(
      byte[] source, @Nullable String origin, List<Library> libraries, CallSites sites) {
    Text spec = new Text(source, origin);
    int invalid = Utf8.firstInvalid(source);
    if (invalid >= 0) {
      throw Unicode.invalidSource(
          spec, invalid, invalid + Utf8.invalidLength(source, invalid, source.length));
    }
    List<Declaration> declarations = libraries.stream().map(Library::declared).toList();
    return LargeStack.call(
        () -> new Spec(Preparer.prepare(spec, Parser.parse(spec), declarations), sites));
  }

  /**
   * {@return the text of this reader spec: the one that {@link #parse(String)} was given, or that a
   * spec builder printed}
   */
  public String source() {
    return new String(prepared.spec().bytes(), StandardCharsets.UTF_8);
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
    return readOne(() -> input, null, null, ReadOptions.of());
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
    return readOne(() -> input, origin, null, ReadOptions.of());
  }

  /**
   * Reads an input that has one instance.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param options the parameters and the most work
   * @return the data read
   * @throws IrisException for the first error, or if there are several instances or none
   * @throws ResourceStopException if the operation needs more than its maximum work
   */
  public Data read(byte[] input, String origin, ReadOptions options) {
    return readOne(() -> input, origin, null, options);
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
    byte[] bytes = encode(input);
    return readOne(() -> bytes, null, null, ReadOptions.of());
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
    byte[] bytes = encode(input);
    return readOne(() -> bytes, origin, null, ReadOptions.of());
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
    return readOne(() -> bytes(input), input.toString(), null, ReadOptions.of());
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
    return readOne(() -> input, null, selector, ReadOptions.of());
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
    return readOne(() -> input, origin, selector, ReadOptions.of());
  }

  /**
   * Reads one instance of an input.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param selector which instance to read
   * @param options the parameters and the most work
   * @return the instance
   * @throws IrisException for the first error in the file, if the selector fits no instance or
   *     several, or for the first check that the instance fails
   * @throws ResourceStopException if the operation needs more than its maximum work
   */
  public Data read(byte[] input, String origin, Selector selector, ReadOptions options) {
    return readOne(() -> input, origin, selector, options);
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
    byte[] bytes = encode(input);
    return readOne(() -> bytes, null, selector, ReadOptions.of());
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
    byte[] bytes = encode(input);
    return readOne(() -> bytes, origin, selector, ReadOptions.of());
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
    return readOne(() -> bytes(input), input.toString(), selector, ReadOptions.of());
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
    return readEvery(() -> input, null, ReadOptions.of());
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
    return readEvery(() -> input, origin, ReadOptions.of());
  }

  /**
   * Reads every instance of an input.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param options the parameters and the most work
   * @return the instances in the order of the file
   * @throws IrisException for the first error in the file, or else for the first check that an
   *     instance fails
   * @throws ResourceStopException if the operation needs more than its maximum work
   */
  public Instances readAll(byte[] input, String origin, ReadOptions options) {
    return readEvery(() -> input, origin, options);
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
    byte[] bytes = encode(input);
    return readEvery(() -> bytes, null, ReadOptions.of());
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
    byte[] bytes = encode(input);
    return readEvery(() -> bytes, origin, ReadOptions.of());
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
    return readEvery(() -> bytes(input), input.toString(), ReadOptions.of());
  }

  /**
   * Lists the instances of an input without an origin.
   *
   * @param input the bytes of the input
   * @return the index, key and first failed check of each instance, in the order of the file
   * @throws IrisException for the first error other than a check that an instance fails
   */
  public Catalog catalog(byte[] input) {
    return list(() -> input, null, ReadOptions.of());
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
    return list(() -> input, origin, ReadOptions.of());
  }

  /**
   * Lists the instances of an input.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param options the parameters and the most work
   * @return the index, key and first failed check of each instance, in the order of the file
   * @throws IrisException for the first error other than a check that an instance fails
   * @throws ResourceStopException if the operation needs more than its maximum work
   */
  public Catalog catalog(byte[] input, String origin, ReadOptions options) {
    return list(() -> input, origin, options);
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
    byte[] bytes = encode(input);
    return list(() -> bytes, null, ReadOptions.of());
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
    byte[] bytes = encode(input);
    return list(() -> bytes, origin, ReadOptions.of());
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
    return list(() -> bytes(input), input.toString(), ReadOptions.of());
  }

  /**
   * Reads a file that has one instance. Its path is the origin of the input.
   *
   * <p>The parameters are checked before the file is opened.
   *
   * @param input the file
   * @param options the parameters and the most work
   * @return the data read
   * @throws IrisException for the first error, or if there are several instances or none
   * @throws ResourceStopException if the operation needs more than its maximum work
   * @throws UncheckedIOException if the file cannot be read
   */
  public Data read(Path input, ReadOptions options) {
    return readOne(() -> bytes(input), input.toString(), null, options);
  }

  /**
   * Reads one instance of a file. Its path is the origin of the input.
   *
   * <p>The parameters and the selector are checked before the file is opened.
   *
   * @param input the file
   * @param selector which instance to read
   * @param options the parameters and the most work
   * @return the instance
   * @throws IrisException for the first error in the file, if the selector fits no instance or
   *     several, or for the first check that the instance fails
   * @throws ResourceStopException if the operation needs more than its maximum work
   * @throws UncheckedIOException if the file cannot be read
   */
  public Data read(Path input, Selector selector, ReadOptions options) {
    return readOne(() -> bytes(input), input.toString(), selector, options);
  }

  /**
   * Reads every instance of a file. Its path is the origin of the input.
   *
   * <p>The parameters are checked before the file is opened.
   *
   * @param input the file
   * @param options the parameters and the most work
   * @return the instances in the order of the file
   * @throws IrisException for the first error in the file, or else for the first check that an
   *     instance fails
   * @throws ResourceStopException if the operation needs more than its maximum work
   * @throws UncheckedIOException if the file cannot be read
   */
  public Instances readAll(Path input, ReadOptions options) {
    return readEvery(() -> bytes(input), input.toString(), options);
  }

  /**
   * Lists the instances of a file. Its path is the origin of the input.
   *
   * <p>The parameters are checked before the file is opened.
   *
   * @param input the file
   * @param options the parameters and the most work
   * @return the index, key and first failed check of each instance, in the order of the file
   * @throws IrisException for the first error other than a check that an instance fails
   * @throws ResourceStopException if the operation needs more than its maximum work
   * @throws UncheckedIOException if the file cannot be read
   */
  public Catalog catalog(Path input, ReadOptions options) {
    return list(() -> bytes(input), input.toString(), options);
  }

  /**
   * Makes a reader into records of {@code type}, which checks its components once, here.
   *
   * <p>A component reads the field of its own name, or the one at the path that {@link FieldPath}
   * gives. Its type is what the field reads as:
   *
   * <ul>
   *   <li>{@code long}, {@link java.math.BigInteger}, {@code double}, {@code boolean} or {@link
   *       String} for a scalar, where the boxed types fit as well as the primitive ones;
   *   <li>another record class for a record, whose components read its fields in the same way;
   *   <li>{@code List<T>} for an array whose elements read as {@code T}, except {@code long[]} and
   *       {@code double[]} for one of numbers. A path through an array gives an array too, so the
   *       component of {@code jobs.steps.machine} can be a {@code List<long[]>};
   *   <li>{@link Value.MatrixValue} for a matrix and {@link Value.VariantValue} for a choice; and
   *   <li>for any field at the end of a path {@link Value}, or its form such as {@link
   *       Value.RecordValue}.
   * </ul>
   *
   * <p>A field or an element that may be absent needs a reference type annotated {@code Nullable},
   * and reads as null when it is absent.
   *
   * @param <R> the record type
   * @param type the record class
   * @param lookup a lookup that can access the canonical constructor of the record and of those in
   *     its components, such as {@code MethodHandles.lookup()} of a class that can call them
   * @return the reader
   * @throws IllegalArgumentException if a component names no field or has a type that its field
   *     does not read as, or if the lookup cannot access a constructor
   */
  public <R extends Record> RecordReader<R> reader(Class<R> type, MethodHandles.Lookup lookup) {
    return RecordReader.create(this, type, lookup);
  }

  /** Reads the instance that {@code selector} selects, or the only one if it is null. */
  private Data readOne(
      Supplier<byte[]> input,
      @Nullable String origin,
      @Nullable Selector selector,
      ReadOptions options) {
    Selection selection = new Selection(selector);
    Work left = run(input, origin, selector, options, selection);
    try {
      return new Data(selection.result(), prepared.shape(), left);
    } catch (IrisException failure) {
      throw failure.located(sites);
    }
  }

  private Instances readEvery(
      Supplier<byte[]> input, @Nullable String origin, ReadOptions options) {
    List<Storage> records = new ArrayList<>();
    AtomicReference<@Nullable IrisError> rejected = new AtomicReference<>();
    Work left =
        run(
            input,
            origin,
            null,
            options,
            (index, key, rejection, record) -> {
              if (rejection != null && rejected.compareAndSet(null, rejection)) {
                // The operation fails once the rest of the file is validated.
                records.clear();
              }
              if (rejected.get() == null) {
                records.add(record.get());
              }
            });
    IrisError first = rejected.get();
    if (first != null) {
      throw new IrisException(first).located(sites);
    }
    Shape.RecordShape shape = prepared.shape();
    return new Instances(
        shape, records.stream().map(record -> new Data(record, shape, left)).toList(), left);
  }

  private Catalog list(Supplier<byte[]> input, @Nullable String origin, ReadOptions options) {
    List<CatalogEntry> entries = new ArrayList<>();
    run(
        input,
        origin,
        null,
        options,
        (index, key, rejection, record) ->
            entries.add(
                new CatalogEntry(index, key, rejection == null ? null : rejection.located(sites))));
    return new Catalog(entries);
  }

  /**
   * Admits the parameters and the selector, if there is one, and only then opens and reads the
   * input.
   *
   * @return the work left
   */
  private Work run(
      Supplier<byte[]> input,
      @Nullable String origin,
      @Nullable Selector selector,
      ReadOptions options,
      InstanceSink sink) {
    try {
      return execute(input, origin, selector, options, sink);
    } catch (IrisException failure) {
      throw failure.located(sites);
    }
  }

  private Work execute(
      Supplier<byte[]> input,
      @Nullable String origin,
      @Nullable Selector selector,
      ReadOptions options,
      InstanceSink sink) {
    Map<String, String> values = options.params().values();
    Executor.requireKnown(prepared, values);
    if (selector != null) {
      Selection.admit(selector, prepared);
    }
    Work work = new Work(options.maxWork());
    Arguments arguments =
        prepared.parameters().isEmpty()
            ? Executor.admit(prepared, values, work)
            : LargeStack.call(() -> Executor.admit(prepared, values, work));
    Text text = new Text(input.get(), origin);
    LargeStack.run(() -> Executor.run(prepared, text, arguments, work, sink));
    return work;
  }

  private static byte[] bytes(Path input) {
    try {
      return Files.readAllBytes(input);
    } catch (IOException e) {
      throw unreadable(input, e);
    }
  }

  private static byte[] encode(String input) {
    Unicode.requireText(input);
    return input.getBytes(StandardCharsets.UTF_8);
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
