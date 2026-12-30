package dev.gecode.iris.views;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import dev.gecode.iris.Data;
import dev.gecode.iris.Field;
import dev.gecode.iris.Library;
import dev.gecode.iris.ReadOptions;
import dev.gecode.iris.RecordReader;
import dev.gecode.iris.Schema;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Spec;
import dev.gecode.iris.roundtrip.Handles;
import dev.gecode.iris.roundtrip.kotlin.KotlinHandlesKt;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.stream.Stream;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/**
 * Holds the views that {@code iris gen --lang java} and {@code --lang kotlin} print, and the
 * classes that iris-processor generates, to what they promise, for every format and the specs of
 * {@code specs/}:
 *
 * <ul>
 *   <li>each view has a handle for every field that the schema describes;
 *   <li>the processor's handles have the identifiers, types and paths of the view, which compares
 *       the processor's Java port of the naming with the Rust printer;
 *   <li>the Kotlin view has the same handles, with the same types on the JVM;
 *   <li>every input reads the same through every handle as through untyped access, with the type
 *       and presence that the handle declares, which in Kotlin is its nullability, and the
 *       processor's record holds the same values.
 * </ul>
 */
final class ViewsTest {
  private static final Path REPOSITORY = Path.of(System.getProperty("iris.repository"));

  /** A spec with a view, and its classes. */
  private record View(String name, Path path) {
    Class<?> view() throws ClassNotFoundException {
      return Class.forName("dev.gecode.iris.views.java." + name);
    }

    Class<?> kotlin() throws ClassNotFoundException {
      return Class.forName("dev.gecode.iris.views.kotlin." + name);
    }

    Class<?> processed() throws ClassNotFoundException {
      return Class.forName("dev.gecode.iris.views.processed." + name + "Handles");
    }

    boolean isFormat() {
      return path.startsWith(REPOSITORY.resolve("formats"));
    }

    /** The spec, with the library declared in the file beside it, if there is one. */
    Spec spec() throws IOException {
      Path library = path.resolveSibling(stem() + ".library");
      List<Library> libraries =
          Files.exists(library)
              ? List.of(Library.parse(Files.readString(library, UTF_8)))
              : List.of();
      return Spec.parse(Files.readAllBytes(path), path.getFileName().toString(), libraries);
    }

    boolean isMultiple() throws IOException {
      return Files.readString(path, UTF_8).lines().anyMatch(line -> line.startsWith("instances "));
    }

    String stem() {
      return path.getFileName().toString().replaceFirst("\\.iris$", "");
    }

    /**
     * The inputs of a format's cases that give a success, or the {@code .input} files beside a spec
     * of {@code specs/}.
     */
    List<Path> inputs() throws IOException {
      if (isFormat()) {
        try (Stream<Path> cases = Files.list(path.resolveSibling("cases"))) {
          return cases
              .filter(directory -> Files.exists(directory.resolve("expected.json")))
              .map(directory -> directory.resolve("input.txt"))
              .filter(Files::exists)
              .sorted()
              .toList();
        }
      }
      try (Stream<Path> files = Files.list(path.resolveSibling(""))) {
        return files
            .filter(file -> file.getFileName().toString().matches(stem() + "(\\.\\d+)?\\.input"))
            .sorted()
            .toList();
      }
    }

    /** The parameters in the {@code .params} file of {@code name=value} lines beside the spec. */
    ReadOptions options() throws IOException {
      Path file = path.resolveSibling(stem() + ".params");
      ReadOptions options = ReadOptions.of();
      for (String line : Files.exists(file) ? Files.readAllLines(file, UTF_8) : List.<String>of()) {
        String[] pair = line.split("=", 2);
        options = options.withParams(options.params().with(pair[0], pair[1]));
      }
      return options;
    }
  }

  private static List<View> views() throws IOException {
    try (InputStream manifest = ViewsTest.class.getResourceAsStream("/views.tsv")) {
      assertNotNull(manifest, "the build lists the views in views.tsv");
      List<View> views = new ArrayList<>();
      for (String line : new String(manifest.readAllBytes(), UTF_8).lines().toList()) {
        String[] fields = line.split("\t", 2);
        views.add(new View(fields[0], Path.of(fields[1])));
      }
      return views;
    }
  }

  /**
   * The paths of the fields of {@code spec}, through arrays and the arms of choices, without those
   * below a field that is no record in some arm, which have no handle.
   */
  private static Set<String> paths(Spec spec) {
    Set<String> paths = new HashSet<>();
    Set<String> leaves = new HashSet<>();
    paths(spec.schema(), "", paths, leaves);
    paths.removeIf(path -> leaves.stream().anyMatch(leaf -> path.startsWith(leaf + ".")));
    return paths;
  }

  private static void paths(Schema schema, String prefix, Set<String> paths, Set<String> leaves) {
    switch (schema) {
      case Schema.OptionalSchema(Schema present) -> paths(present, prefix, paths, leaves);
      case Schema.ArraySchema(Schema element) -> paths(element, prefix, paths, leaves);
      case Schema.VariantSchema variant ->
          variant.arms().forEach(arm -> paths(arm.record(), prefix, paths, leaves));
      case Schema.RecordSchema record -> {
        for (Schema.FieldSchema field : record.fields()) {
          paths.add(prefix + field.name());
          paths(field.schema(), prefix + field.name() + ".", paths, leaves);
        }
      }
      default -> leaves.add(prefix.substring(0, prefix.length() - 1));
    }
  }

  @Test
  void viewsHaveAHandleForEveryFieldAndTheProcessorHasTheSame() throws Exception {
    List<View> views = views();
    assertEquals(13, views.stream().filter(View::isFormat).count(), "formats");
    int count = 0;
    for (View view : views) {
      List<Handles.Handle> handles = Handles.of(view.view());
      Set<String> paths = paths(view.spec());
      List<String> named = handles.stream().map(handle -> handle.field().path()).toList();
      assertEquals(paths.size(), named.size(), view.name());
      assertEquals(paths, Set.copyOf(named), view.name());
      assertEquals(
          handles.stream().map(Handles.Handle::toString).toList(),
          Handles.of(view.processed()).stream().map(Handles.Handle::toString).toList(),
          view.name());
      assertEquals(types(view.view()), types(view.kotlin()), view.name());
      count += handles.size();
    }
    System.out.printf(
        "%d views, %d handles compared with Kotlin's and the processor's%n", views.size(), count);
  }

  /**
   * The handles of a view and their types without nullability, which Kotlin keeps in its own
   * metadata. An identifier can differ, since each language reserves its own names.
   */
  private static List<String> types(Class<?> view) throws IllegalAccessException {
    List<String> types = new ArrayList<>();
    for (var field : view.getDeclaredFields()) {
      field.setAccessible(true);
      if (field.get(null) instanceof Field<?> handle) {
        assertEquals(Field.class, field.getType(), "a view names no class of the builder");
        types.add(field.getGenericType().getTypeName() + " " + handle);
      }
    }
    return types;
  }

  @Test
  void everyInputReadsTheSameThroughEveryHandle() throws Exception {
    int reads = 0;
    int values = 0;
    int records = 0;
    for (View view : views()) {
      Spec spec = view.spec();
      List<Handles.Handle> handles = new ArrayList<>(Handles.of(view.view()));
      handles.addAll(KotlinHandlesKt.handlesOf(view.kotlin()));
      RecordReader<?> reader = reader(view);
      List<Path> inputs = view.inputs();
      assertTrue(!inputs.isEmpty(), "no input of " + view.name());
      for (Path input : inputs) {
        String origin = input.getFileName().toString();
        byte[] bytes = Files.readAllBytes(input);
        List<Data> instances = instances(view, spec, bytes, origin);
        for (Data data : instances) {
          for (Handles.Handle handle : handles) {
            assertNull(handle.difference(data), view.name() + " " + handle + " on " + input);
            values++;
          }
          reads++;
        }
        if (reader != null) {
          for (Data data : instances) {
            assertNull(Handles.difference(data, reader.of(data)), view.name() + " " + input);
            records++;
          }
          if (!view.isMultiple()) {
            Record record = reader.read(bytes, origin, view.options());
            assertNull(Handles.difference(instances.getFirst(), record), view.name() + " " + input);
          }
        }
      }
    }
    System.out.printf(
        "%d instances, %d through records, %d values compared with untyped access%n",
        reads, records, values);
  }

  /** The instances of {@code input} that the spec accepts: one, unless it reads several. */
  private static List<Data> instances(View view, Spec spec, byte[] input, String origin)
      throws IOException {
    ReadOptions options = view.options();
    if (!view.isMultiple()) {
      return List.of(spec.read(input, origin, options));
    }
    return spec.catalog(input, origin, options).asList().stream()
        .filter(entry -> entry.rejection() == null)
        .map(entry -> spec.read(input, origin, Selector.index(entry.index()), options))
        .toList();
  }

  private static @Nullable RecordReader<?> reader(View view) throws ReflectiveOperationException {
    try {
      return (RecordReader<?>) view.processed().getField("reader").get(null);
    } catch (NoSuchFieldException e) {
      return null;
    }
  }
}
