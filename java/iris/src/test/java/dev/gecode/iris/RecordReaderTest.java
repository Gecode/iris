package dev.gecode.iris;

import static java.nio.charset.StandardCharsets.UTF_8;
import static java.util.Objects.requireNonNull;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.lang.invoke.MethodHandles;
import java.lang.module.Configuration;
import java.lang.module.ModuleFinder;
import java.lang.reflect.RecordComponent;
import java.math.BigInteger;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Set;
import java.util.stream.Collectors;
import java.util.stream.IntStream;
import javax.tools.ToolProvider;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** Reading data into records through {@link Spec#reader}. */
class RecordReaderTest {
  private static final String JOBSHOP =
      """
      comment "#"
      ignore blank lines
      let label = "shop"
      n_jobs: 0..
      n_machines: 0..
      name: word
      jobs: [n_jobs] line {
        count: 0..
        steps: [count] {
          machine: 0..<n_machines
          duration: 0..
        }
      }
      """;

  record Step(long machine, long duration) {}

  record Job(@FieldPath("steps") List<Step> tasks) {}

  // Arrays compare by identity, which these tests do not rely on.
  @SuppressWarnings("ArrayRecordComponent")
  record Shop(
      String name,
      @FieldPath("n_jobs") long nJobs,
      @FieldPath("n_machines") Long nMachines,
      List<Job> jobs,
      @FieldPath("jobs.count") long[] counts,
      @FieldPath("jobs.steps.machine") List<long[]> machines,
      @FieldPath("jobs.steps") List<List<Value.RecordValue>> steps) {}

  @Test
  void readsRecordsOfRecordsAndColumns() {
    var reader = Spec.parse(JOBSHOP).reader(Shop.class, MethodHandles.lookup());
    Shop shop = reader.read("2 3\nft\n2 0 5 2 6\n1 1 7\n");
    assertEquals("ft", shop.name());
    assertEquals(2, shop.nJobs());
    assertEquals(3, shop.nMachines());
    assertEquals(
        List.of(new Job(List.of(new Step(0, 5), new Step(2, 6))), new Job(List.of(new Step(1, 7)))),
        shop.jobs());
    assertArrayEquals(new long[] {2, 1}, shop.counts());
    assertArrayEquals(new long[] {0, 2}, shop.machines().get(0));
    assertArrayEquals(new long[] {1}, shop.machines().get(1));
    assertEquals(6, shop.steps().get(0).get(1).getLong("duration"));
    Shop empty = reader.read("0 1\nnone\n");
    assertEquals(List.of(), empty.jobs());
    assertEquals(0, empty.counts().length);
    assertThrows(UnsupportedOperationException.class, () -> shop.jobs().clear());
  }

  record Scalars(
      long count,
      Double ratio,
      double scale,
      String label,
      BigInteger big,
      boolean even,
      Boolean odd,
      Value whole,
      Value.IntValue half) {}

  @Test
  void readsEachValueType() {
    var reader =
        Spec.parse(
                """
                count: int
                ratio: float
                scale: float
                label: word
                big: bigint
                whole: float
                half: int
                even = count == 2 * half
                odd = !even
                """)
            .reader(Scalars.class, MethodHandles.lookup());
    assertEquals(
        new Scalars(
            4,
            0.5,
            2.0,
            "x",
            new BigInteger("123456789012345678901234567890"),
            true,
            false,
            new Value.FloatValue(9),
            new Value.IntValue(2)),
        reader.read("4 0.5 2 x 123456789012345678901234567890 9 2"));
  }

  // Arrays compare by identity, which these tests do not rely on.
  @SuppressWarnings("ArrayRecordComponent")
  record Columns(
      double[] ratios,
      List<String> labels,
      List<List<long[]>> cube,
      Value.ArrayValue whole,
      Value.MatrixValue costs) {}

  @Test
  void readsArraysAsArraysAndLists() {
    var reader =
        Spec.parse(
                """
                ratios: [2] float
                labels: [2] word
                cube: [1] [2] [2] int
                whole: [1] int
                costs: matrix [2, 2] int
                """)
            .reader(Columns.class, MethodHandles.lookup());
    Columns columns = reader.read("0.5 1.5 a b 7 8 9 10 3 1 2 3 4");
    assertArrayEquals(new double[] {0.5, 1.5}, columns.ratios());
    assertEquals(List.of("a", "b"), columns.labels());
    assertArrayEquals(new long[] {9, 10}, columns.cube().get(0).get(1));
    assertEquals(3, columns.whole().getLong(0));
    assertEquals(4, columns.costs().getLong(1, 1));
  }

  private static final String CHOICE =
      """
      items: [2] choice {
        "s" => square {
          side: int
          corner: { x: int }
        }
        "d" => disc {
          radius: float
          corner: { x: int }
        }
      }
      """;

  // Arrays compare by identity, which these tests do not rely on.
  @SuppressWarnings("ArrayRecordComponent")
  record Items(
      List<Value.VariantValue> items,
      @FieldPath("items.side") List<@Nullable Long> sides,
      @FieldPath("items.radius") List<@Nullable Double> radii,
      @FieldPath("items.corner.x") long[] xs) {}

  @Test
  void readsThroughTheArmsOfAChoice() {
    var reader = Spec.parse(CHOICE).reader(Items.class, MethodHandles.lookup());
    Items items = reader.read("d 1.5 7 s 3 8");
    assertEquals("disc", items.items().get(0).tag());
    assertEquals(Arrays.asList(null, 3L), items.sides());
    assertEquals(Arrays.asList(1.5, null), items.radii());
    assertArrayEquals(new long[] {7, 8}, items.xs());
  }

  private static final String OPTIONAL =
      """
      sections until eof {
        optional n: "n" int
        optional row: after "row" [2] int
      }
      """;

  // Arrays compare by identity, which these tests do not rely on.
  @SuppressWarnings("ArrayRecordComponent")
  record Maybe(@Nullable Long n, long @Nullable [] row) {}

  @Test
  void readsAnAbsentFieldAsNull() {
    var reader = Spec.parse(OPTIONAL).reader(Maybe.class, MethodHandles.lookup());
    Maybe absent = reader.read("");
    assertNull(absent.n());
    assertNull(absent.row());
    Maybe present = reader.read("n 5\nrow\n1 2\n");
    assertEquals(5L, present.n());
    assertArrayEquals(new long[] {1, 2}, present.row());
  }

  /**
   * Holds a {@code Nullable} declaration annotation like Spring's, which no record component takes.
   */
  interface Declaration {
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.FIELD, ElementType.METHOD, ElementType.PARAMETER})
    @interface Nullable {}
  }

  /** Holds a {@code Nullable} annotation that only a parameter takes. */
  interface Parameter {
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.PARAMETER)
    @interface Nullable {}
  }

  record Legacy(@Declaration.Nullable Long x, @Parameter.Nullable Long y) {}

  @Test
  void acceptsANullableDeclarationAnnotationOnTheAccessorFieldOrParameter() {
    var reader =
        Spec.parse("sections until eof {\n optional x: \"x\" int\n optional y: \"y\" int\n}")
            .reader(Legacy.class, MethodHandles.lookup());
    assertEquals(new Legacy(7L, 8L), reader.read("x 7\ny 8\n"));
    assertEquals(new Legacy(null, null), reader.read(""));
  }

  record Sized(long n) {}

  @Test
  void readsEveryKindOfInput(@TempDir Path directory) throws IOException {
    Spec spec = Spec.parse("param size: int = 1\nn = size\n");
    var reader = spec.reader(Sized.class, MethodHandles.lookup());
    ReadOptions options = ReadOptions.of().withParams(Params.of("size", "3"));
    Path file = directory.resolve("input");
    Files.writeString(file, "");
    assertEquals(new Sized(1), reader.read(new byte[0]));
    assertEquals(new Sized(1), reader.read(new byte[0], "input"));
    assertEquals(new Sized(3), reader.read(new byte[0], "input", options));
    assertEquals(new Sized(1), reader.read(""));
    assertEquals(new Sized(1), reader.read("", "input"));
    assertEquals(new Sized(1), reader.read(file));
    assertEquals(new Sized(3), reader.read(file, options));
    assertEquals(new Sized(1), reader.of(spec.read("")));
    assertEquals(
        "the data has another schema than the reader's spec",
        assertThrows(
                IllegalArgumentException.class, () -> reader.of(Spec.parse("n: float\n").read("1")))
            .getMessage());
  }

  record Named(String name, long n) {}

  @Test
  void readsSelectedAndAllInstances(@TempDir Path directory) throws IOException {
    Spec spec = Spec.parse("instances key name {\n name: word\n n: 0..\n}\n");
    var reader = spec.reader(Named.class, MethodHandles.lookup());
    String text = "a 1\nb 2\n";
    byte[] bytes = text.getBytes(UTF_8);
    Path file = Files.writeString(directory.resolve("input"), text);
    ReadOptions none = ReadOptions.of();
    Selector key = Selector.key("b");
    var a = new Named("a", 1);
    var b = new Named("b", 2);
    assertEquals(a, reader.read(text, Selector.index(0)));
    for (Named selected :
        List.of(
            reader.read(bytes, key),
            reader.read(bytes, "in", key),
            reader.read(bytes, "in", key, none),
            reader.read(text, key),
            reader.read(text, "in", key),
            reader.read(file, key),
            reader.read(file, key, none))) {
      assertEquals(b, selected);
    }
    for (List<Named> all :
        List.of(
            reader.readAll(bytes),
            reader.readAll(bytes, "in"),
            reader.readAll(bytes, "in", none),
            reader.readAll(text),
            reader.readAll(text, "in"),
            reader.readAll(file),
            reader.readAll(file, none))) {
      assertEquals(List.of(a, b), all);
      assertThrows(UnsupportedOperationException.class, () -> all.add(a));
    }
    IrisException error =
        assertThrows(IrisException.class, () -> reader.readAll("a 1\nb -2\n", "in"));
    assertEquals(ErrorCode.E_INPUT_BOUNDS, error.code());
    assertEquals(new Span("in", 6, 8, 2, 3), error.error().inputSpan());
    assertEquals(1L, error.error().instance());
  }

  @Test
  void reportsReadErrorsAsTheSpecDoes() {
    var reader = Spec.parse("n: int\n").reader(Sized.class, MethodHandles.lookup());
    IrisException error =
        assertThrows(IrisException.class, () -> reader.read("x".getBytes(UTF_8), "input"));
    IrisException expected =
        assertThrows(IrisException.class, () -> Spec.parse("n: int\n").read("x", "input"));
    assertEquals(expected.error(), error.error());
  }

  private static String creationError(String spec, Class<? extends Record> type) {
    return requireNonNull(
        assertThrows(
                IllegalArgumentException.class,
                () -> Spec.parse(spec).reader(type, MethodHandles.lookup()))
            .getMessage());
  }

  record Count(long count) {}

  record Rows(List<long[]> count) {}

  record Label(String count) {}

  record Boxes(@FieldPath("rows.count") List<Long> counts) {}

  record Outer(List<Count> rows) {}

  @Test
  void reportsATypeThatDoesNotFitWhenTheReaderIsCreated() {
    assertEquals(
        "the component 'count' of Count has type long, but the field 'count' reads as long[]",
        creationError("count: [2] int\n", Count.class));
    assertEquals(
        "the component 'count' of Rows has type List<long[]>, but the field 'count' reads as"
            + " long[]",
        creationError("count: [2] int\n", Rows.class));
    assertEquals(
        "the component 'count' of Label has type String, but the field 'count' reads as long",
        creationError("count: int\n", Label.class));
    assertEquals(
        "the component 'counts' of Boxes has type List<Long>, but the field 'rows.count' reads as"
            + " Value.MatrixValue",
        creationError("rows: { count: matrix [1, 1] int }\n", Boxes.class));
    assertEquals(
        "the component 'rows' of Outer has type List<Count>, but the field 'rows' reads as"
            + " Value.RecordValue, or a record class in its place",
        creationError("rows: { count: int }\n", Outer.class));
    // The components of a nested record name their fields from the root.
    assertEquals(
        "the component 'count' of Count has type long, but the field 'rows.count' reads as String",
        creationError("rows: [2] { count: word }\n", Outer.class));
  }

  @Test
  void reportsAFieldThatMayBeAbsentWithoutNullable() {
    assertEquals(
        "the component 'count' of Count has type long, but the field 'count' may be absent, so it"
            + " reads as @Nullable Long",
        creationError("sections until eof { optional count: \"c\" int }\n", Count.class));
    String choice =
        """
        rows: [2] choice {
          "1" => one { count: int }
          "2" => two { other: int }
        }
        """;
    assertEquals(
        "the component 'counts' of Boxes has type List<Long>, but the field 'rows.count' may be"
            + " absent, so it reads as List<@Nullable Long>",
        creationError(choice, Boxes.class));
  }

  record Renamed(@FieldPath("n_jobs") long count) {}

  record Camel(long nJobs) {}

  record Below(@FieldPath("n.count") long count) {}

  @Test
  void reportsAComponentWithoutAFieldWhenTheReaderIsCreated() {
    assertEquals(
        "the component 'count' of Count reads the field 'count', which no read of the spec"
            + " produces",
        creationError("let count = 2\n", Count.class));
    // A component's name is never changed to match a field.
    assertEquals(
        "the component 'nJobs' of Camel reads the field 'nJobs', which no read of the spec"
            + " produces",
        creationError("n_jobs: int\n", Camel.class));
    assertEquals(
        "the component 'count' of Renamed reads the field 'n_jobs', which no read of the spec"
            + " produces",
        creationError("count: int\n", Renamed.class));
    assertEquals(
        "the component 'count' of Below reads the field 'n.count', which no read of the spec"
            + " produces",
        creationError("n: int\n", Below.class));
  }

  private record Hidden(long count) {}

  @Test
  void reportsALookupWithoutAccessWhenTheReaderIsCreated() {
    Spec spec = Spec.parse("count: int\n");
    var error =
        assertThrows(
            IllegalArgumentException.class,
            () -> spec.reader(Hidden.class, MethodHandles.publicLookup()));
    assertEquals(
        "the lookup cannot access the canonical constructor of " + Hidden.class.getName(),
        error.getMessage());
    assertInstanceOf(IllegalAccessException.class, error.getCause());
    assertEquals(new Hidden(2), spec.reader(Hidden.class, MethodHandles.lookup()).read("2"));
  }

  @Test
  void rejectsAClassThatIsNotARecord() {
    assertEquals(
        "java.lang.Record is not a record class", creationError("count: int\n", Record.class));
  }

  /**
   * Compiles {@code source} into {@code directory}, which a loader of its own then loads from, and
   * returns the class {@code name}, or fails with javac's messages.
   */
  private static Class<?> compile(Path directory, String name, String source) throws Exception {
    Path file = directory.resolve(name + ".java");
    Files.writeString(file, source);
    var messages = new ByteArrayOutputStream();
    int status = javac(directory, file, messages);
    assertEquals(0, status, messages.toString(UTF_8));
    var loader =
        new URLClassLoader(
            new URL[] {directory.toUri().toURL()}, RecordReaderTest.class.getClassLoader());
    return Class.forName(name, true, loader);
  }

  private static int javac(Path directory, Path file, ByteArrayOutputStream messages) {
    return requireNonNull(ToolProvider.getSystemJavaCompiler())
        .run(
            null,
            messages,
            messages,
            "-proc:none",
            "--release",
            "27",
            "-classpath",
            System.getProperty("java.class.path"),
            "-d",
            directory.toString(),
            file.toString());
  }

  /** {@code count} components {@code long c0}, {@code long c1} and so on, each two slots. */
  private static String longs(int count) {
    return IntStream.range(0, count).mapToObj(k -> "long c" + k).collect(Collectors.joining(", "));
  }

  /**
   * Records whose components take 253 parameter slots, the most a method handle can pass to a
   * constructor, and 254, the most a constructor can take, with a static method that returns a
   * lookup of the nest.
   */
  private static final String WIDE =
      """
      public final class Wide {
        public static java.lang.invoke.MethodHandles.Lookup lookup() {
          return java.lang.invoke.MethodHandles.lookup();
        }

        public record Longs253(%1$s, String s0) {}

        public record Longs254(%2$s) {
          public Longs254 {
            if (c0 < 0) {
              throw new IllegalArgumentException("c0 is negative");
            }
          }
        }

        public record Mixed254(%1$s, String s0, String s1) {}

        private record Hidden254(%2$s) {}
      }
      """
          .formatted(longs(126), longs(127));

  /** The spec of a wide record: an int for each long component and a word for each string. */
  private static String wideSpec(int longs, int strings) {
    return IntStream.range(0, longs)
            .mapToObj(k -> "c" + k + ": int\n")
            .collect(Collectors.joining())
        + IntStream.range(0, strings)
            .mapToObj(k -> "s" + k + ": word\n")
            .collect(Collectors.joining());
  }

  /** The input of {@link #wideSpec}: each long component its index, and each string its name. */
  private static String wideInput(int longs, int strings) {
    return IntStream.range(0, longs).mapToObj(Integer::toString).collect(Collectors.joining(" "))
        + IntStream.range(0, strings).mapToObj(k -> " s" + k).collect(Collectors.joining());
  }

  private static List<@Nullable Object> components(Record record) throws Exception {
    List<@Nullable Object> values = new ArrayList<>();
    for (RecordComponent component : record.getClass().getRecordComponents()) {
      component.getAccessor().setAccessible(true);
      values.add(component.getAccessor().invoke(record));
    }
    return values;
  }

  private static List<Object> expected(int longs, int strings) {
    List<Object> values = new ArrayList<>();
    IntStream.range(0, longs).forEach(k -> values.add((long) k));
    IntStream.range(0, strings).forEach(k -> values.add("s" + k));
    return values;
  }

  private static Class<? extends Record> nested(Class<?> outer, String name)
      throws ClassNotFoundException {
    return Class.forName(outer.getName() + "$" + name, true, outer.getClassLoader())
        .asSubclass(Record.class);
  }

  private static MethodHandles.Lookup lookupOf(Class<?> outer) throws Exception {
    return (MethodHandles.Lookup) requireNonNull(outer.getMethod("lookup").invoke(null));
  }

  @Test
  void readsRecordsAtTheMostSlotsOfAMethodHandleAndOfAConstructor(@TempDir Path directory)
      throws Exception {
    Class<?> wide = compile(directory, "Wide", WIDE);
    MethodHandles.Lookup lookup = lookupOf(wide);
    record Case(String name, int longs, int strings) {}
    for (Case wideCase :
        List.of(
            new Case("Longs253", 126, 1),
            new Case("Longs254", 127, 0),
            new Case("Mixed254", 126, 2))) {
      Record record =
          Spec.parse(wideSpec(wideCase.longs(), wideCase.strings()))
              .reader(nested(wide, wideCase.name()), lookup)
              .read(wideInput(wideCase.longs(), wideCase.strings()));
      assertEquals(expected(wideCase.longs(), wideCase.strings()), components(record));
    }
  }

  @Test
  void passesOnWhatTheConstructorOfAWideRecordThrows(@TempDir Path directory) throws Exception {
    Class<?> wide = compile(directory, "Wide", WIDE);
    var reader = Spec.parse(wideSpec(127, 0)).reader(nested(wide, "Longs254"), lookupOf(wide));
    var error =
        assertThrows(
            IllegalArgumentException.class,
            () -> reader.read(wideInput(127, 0).replaceFirst("0", "-1")));
    assertEquals("c0 is negative", error.getMessage());
  }

  @Test
  void constructsAWideRecordWithTheAccessOfTheLookupClass(@TempDir Path directory)
      throws Exception {
    Class<?> wide = compile(directory, "Wide", WIDE);
    Class<? extends Record> hidden = nested(wide, "Hidden254");
    Spec spec = Spec.parse(wideSpec(127, 0));
    assertEquals(
        expected(127, 0), components(spec.reader(hidden, lookupOf(wide)).read(wideInput(127, 0))));
    var denied =
        assertThrows(
            IllegalArgumentException.class, () -> spec.reader(hidden, MethodHandles.lookup()));
    assertEquals(
        "the lookup cannot access the canonical constructor of Wide$Hidden254",
        denied.getMessage());
    assertInstanceOf(IllegalAccessException.class, denied.getCause());
    var restricted =
        assertThrows(
            IllegalArgumentException.class,
            () -> spec.reader(nested(wide, "Longs254"), MethodHandles.publicLookup()));
    assertEquals(
        "the components of Wide$Longs254 take 254 parameter slots, more than the 253 that a method"
            + " handle can pass, so the lookup needs original access, as MethodHandles.lookup()"
            + " has",
        restricted.getMessage());
  }

  /**
   * Compiles a module {@code records} of records whose components take 253 and 254 slots, in the
   * exported package {@code records} and the closed package {@code closed}, and modules {@code
   * readers}, which reads {@code records}, and {@code strangers}, which does not, each with a class
   * {@code Lookups} whose static method {@code lookup} returns a lookup of the module, and returns
   * the layer of the three.
   */
  private static ModuleLayer modules(Path directory) throws IOException {
    Path sources = directory.resolve("src");
    var files = new ArrayList<Path>();
    var texts = new ArrayList<String>();
    files.add(Path.of("records", "module-info.java"));
    texts.add("module records { exports records; }");
    for (String packageName : List.of("records", "closed")) {
      files.add(Path.of("records", packageName, "Wide253.java"));
      texts.add(
          "package %s; public record Wide253(%s, String s0) {}".formatted(packageName, longs(126)));
      files.add(Path.of("records", packageName, "Wide254.java"));
      texts.add(
          "package %s; public record Wide254(%s, String s0, String s1) {}"
              .formatted(packageName, longs(126)));
    }
    for (String module : List.of("readers", "strangers")) {
      files.add(Path.of(module, "module-info.java"));
      texts.add(
          "module %s { %s exports %1$s; }"
              .formatted(module, module.equals("readers") ? "requires records;" : ""));
      files.add(Path.of(module, module, "Lookups.java"));
      texts.add(
          """
          package %s;

          public final class Lookups {
            public static java.lang.invoke.MethodHandles.Lookup lookup() {
              return java.lang.invoke.MethodHandles.lookup();
            }
          }
          """
              .formatted(module));
    }
    Path classes = directory.resolve("classes");
    var arguments =
        new ArrayList<String>(
            List.of(
                "-proc:none",
                "--module-source-path",
                sources.toString(),
                "-d",
                classes.toString()));
    for (int index = 0; index < files.size(); index++) {
      Path file = sources.resolve(files.get(index));
      Files.createDirectories(file.getParent());
      Files.writeString(file, texts.get(index));
      arguments.add(file.toString());
    }
    var messages = new ByteArrayOutputStream();
    int status =
        requireNonNull(ToolProvider.getSystemJavaCompiler())
            .run(null, messages, messages, arguments.toArray(String[]::new));
    assertEquals(0, status, messages.toString(UTF_8));
    ModuleLayer boot = ModuleLayer.boot();
    Configuration configuration =
        boot.configuration()
            .resolve(
                ModuleFinder.of(classes),
                ModuleFinder.of(),
                Set.of("records", "readers", "strangers"));
    return boot.defineModulesWithOneLoader(configuration, ClassLoader.getSystemClassLoader());
  }

  @Test
  void checksTheModuleAccessOfTheLookupAtEitherNumberOfSlots(@TempDir Path directory)
      throws Exception {
    ModuleLayer layer = modules(directory);
    ClassLoader records = layer.findLoader("records");
    for (String module : List.of("readers", "strangers")) {
      MethodHandles.Lookup lookup =
          lookupOf(Class.forName(module + ".Lookups", true, layer.findLoader(module)));
      for (String packageName : List.of("records", "closed")) {
        for (int strings = 1; strings <= 2; strings++) {
          Class<? extends Record> type =
              Class.forName(packageName + ".Wide" + (252 + strings), true, records)
                  .asSubclass(Record.class);
          Spec spec = Spec.parse(wideSpec(126, strings));
          // Only a module that reads the record's module, which exports the record's package, can
          // construct it, whether through a method handle or through reflection.
          if (module.equals("readers") && packageName.equals("records")) {
            Record record = spec.reader(type, lookup).read(wideInput(126, strings));
            assertEquals(expected(126, strings), components(record));
          } else {
            var denied =
                assertThrows(IllegalArgumentException.class, () -> spec.reader(type, lookup));
            assertEquals(
                "the lookup cannot access the canonical constructor of " + type.getName(),
                denied.getMessage(),
                module + " constructing " + type.getName());
            assertInstanceOf(IllegalAccessException.class, denied.getCause());
          }
        }
      }
    }
  }

  @Test
  void aRecordCannotTakeMoreThan254Slots(@TempDir Path directory) throws IOException {
    // The reader needs no case beyond 254 slots: javac rejects a record of 255.
    Path file = directory.resolve("Widest.java");
    Files.writeString(file, "public record Widest(" + longs(127) + ", int c127) {}\n");
    var messages = new ByteArrayOutputStream();
    assertEquals(1, javac(directory, file, messages));
    assertTrue(messages.toString(UTF_8).contains("too many parameters"), messages.toString(UTF_8));
  }
}
