package dev.gecode.iris.processor;

import static java.nio.charset.StandardCharsets.UTF_8;
import static java.util.stream.Collectors.joining;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.google.googlejavaformat.java.Formatter;
import com.google.googlejavaformat.java.FormatterException;
import com.google.googlejavaformat.java.ImportOrderer;
import com.google.googlejavaformat.java.JavaFormatterOptions;
import com.google.googlejavaformat.java.RemoveUnusedImports;
import dev.gecode.iris.Library;
import dev.gecode.iris.Schema;
import dev.gecode.iris.Spec;
import java.util.List;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.stream.IntStream;
import java.util.stream.Stream;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.Test;

/**
 * The classes that the processor writes are as google-java-format lays them out, across the widths
 * where a layout changes: names of fields, types and paths, the number and width of a record's
 * components, and the number and width of the lines of a spec. {@code java/iris-views} checks the
 * classes of every format and of its specs with google-java-format through Spotless.
 */
class GoogleJavaFormatTest {
  private static final Formatter FORMATTER = new Formatter();

  private static final AtomicInteger CHECKED = new AtomicInteger();

  @AfterAll
  static void printCount() {
    System.out.printf("%d generated classes match google-java-format%n", CHECKED.get());
  }

  /**
   * Formats {@code source} as Spotless's google-java-format step does, without reflowing strings.
   */
  private static String formatted(String source) throws FormatterException {
    String imports =
        RemoveUnusedImports.removeUnusedImports(
            ImportOrderer.reorderImports(source, JavaFormatterOptions.Style.GOOGLE));
    return FORMATTER.formatSource(imports);
  }

  /**
   * Fails with the lines around the first difference if google-java-format changes {@code source}.
   */
  private static void assertFormatted(String source) throws FormatterException {
    List<String> expected = formatted(source).lines().toList();
    List<String> actual = source.lines().toList();
    int line = 0;
    while (line < expected.size()
        && line < actual.size()
        && expected.get(line).equals(actual.get(line))) {
      line++;
    }
    if (line < expected.size() || line < actual.size()) {
      int from = Math.max(0, line - 3);
      assertEquals(
          String.join("\n", expected.subList(from, Math.min(expected.size(), line + 4))),
          String.join("\n", actual.subList(from, Math.min(actual.size(), line + 4))),
          "google-java-format changes line " + (line + 1) + " of\n" + source);
    }
  }

  /** The generator of the classes that {@code type} annotated with {@code path} gets. */
  private static Generator generator(
      String packageName, String type, String path, String text, Generator.Declaration... libraries)
      throws NameClashException {
    Schema.RecordSchema schema =
        Spec.parse(
                text.getBytes(UTF_8),
                path,
                Stream.of(libraries)
                    .map(library -> Library.parse(library.text(), library.path()))
                    .toList())
            .schema();
    return new Generator(
        packageName,
        type + "Handles",
        true,
        path,
        packageName.isEmpty() ? type : packageName + "." + type,
        text,
        List.of(libraries),
        Handle.of(schema),
        RecordType.of(type + "Data", schema));
  }

  /** Checks both classes of {@code generator}, and returns whether it has a record. */
  private static boolean check(Generator generator) throws FormatterException {
    assertFormatted(generator.handlesSource());
    CHECKED.incrementAndGet();
    if (generator.records().isEmpty()) {
      return false;
    }
    assertFormatted(generator.recordSource());
    CHECKED.incrementAndGet();
    return true;
  }

  private static boolean check(String text) throws FormatterException, NameClashException {
    return check(generator("formats", "Format", "format.iris", text));
  }

  private static String repeat(int count, String text) {
    return IntStream.range(0, count).mapToObj(index -> text).collect(joining());
  }

  /** A spec whose fields are of every kind, some of them optional. */
  private static final class Fields {
    /** Readers whose values have each kind. */
    static final List<String> READERS =
        List.of(
            "int",
            "float",
            "word",
            "bigint",
            "matrix[1, 1] int",
            "matrix[1, 1] float",
            "choice { \"a\" => a { }, otherwise => b { } }");

    private final StringBuilder required = new StringBuilder("c: int\n");
    private final StringBuilder optional = new StringBuilder();
    private int labels;

    /** Adds a field of {@code reader} inside {@code depth} arrays. */
    void add(String name, String reader, int depth, boolean isOptional) {
      String declaration = ": " + repeat(depth, "[1] ") + reader + "\n";
      if (isOptional) {
        optional
            .append("  optional ")
            .append(name)
            .append(": after \"L")
            .append(labels++)
            .append("\" ");
        optional.append(declaration, 2, declaration.length());
      } else {
        required.append(name).append(declaration);
      }
    }

    String text() {
      return optional.isEmpty()
          ? required.toString()
          : required + "sections until eof {\n" + optional + "}\n";
    }
  }

  @Test
  void fieldsOfEveryKindAndWidth() throws FormatterException, NameClashException {
    for (String reader : Fields.READERS) {
      var fields = new Fields();
      for (int length = 1; length <= 130; length++) {
        String name = "n".repeat(length);
        fields.add(name + "_r", reader, 0, false);
        fields.add(name + "_a", reader, 3, false);
        fields.add(name + "_o", reader, 0, true);
        fields.add(name + "_d", reader, 7, true);
        fields.add(name + "_x", reader, 9, false);
      }
      // So many fields take more slots than a record has: the handles class gets a note instead.
      assertFalse(check(fields.text()), reader);
    }
  }

  @Test
  void recordsOfEveryWidth() throws FormatterException, NameClashException {
    String[] readers = {"int", "float", "word", "bigint"};
    int[] depths = {0, 2, 1, 0};
    for (int count = 1; count <= 4; count++) {
      for (int length = 1; length <= 60; length++) {
        var fields = new Fields();
        for (int index = 0; index < count; index++) {
          String name = "v" + index + "_" + "r".repeat(length);
          fields.add(name, readers[index], depths[index], index % 2 == 1);
        }
        assertTrue(check(fields.text()));
      }
    }
  }

  @Test
  void nestedRecordsOfEveryWidth() throws FormatterException, NameClashException {
    for (int length = 1; length <= 110; length++) {
      String name = "r".repeat(length);
      String text =
          name
              + ": [1] { a: int, b_c: float, d: { "
              + name
              + ": word, e: bigint } }\nz: { "
              + name
              + ": { } }\nsections until eof {\n  optional o_"
              + name
              + ": after \"o\" [1] { x: [1] { y: int } }\n}\n";
      assertTrue(check(text));
    }
  }

  /**
   * The deepest field that the declarations are checked at. A component's type grows by six columns
   * with each level, and google-java-format breaks it after each {@code <}, four columns further
   * in: from depth 23 on, every {@code <} of a component starts beyond column 100, so every level
   * breaks, and a deeper type adds only more of the same lines.
   */
  private static final int DEEPEST = 32;

  /** The depth from which on every handle is dynamic, whatever the depth. */
  private static final int DYNAMIC = 9;

  /** Readers whose Java types differ in form: an array, a qualified name and a plain one. */
  private static final List<String> FORMS = List.of("int", "word", "bigint", "matrix[1, 1] int");

  /** Checks the record of {@code text}, and the handles too where the depth can change them. */
  private static void checkAtDepth(int depth, String text)
      throws FormatterException, NameClashException {
    Generator generator = generator("formats", "Format", "format.iris", text);
    if (depth <= DYNAMIC) {
      assertFormatted(generator.handlesSource());
      CHECKED.incrementAndGet();
    }
    assertFormatted(generator.recordSource());
    CHECKED.incrementAndGet();
  }

  @Test
  void declarationsOfEveryDepthAndNameWidth() throws FormatterException, NameClashException {
    // Every form, required and optional, with names across the width of a line, in 3 records.
    for (int depth = 0; depth <= DEEPEST; depth++) {
      for (int part = 0; part < 3; part++) {
        var fields = new Fields();
        for (int length = 1 + part; length <= 90; length += 3) {
          for (int kind = 0; kind < 2 * FORMS.size(); kind += 1 + (depth + length) % 2) {
            String name = (char) ('p' + kind / 2) + "x".repeat(length - 1) + kind % 2;
            fields.add(name, FORMS.get(kind / 2), depth, kind % 2 == 1);
          }
        }
        checkAtDepth(depth, fields.text());
      }
    }
  }

  @Test
  void renamedDeclarationsOfEveryDepth() throws FormatterException, NameClashException {
    // Fields that need @FieldPath, with names up to 120 characters wide.
    for (int depth = 0; depth <= DEEPEST; depth++) {
      var fields = new Fields();
      for (int length = 1; length <= 120; length++) {
        int kind = (length + depth) % (2 * Fields.READERS.size());
        String name = "r_" + "y".repeat(length);
        fields.add(name, Fields.READERS.get(kind / 2), depth, kind % 2 == 1);
      }
      checkAtDepth(depth, fields.text());
    }
  }

  @Test
  void aSingleDeepComponent() throws FormatterException, NameClashException {
    // A record of one component, which has the whole line after the record's name to itself.
    for (int depth = 0; depth <= DEEPEST; depth++) {
      for (String reader : FORMS) {
        String declaration = ": " + repeat(depth, "[1] ") + reader + "\n";
        String after = ": after \"L\"" + declaration.substring(1);
        for (String name : List.of("v", "v".repeat(24))) {
          checkAtDepth(depth, name + declaration);
          checkAtDepth(depth, "sections until eof { optional " + name + after + "}");
        }
        checkAtDepth(depth, "r_v" + declaration);
      }
    }
  }

  @Test
  void recordsOfTheMostSlots() throws FormatterException, NameClashException {
    String ints =
        IntStream.range(0, 126).mapToObj(index -> "v" + index + ": int\n").collect(joining());
    assertTrue(check(ints + "w0: word\n"));
    assertTrue(check(ints + "w0: word\nw1: word\n"));
    assertFalse(check(ints + "w0: word\nw1: word\nw2: word\n"));
    // A nested record of too many slots is an untyped value, and leaves the root its type.
    assertTrue(check("r: {\n" + ints + "w0: word\nw1: word\nw2: word\n}\n"));
  }

  @Test
  void librariesOfEveryWidth() throws FormatterException, NameClashException {
    for (int length = 1; length <= 110; length++) {
      String name = "l".repeat(length);
      var library = new Generator.Declaration(name + ".iris", "library " + name + "\nlet a = 1\n");
      var second = new Generator.Declaration("b.iris", "library other_" + name + "\n");
      check(generator("formats", "Format", "format.iris", "a: int\n", library));
      check(generator("formats", "Format", "format.iris", "a: int\n", library, second));
      check(generator("formats", "Format", "f.iris", "a: int\n" + repeat(1000, "#\n"), library));
    }
  }

  @Test
  void specsOfEveryLineWidthAndCount() throws FormatterException, NameClashException {
    for (int length = 1; length <= 110; length++) {
      check("n".repeat(length) + ": int\n");
      check("a: int\n" + "#".repeat(length) + "\n");
      check(repeat(3, "#\n") + "#".repeat(length) + "\na: int\n");
    }
    // Lines whose literals are short enough to fill lines with.
    for (int count = 0; count <= 40; count++) {
      check(repeat(count, "#\n") + "a:int\n");
      check(repeat(count, "#\n") + "a:int");
    }
    check("a:int\n\n\n");
    check("#\na: int");
  }

  @Test
  void specsOfMoreLinesThanOneMethodHolds() throws FormatterException, NameClashException {
    for (int count : new int[] {999, 1000, 1001, 2001, 2002}) {
      check(repeat(count - 1, "#\n") + "a: int\n");
    }
  }

  @Test
  void pathsAndTypesOfEveryWidth() throws FormatterException, NameClashException {
    for (int length = 1; length <= 150; length++) {
      String path = "p".repeat(length) + ".iris";
      String spaced =
          IntStream.range(0, length).mapToObj(index -> "d" + index).collect(joining(" "));
      // Runs of spaces, where a comment may wrap between two of them
      String doubled = "a  b ".repeat(length / 5 + 1) + "file.iris";
      check(generator("formats", "Format", path, "a: int\n"));
      check(generator("formats", "Format", spaced + "/f.iris", "a: int\n"));
      check(generator("", "Format", spaced, "a: int\n"));
      check(generator("probe", "PathProbe", doubled, "a: word\n"));
    }
    for (int length = 1; length <= 130; length++) {
      String type = "T" + "t".repeat(length - 1);
      check(generator("formats", type, "format.iris", "a: int\n"));
      check(generator("dev.gecode.formats", type, "format.iris", "a_b: int\n"));
    }
    for (String path :
        List.of(
            "a  b/c\td\"e\\f.iris",
            "*/ @see {@code x} <pre>.iris",
            "été/😀.iris",
            "x ".repeat(60) + "y.iris")) {
      check(generator("formats", "Format", path, "a: int\n"));
    }
  }
}
