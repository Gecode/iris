package dev.gecode.iris;

import dev.gecode.iris.internal.access.Access;
import dev.gecode.iris.internal.access.CallSites;
import dev.gecode.iris.internal.read.Interpreter;
import dev.gecode.iris.internal.read.Stored;
import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.LargeStack;
import dev.gecode.iris.internal.syntax.Lexer;
import dev.gecode.iris.internal.syntax.OutputEntries;
import dev.gecode.iris.internal.syntax.Parser;
import dev.gecode.iris.internal.syntax.Resolution;
import dev.gecode.iris.internal.syntax.Resolver;
import dev.gecode.iris.internal.syntax.SpecErrors;
import dev.gecode.iris.internal.syntax.Utf8;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.lang.invoke.MethodHandles;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.SequencedMap;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/**
 * A parsed reader spec, checked against every parse-time rule of the Specification.
 *
 * <p>A spec is immutable, so threads can share it.
 *
 * <p>Parsing, reading and cataloging run on a shared pool of threads with large stacks, at most one
 * per available processor; further calls wait for a thread. A caller that is interrupted before or
 * while it waits throws {@link java.util.concurrent.CancellationException} with its interrupt
 * status set, and its work stops.
 */
public final class Spec {
  static {
    Access.grant(
        new Access.Grants() {
          @Override
          public IrisException failure(IrisError error, int ownerLine) {
            return IrisException.owned(error, ownerLine);
          }

          @Override
          public int ownerLine(IrisException failure) {
            return failure.ownerLine();
          }

          @Override
          public Spec parse(String text, String origin, CallSites sites) {
            return parseBuilt(text, origin, sites);
          }

          @Override
          public CallSites callSites(Spec spec) {
            return spec.callSites;
          }
        });
  }

  private final Parsed parsed;
  private final @Nullable String origin;

  /** The call site of each line, for a reader spec from a spec builder. */
  private final CallSites callSites;

  private Spec(Parsed parsed, @Nullable String origin, CallSites callSites) {
    this.parsed = parsed;
    this.origin = origin;
    this.callSites = callSites;
  }

  private record Parsed(Ast.Program program, Resolution resolution) {}

  /**
   * Returns the one language version this package reads. All parsing, reading, cataloging and spec
   * builders use this version.
   *
   * @return the supported language version
   */
  public static String languageVersion() {
    return "0.1";
  }

  /**
   * Parses a reader spec without an origin.
   *
   * @param source the UTF-8 bytes of the reader spec
   * @return the parsed reader spec
   * @throws IrisException for the first parse-time error
   */
  public static Spec parse(byte[] source) {
    return parseBytes(source, null, CallSites.NONE);
  }

  /**
   * Parses a reader spec.
   *
   * @param source the UTF-8 bytes of the reader spec
   * @param origin the name of the source in errors
   * @return the parsed reader spec
   * @throws IrisException for the first parse-time error
   */
  public static Spec parse(byte[] source, String origin) {
    return parseBytes(source, origin, CallSites.NONE);
  }

  /**
   * Parses a reader spec without an origin.
   *
   * @param source the text of the reader spec
   * @return the parsed reader spec
   * @throws IrisException for the first parse-time error
   */
  public static Spec parse(String source) {
    return parseText(source, null, CallSites.NONE);
  }

  /**
   * Parses a reader spec.
   *
   * @param source the text of the reader spec
   * @param origin the name of the source in errors
   * @return the parsed reader spec
   * @throws IrisException for the first parse-time error
   */
  public static Spec parse(String source, String origin) {
    return parseText(source, origin, CallSites.NONE);
  }

  private static Spec parseBytes(byte[] source, @Nullable String origin, CallSites sites) {
    int invalid = Utf8.firstInvalid(source);
    if (invalid >= 0) {
      throw SpecErrors.invalidUtf8(source, invalid, origin);
    }
    return new Spec(LargeStack.call(() -> parseValid(source, origin)), origin, sites);
  }

  /**
   * Parses the text of a spec builder and keeps the call sites of its lines. A parse error names
   * the call site of its statement.
   */
  private static Spec parseBuilt(String text, String origin, CallSites sites) {
    try {
      return parseText(text, origin, sites);
    } catch (IrisException failure) {
      throw failure.located(sites);
    }
  }

  private static Parsed parseValid(byte[] source, @Nullable String origin) {
    Ast.Program program = Parser.parse(Lexer.lex(source, origin), origin);
    return new Parsed(program, Resolver.resolve(program, origin));
  }

  /** {@return the tree of the reader spec, for the tests of this package} */
  Ast.Program program() {
    return parsed.program();
  }

  /** {@return the name of the format that the reader spec reads, or null if it names none} */
  public @Nullable String format() {
    return parsed.program().format();
  }

  /**
   * Reads an input without an origin or parameters.
   *
   * @param input the bytes of the input
   * @return the data read
   * @throws IrisException for the first error
   */
  public Data read(byte[] input) {
    return readBytes(input, null, Params.of());
  }

  /**
   * Reads an input without parameters.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @return the data read
   * @throws IrisException for the first error
   */
  public Data read(byte[] input, String origin) {
    return readBytes(input, origin, Params.of());
  }

  /**
   * Reads an input.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param params the parameters
   * @return the data read
   * @throws IrisException for the first error
   */
  public Data read(byte[] input, String origin, Params params) {
    return readBytes(input, origin, params);
  }

  /**
   * Reads an input without an origin or parameters.
   *
   * @param input the text of the input
   * @return the data read
   * @throws IrisException for the first error
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Data read(String input) {
    return readBytes(encode(input), null, Params.of());
  }

  /**
   * Reads an input without parameters.
   *
   * @param input the text of the input
   * @param origin the name of the input in errors
   * @return the data read
   * @throws IrisException for the first error
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Data read(String input, String origin) {
    return readBytes(encode(input), origin, Params.of());
  }

  /**
   * Reads an input.
   *
   * @param input the text of the input
   * @param origin the name of the input in errors
   * @param params the parameters
   * @return the data read
   * @throws IrisException for the first error
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Data read(String input, String origin, Params params) {
    return readBytes(encode(input), origin, params);
  }

  /**
   * Reads a file without parameters. Its path is the origin of the input.
   *
   * @param input the file
   * @return the data read
   * @throws IrisException for the first error
   * @throws UncheckedIOException if the file cannot be read
   */
  public Data read(Path input) {
    return read(input, Params.of());
  }

  /**
   * Reads a file. Its path is the origin of the input.
   *
   * @param input the file
   * @param params the parameters
   * @return the data read
   * @throws IrisException for the first error
   * @throws UncheckedIOException if the file cannot be read
   */
  public Data read(Path input, Params params) {
    try {
      return readBytes(Files.readAllBytes(input), input.toString(), params);
    } catch (IOException e) {
      throw unreadable(input, e);
    }
  }

  /**
   * Lists the instances of an input without an origin or parameters (§9.6). The data has the entry
   * {@code instances} with their number, {@code name} with their names if all have one, and {@code
   * failed} with the first rejection of each if any has one.
   *
   * @param input the bytes of the input
   * @return the catalog
   * @throws IrisException for the first error that is not a rejection in an instance
   */
  public Data catalog(byte[] input) {
    return catalogBytes(input, null, Params.of());
  }

  /**
   * Lists the instances of an input without parameters, as {@link #catalog(byte[])} says.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @return the catalog
   * @throws IrisException for the first error that is not a rejection in an instance
   */
  public Data catalog(byte[] input, String origin) {
    return catalogBytes(input, origin, Params.of());
  }

  /**
   * Lists the instances of an input, as {@link #catalog(byte[])} says.
   *
   * @param input the bytes of the input
   * @param origin the name of the input in errors
   * @param params the parameters
   * @return the catalog
   * @throws IrisException for the first error that is not a rejection in an instance
   */
  public Data catalog(byte[] input, String origin, Params params) {
    return catalogBytes(input, origin, params);
  }

  /**
   * Lists the instances of an input without an origin or parameters, as {@link #catalog(byte[])}
   * says.
   *
   * @param input the text of the input
   * @return the catalog
   * @throws IrisException for the first error that is not a rejection in an instance
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Data catalog(String input) {
    return catalogBytes(encode(input), null, Params.of());
  }

  /**
   * Lists the instances of an input without parameters, as {@link #catalog(byte[])} says.
   *
   * @param input the text of the input
   * @param origin the name of the input in errors
   * @return the catalog
   * @throws IrisException for the first error that is not a rejection in an instance
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Data catalog(String input, String origin) {
    return catalogBytes(encode(input), origin, Params.of());
  }

  /**
   * Lists the instances of an input, as {@link #catalog(byte[])} says.
   *
   * @param input the text of the input
   * @param origin the name of the input in errors
   * @param params the parameters
   * @return the catalog
   * @throws IrisException for the first error that is not a rejection in an instance
   * @throws IllegalArgumentException if the text has an unpaired surrogate, which has no UTF-8 form
   */
  public Data catalog(String input, String origin, Params params) {
    return catalogBytes(encode(input), origin, params);
  }

  /**
   * Lists the instances of a file without parameters, as {@link #catalog(byte[])} says. Its path is
   * the origin of the input.
   *
   * @param input the file
   * @return the catalog
   * @throws IrisException for the first error that is not a rejection in an instance
   * @throws UncheckedIOException if the file cannot be read
   */
  public Data catalog(Path input) {
    return catalog(input, Params.of());
  }

  /**
   * Lists the instances of a file, as {@link #catalog(byte[])} says. Its path is the origin of the
   * input.
   *
   * @param input the file
   * @param params the parameters
   * @return the catalog
   * @throws IrisException for the first error that is not a rejection in an instance
   * @throws UncheckedIOException if the file cannot be read
   */
  public Data catalog(Path input, Params params) {
    try {
      return catalogBytes(Files.readAllBytes(input), input.toString(), params);
    } catch (IOException e) {
      throw unreadable(input, e);
    }
  }

  /**
   * Makes a reader of data into records of {@code type}, after checking every component against the
   * entries that a read can produce, so that a mismatch fails here rather than in a read.
   *
   * <p>A component reads the entry of its own name, spelled exactly as the component is, or the
   * entry that its {@link Entry} annotation names. Entries without a component are left out. A
   * component's type must be what a typed handle of the entry reads:
   *
   * <ul>
   *   <li>at depth 0, {@code long} or {@code Long} for {@code int}, {@code double} or {@code
   *       Double} for {@code float}, {@code String} for {@code string}, and {@code Number} for
   *       {@code num}, whose values are int or float as the data decides;
   *   <li>at depth 1, {@code long[]}, {@code double[]}, {@code List<String>} or {@code
   *       List<Number>};
   *   <li>at each further depth, a {@code List} of the type one depth less, as in {@code
   *       List<long[]>};
   *   <li>at any value type and depth, {@link Value}, which an entry with no single value type and
   *       depth needs, such as a parameter without a default.
   * </ul>
   *
   * <p>An entry that a read may leave out needs a reference type annotated {@code @Nullable}, as in
   * {@code @Nullable String name}, and reads as null when it is absent. JSpecify's annotation does,
   * and so does any other named {@code Nullable} that the class file keeps for run time.
   *
   * <p>The reader constructs records through their canonical constructor, which {@code lookup}
   * finds, so the record's module need not open its package. Pass {@code MethodHandles.lookup()}
   * from code that can access the constructor. A method handle can pass at most 253 parameter
   * slots, where a {@code long} or {@code double} takes two, so a record whose components take 254,
   * the most a constructor can take, is constructed through {@link
   * java.lang.reflect.Constructor#newInstance} as the lookup class calls it, after the checks that
   * a method handle's lookup makes, which needs a lookup with original access, as {@code
   * MethodHandles.lookup()} has.
   *
   * @param <R> the record type
   * @param type the record class
   * @param lookup a lookup that can access the canonical constructor of {@code type}
   * @return the reader
   * @throws IllegalArgumentException if {@code type} is not a record class, if a component names an
   *     entry that no read produces or has a type that does not fit its entry, if {@code lookup}
   *     cannot access the canonical constructor, or if the components take 254 parameter slots and
   *     {@code lookup} lacks original access
   */
  public <R extends Record> RecordReader<R> reader(Class<R> type, MethodHandles.Lookup lookup) {
    return RecordReader.create(
        this,
        type,
        lookup,
        LargeStack.call(() -> OutputEntries.of(parsed.program(), parsed.resolution())));
  }

  private Data readBytes(byte[] input, @Nullable String inputOrigin, Params params) {
    return interpret(input, inputOrigin, params, Interpreter::run);
  }

  private Data catalogBytes(byte[] input, @Nullable String inputOrigin, Params params) {
    return interpret(input, inputOrigin, params, Interpreter::catalog);
  }

  private Data interpret(
      byte[] input,
      @Nullable String inputOrigin,
      Params params,
      Function<Interpreter, SequencedMap<String, Stored>> operation) {
    Interpreter interpreter =
        new Interpreter(
            parsed.program(), parsed.resolution(), origin, input, inputOrigin, params.values());
    try {
      return new Data(LargeStack.call(() -> operation.apply(interpreter)));
    } catch (IrisException failure) {
      throw failure.located(callSites);
    }
  }

  private static byte[] encode(String input) {
    int surrogate = firstUnpairedSurrogate(input);
    if (surrogate >= 0) {
      throw new IllegalArgumentException("unpaired surrogate at index " + surrogate);
    }
    return input.getBytes(StandardCharsets.UTF_8);
  }

  /**
   * Parses text whose encoding would hide an unpaired surrogate: {@link String#getBytes} replaces
   * one with {@code ?}.
   */
  private static Spec parseText(String source, @Nullable String origin, CallSites sites) {
    int surrogate = firstUnpairedSurrogate(source);
    if (surrogate < 0) {
      return parseBytes(source.getBytes(StandardCharsets.UTF_8), origin, sites);
    }
    byte[] prefix = source.substring(0, surrogate).getBytes(StandardCharsets.UTF_8);
    throw SpecErrors.invalidUtf8(prefix, prefix.length, origin);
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
