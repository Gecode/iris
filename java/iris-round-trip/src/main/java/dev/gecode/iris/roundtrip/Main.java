package dev.gecode.iris.roundtrip;

import dev.gecode.iris.Data;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Library;
import dev.gecode.iris.Params;
import dev.gecode.iris.ReadOptions;
import dev.gecode.iris.RecordReader;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Spec;
import dev.gecode.iris.build.Builder;
import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;
import org.jspecify.annotations.Nullable;

/**
 * Runs the builder programs of the Java round trip, which {@code
 * rust/gecode-iris/tests/builder_round_trip_java.rs} generates: {@code Main PROGRAMS CASES OUT}.
 *
 * <p>Each program is a class {@code rt.NAME.SpecBuilder} under PROGRAMS with a method {@code
 * specBuilder()}. The runner builds its reader spec, with the libraries that {@code
 * CASES/NAME.libraries} lists one path to a line, and writes the source to {@code OUT/NAME.iris},
 * or why it built none to {@code OUT/NAME.error}. The handles of the program that are not private
 * must be those of {@code rt.NAME.View}, the view of the reader spec, and those of {@code
 * rt.NAME.ProcessedHandles}, which iris-processor writes for it. A spec with a file {@code
 * CASES/NAME.limit} is at the limits of the syntax and beyond the reader's nesting maximum, so its
 * program only prints it.
 *
 * <p>Then it reads each case of {@code CASES/NAME.cases} with the reader spec it built, writes the
 * document of case N, from 0, to {@code OUT/NAME.N.json}, and compares what each handle and the
 * processor's record reader give of each read with untyped access. Every difference is a line of
 * {@code OUT/differences}, and {@code OUT/counts} has the numbers of handles, reads and compared
 * values.
 */
public final class Main {
  private static final long MAX_WORK = 10_000_000;

  private final Path cases;
  private final Path out;
  private final List<String> differences = new ArrayList<>();
  private int handleCount;
  private int recordCount;
  private int readCount;
  private int entryCount;

  private Main(Path cases, Path out) {
    this.cases = cases;
    this.out = out;
  }

  /**
   * Runs every program.
   *
   * @param args the directories of the programs, of their cases and for the results
   * @throws IOException if a directory cannot be read or a result written
   */
  public static void main(String[] args) throws IOException {
    Path programs = Path.of(args[0]).resolve("rt");
    Main runner = new Main(Path.of(args[1]), Path.of(args[2]));
    Files.createDirectories(runner.out);
    List<String> names;
    try (Stream<Path> entries = Files.list(programs)) {
      names = entries.map(entry -> entry.getFileName().toString()).sorted().toList();
    }
    for (String name : names) {
      runner.run(name);
    }
    Files.write(runner.out.resolve("differences"), runner.differences);
    Files.writeString(
        runner.out.resolve("counts"),
        "handles "
            + runner.handleCount
            + ", record reads "
            + runner.recordCount
            + ", handle reads "
            + runner.readCount
            + ", handle entries "
            + runner.entryCount);
  }

  /** Builds, prints and tries the program {@code name}. */
  private void run(String name) throws IOException {
    Spec spec;
    List<Handles.Handle> handles;
    try {
      Method method = Class.forName("rt." + name + ".SpecBuilder").getDeclaredMethod("specBuilder");
      method.setAccessible(true);
      Builder builder = (Builder) method.invoke(null);
      Files.writeString(out.resolve(name + ".iris"), builder.source());
      if (Files.exists(cases.resolve(name + ".limit"))) {
        return;
      }
      List<Library> libraries = new ArrayList<>();
      for (String path : lines(name + ".libraries")) {
        libraries.add(Library.parse(Files.readString(Path.of(path)), path));
      }
      spec = builder.build(libraries);
      handles = Handles.of(method.getDeclaringClass());
    } catch (ReflectiveOperationException | RuntimeException | LinkageError failure) {
      Throwable cause =
          failure instanceof InvocationTargetException invocation ? invocation.getCause() : failure;
      Files.writeString(out.resolve(name + ".error"), String.valueOf(cause));
      return;
    }
    RecordReader<?> reader;
    try {
      Class<?> processed = Class.forName("rt." + name + ".ProcessedHandles");
      compare(name, handles, Class.forName("rt." + name + ".View"));
      compare(name, handles, processed);
      reader = reader(processed);
    } catch (ReflectiveOperationException | LinkageError failure) {
      Files.writeString(out.resolve(name + ".error"), String.valueOf(failure));
      return;
    }
    handleCount += handles.size();
    List<String> lines = lines(name + ".cases");
    for (int number = 0; number < lines.size(); number++) {
      String title = name + "." + number;
      List<Data> reads = new ArrayList<>();
      Files.writeString(out.resolve(title + ".json"), document(spec, lines.get(number), reads));
      for (Data data : reads) {
        readCount++;
        for (Handles.Handle handle : handles) {
          entryCount++;
          String difference = handle.difference(data);
          if (difference != null) {
            differences.add(title + ": " + handle + ": " + difference);
          }
        }
      }
      if (reader != null) {
        compareRecord(title, reader, lines.get(number), reads);
      }
    }
  }

  /** Notes a difference between the handles of the program and those of {@code other}. */
  private void compare(String name, List<Handles.Handle> handles, Class<?> other) {
    List<String> built = handles.stream().map(Handles.Handle::toString).toList();
    List<String> others = Handles.of(other).stream().map(Handles.Handle::toString).toList();
    if (!built.equals(others)) {
      differences.add(
          name + ": the builder has " + built + ", " + other.getSimpleName() + " " + others);
    }
  }

  /** The record reader of the processor's class, which a spec of too many fields lacks. */
  private static @Nullable RecordReader<?> reader(Class<?> processed)
      throws IllegalAccessException {
    try {
      var field = processed.getDeclaredField("reader");
      field.setAccessible(true);
      return field.get(null) instanceof RecordReader<?> reader ? reader : null;
    } catch (NoSuchFieldException _) {
      return null;
    }
  }

  /** Reads a case that gave one instance without a selector through {@code reader} too. */
  private void compareRecord(String title, RecordReader<?> reader, String line, List<Data> reads)
      throws IOException {
    Read read = Read.of(line);
    if (reads.size() != 1 || read.selector() != null || read.operation().equals("read_all")) {
      return;
    }
    recordCount++;
    String difference;
    try {
      Record record = reader.read(read.input(), read.origin(), read.options());
      difference = Handles.difference(reads.getFirst(), record);
    } catch (IrisException e) {
      difference = e.toString();
    }
    if (difference != null) {
      differences.add(title + ": record: " + difference);
    }
  }

  /** The lines of a file beside the cases, or none without the file. */
  private List<String> lines(String file) throws IOException {
    Path path = cases.resolve(file);
    return Files.exists(path) ? Files.readAllLines(path) : List.of();
  }

  /**
   * What a line of the cases asks for: its operation, input, selector and parameters, with a tab
   * between them and escapes in each.
   */
  private record Read(
      String operation, String origin, @Nullable Selector selector, ReadOptions options) {
    byte[] input() throws IOException {
      return Files.readAllBytes(Path.of(origin));
    }

    static Read of(String line) {
      List<String> parts = Stream.of(line.split("\t", -1)).map(String::translateEscapes).toList();
      Params params = Params.of();
      for (String param : parts.subList(3, parts.size())) {
        int equals = param.indexOf('=');
        params = params.with(param.substring(0, equals), param.substring(equals + 1));
      }
      return new Read(
          parts.getFirst(),
          parts.get(1),
          Main.selector(parts.get(2)),
          ReadOptions.of().withParams(params).withMaxWork(MAX_WORK));
    }
  }

  /** The document that a driver writes for a case. */
  private static String document(Spec spec, String line, List<Data> reads) throws IOException {
    Read read = Read.of(line);
    byte[] input = read.input();
    String origin = read.origin();
    Selector selector = read.selector();
    ReadOptions options = read.options();
    try {
      return switch (read.operation()) {
        case "catalog" -> spec.catalog(input, origin, options).toJson();
        case "read_all" -> {
          var instances = spec.readAll(input, origin, options);
          reads.addAll(instances.asList());
          yield instances.toJson();
        }
        default -> {
          Data data =
              selector == null
                  ? spec.read(input, origin, options)
                  : spec.read(input, origin, selector, options);
          reads.add(data);
          yield read.operation().equals("dzn") ? data.toDzn() : data.toJson();
        }
      };
    } catch (IrisException e) {
      return e.error().toJson();
    }
  }

  private static @Nullable Selector selector(String text) {
    if (text.isEmpty()) {
      return null;
    }
    String value = text.substring(text.indexOf(':') + 1);
    return switch (text.charAt(0)) {
      case 'i' -> Selector.index(Long.parseLong(value));
      case 'k' -> Selector.key(Long.parseLong(value));
      default -> Selector.key(value);
    };
  }
}
