package dev.gecode.iris.driver;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

class DriverTest {
  @TempDir Path directory;
  private String valid = "";
  private String invalid = "";
  private String input = "";

  @BeforeEach
  void writeSpecs() throws IOException {
    valid = Files.writeString(directory.resolve("valid.iris"), "n: int\n").toString();
    invalid = Files.writeString(directory.resolve("invalid.iris"), "\n\nn int\n").toString();
    input = Files.writeString(directory.resolve("input"), "5\n").toString();
  }

  /** The exit status of a request and what it wrote to standard output. */
  private record Result(int status, String document) {}

  private static Result run(String... args) {
    return run(new ByteArrayOutputStream(), args);
  }

  private static Result run(ByteArrayOutputStream errors, String... args) {
    var out = new ByteArrayOutputStream();
    var err = new PrintStream(errors, true, UTF_8);
    int status = Driver.run(args, out, err);
    return new Result(status, out.toString(UTF_8));
  }

  /** Returns a path as a JSON document spells it. */
  private static String escaped(String path) {
    return path.replace("\\", "\\\\");
  }

  @Test
  void answersAValidSpec() {
    assertEquals(new Result(0, "{\"iris\":\"1.0\",\"parsed\":true}\n"), run("parse", valid));
    assertEquals(run("parse", valid), run("parse", valid, "--params", " { } ", "--version", "1.0"));
  }

  @Test
  void writesTheCanonicalErrorDocument() {
    Result result = run("parse", invalid);
    assertEquals(1, result.status());
    assertTrue(
        result.document().startsWith("{\"iris\":\"1.0\",\"code\":\"E-SOURCE-SYNTAX\""),
        result.document());
    assertTrue(
        result.document().contains("\"origin\":\"" + escaped(invalid) + "\""), result.document());
    assertTrue(result.document().endsWith("\"instance\":null,\"context\":[]}\n"));
  }

  @Test
  void escapesTheErrorDocument() throws IOException {
    Path spec = directory.resolve("escapes.iris");
    Files.writeString(spec, "line \"{\\t\\\"å\\\"\"\n");
    Result result = run("parse", spec.toString());
    assertEquals(1, result.status());
    assertTrue(
        result.document().contains("\"message\":\"malformed pattern \\\"{\\t\\\"å\\\"\\\": "),
        result.document());
    assertTrue(
        result.document().contains("\"start\":5,\"end\":16,\"line\":1,\"column\":6"),
        result.document());
  }

  @Test
  void writesTheDataDocument() {
    String document =
        "{\"iris\":\"1.0\",\"schema\":{\"record\":[[\"n\",\"int\"]]},\"data\":{\"n\":5}}\n";
    assertEquals(new Result(0, document), run("read", valid, input));
    assertEquals(new Result(0, document), run("read", valid, input, "--version", "1.0"));
    assertEquals(new Result(0, document), run("read", valid, input, "--params", "{}"));
  }

  @Test
  void writesTheErrorDocumentOfARead() throws IOException {
    String empty = Files.writeString(directory.resolve("empty"), "").toString();
    Result result = run("read", valid, empty);
    assertEquals(1, result.status());
    assertTrue(
        result.document().startsWith("{\"iris\":\"1.0\",\"code\":\"E-INPUT-MISSING\""),
        result.document());
    assertTrue(result.document().contains("\"origin\":\"" + escaped(empty) + "\""));
    assertTrue(result.document().contains("\"path\":[\"n\"]"), result.document());
  }

  @ParameterizedTest
  @ValueSource(strings = {"parse", "read", "read_all", "catalog", "dzn"})
  void answersAnotherVersionWithACallerErrorBeforeLoadingFiles(String operation) {
    for (String version : List.of("0.1", "9.9")) {
      var args = new ArrayList<>(List.of(operation, directory.resolve("missing.iris").toString()));
      if (!operation.equals("parse")) {
        args.add(directory.resolve("missing-input").toString());
      }
      args.addAll(List.of("--version", version));
      Result result = run(args.toArray(String[]::new));
      assertEquals(1, result.status());
      assertTrue(
          result
              .document()
              .startsWith("{\"iris\":\"1.0\",\"code\":\"E-CALL-VERSION\",\"class\":\"caller\""),
          result.document());
      assertTrue(
          result
              .document()
              .endsWith(
                  "\"spec_span\":null,\"input_span\":null,\"path\":null,\"instance\":null,"
                      + "\"context\":[]}\n"),
          result.document());
    }
  }

  private String file(String name, String text) throws IOException {
    return Files.writeString(directory.resolve(name), text).toString();
  }

  @Test
  void passesParamsInOrder() throws IOException {
    String spec = file("params.iris", "param k: int = 1\nn: int\ns = n + k\n");
    assertTrue(run("read", spec, input).document().contains("\"s\":6"));
    String given = "{\"k\":\"\\u0037\"}";
    assertTrue(run("read", spec, input, "--params", given).document().contains("\"s\":12"));
    for (String operation : List.of("read", "read_all", "catalog", "dzn")) {
      assertEquals(0, run(operation, spec, input, "--params", given).status());
      Result rejected = run(operation, spec, input, "--params", "{\"z\":\"1\",\"a\":\"2\"}");
      assertEquals(1, rejected.status());
      assertTrue(rejected.document().contains("E-CALL-PARAMETER"), rejected.document());
      assertTrue(rejected.document().contains("'z'"), rejected.document());
    }
  }

  @Test
  void writesDzn() throws IOException {
    assertEquals(new Result(0, "n = 5;\n"), run("dzn", valid, input));
    String many = file("many.iris", "instances key n { n: int }\n");
    String two = file("two", "5 6\n");
    String key = "{\"key_int\":6}";
    assertEquals(new Result(0, "n = 6;\n"), run("dzn", many, two, "--selector", key));
    Result name = run("dzn", file("var.iris", "var: int\n"), input);
    assertEquals(1, name.status());
    assertTrue(name.document().contains("E-EXPORT-NAME"), name.document());
  }

  /** The library files come before the reader spec, in the order of the command line. */
  @Test
  void readsLibrariesInOrder() throws IOException {
    String spec = file("limits.iris", "n: 0..A.top\nm = B.top\n");
    String a = file("a.iris-library", "library A\nlet top = 5\n");
    String b = file("b.iris-library", "library B\nlet top = 9\n");
    Result both = run("read", spec, input, "--library", a, "--library", b);
    assertTrue(both.document().contains("\"data\":{\"n\":5,\"m\":9}"), both.document());
    assertEquals(0, run("parse", spec, "--library", a, "--library", b).status());
    assertTrue(run("parse", spec, "--library", a).document().contains("E-SOURCE-LIBRARY"));
    String bad = file("bad.iris-library", "library C\nlet top = 1 + 1\n");
    Result first = run("parse", invalid, "--library", bad, "--library", "missing");
    assertEquals(1, first.status());
    assertTrue(first.document().contains("E-LIBRARY-SYNTAX"), first.document());
    assertTrue(first.document().contains("\"origin\":\"" + escaped(bad)), first.document());
    assertStops("io", "parse", invalid, "--library", directory.resolve("missing").toString());
  }

  @Test
  void stopsOnAHugeCountOfNothing() throws IOException {
    String spec = file("nothing.iris", "n: int\ninstances n { a = 1 }\n");
    String huge = file("huge", "9000000000000000000\n");
    for (String operation : List.of("read", "read_all", "catalog", "dzn")) {
      assertStops("resource", operation, spec, huge);
    }
  }

  @Test
  void writesTheCatalogDocument() {
    String document = "{\"iris\":\"1.0\",\"catalog\":[{\"index\":0,\"rejection\":null}]}\n";
    assertEquals(new Result(0, document), run("catalog", valid, input));
    assertEquals(new Result(0, document), run("catalog", valid, input, "--format", "json"));
  }

  @Test
  void writesEveryInstance() throws IOException {
    String numbers =
        Files.writeString(directory.resolve("numbers.iris"), "instances key n { n: int }\n")
            .toString();
    String two = Files.writeString(directory.resolve("two"), "5 6\n").toString();
    String schema = "{\"record\":[[\"n\",\"int\"]]}";
    assertEquals(
        new Result(
            0,
            "{\"iris\":\"1.0\",\"schema\":{\"array\":"
                + schema
                + "},\"data\":[{\"n\":5},{\"n\":6}]}\n"),
        run("read_all", numbers, two));
    String second = "{\"iris\":\"1.0\",\"schema\":" + schema + ",\"data\":{\"n\":6}}\n";
    for (String selector : List.of("{\"index\":1}", " { \"key_int\" : 6 } ")) {
      assertEquals(new Result(0, second), run("read", numbers, two, "--selector", selector));
    }
    Result wrongType = run("read", numbers, two, "--selector", "{\"key_string\":\"6\"}");
    assertEquals(1, wrongType.status());
    assertTrue(wrongType.document().contains("E-CALL-SELECTOR"), wrongType.document());
  }

  @ParameterizedTest
  @ValueSource(
      strings = {
        "",
        "{}",
        "0",
        "{\"index\":-1}",
        "{\"index\":\"0\"}",
        "{\"index\":1.0}",
        "{\"index\":01}",
        "{\"index\":9223372036854775808}",
        "{\"index\":}",
        "{\"key\":1}",
        "{\"key_int\":-}",
        "{\"key_int\":\"1\"}",
        "{\"key_string\":1}",
        "{\"index\":0,\"key_int\":1}",
        "{\"index\":0} x",
      })
  void rejectsMalformedSelectors(String selector) {
    assertEquals(new Result(2, ""), run("read", valid, input, "--selector", selector));
  }

  @ParameterizedTest
  @ValueSource(strings = {"read_all", "catalog"})
  void writesTheErrorDocumentOfAnyOperation(String operation) throws IOException {
    String word = Files.writeString(directory.resolve("word"), "a\n").toString();
    Result result = run(operation, valid, word);
    assertEquals(1, result.status());
    assertTrue(result.document().contains("E-INPUT-TOKEN"), result.document());
  }

  @ParameterizedTest
  @ValueSource(
      strings = {
        "",
        "[]",
        "{\"a\":1}",
        "{\"a\":\"1\",\"a\":\"2\"}",
        "{\"a\":\"\\ud83d\"}",
        "{\"a\":\"\\ude00\\ud83d\"}",
        "{\"a\":\"1\"} x",
        "{\"a\":\"1\",}",
        "{\"a\":\"\\q\"}",
      })
  void rejectsMalformedParams(String params) {
    assertEquals(new Result(2, ""), run("read", valid, input, "--params", params));
  }

  /** Parses directly, as the command line of a non-UTF-8 platform cannot carry these digits. */
  @ParameterizedTest
  @ValueSource(strings = {"{\"a\":\"\\u００４１\"}", "{\"a\":\"\\u٠٠٤١\"}"})
  void rejectsEscapesWithNonAsciiDigits(String params) {
    assertThrows(IllegalArgumentException.class, () -> Json.params(params));
  }

  /** Runs {@code args}, which must exit with status 3 and a stop document of {@code kind}. */
  private static void assertStops(String kind, String... args) {
    Result result = run(args);
    assertEquals(3, result.status());
    assertTrue(
        result
            .document()
            .startsWith("{\"iris\":\"1.0\",\"stop\":{\"kind\":\"" + kind + "\",\"message\":\""),
        result.document());
    assertTrue(result.document().endsWith("\"}}\n"), result.document());
  }

  @ParameterizedTest
  @ValueSource(strings = {"read", "read_all", "catalog", "dzn"})
  void stopsOnAnUnreadableInput(String operation) {
    assertStops("io", operation, valid, directory.resolve("missing").toString());
  }

  @Test
  void stopsOnAReaderSpecThatNestsTooDeep() throws IOException {
    Path deep = directory.resolve("deep.iris");
    Files.writeString(deep, "x: " + "[1] ".repeat(300) + "int\n");
    assertStops("resource", "parse", deep.toString());
  }

  @Test
  void reportsAnInvalidSpecBeforeReadingTheInput() {
    assertEquals(1, run("read", invalid, "input-that-does-not-exist").status());
  }

  @Test
  void stopsOnAnUnreadableSpec() {
    assertStops("io", "parse", directory.resolve("missing.iris").toString());
  }

  @Test
  void rejectsMisuse() {
    assertEquals(new Result(2, ""), run());
    assertEquals(new Result(2, ""), run("parse"));
    assertEquals(new Result(2, ""), run("check", valid));
    assertEquals(new Result(2, ""), run("parse", "--version"));
    assertEquals(new Result(2, ""), run("read", valid));
    assertEquals(new Result(2, ""), run("read", valid, "--version", "1.0"));
    assertEquals(new Result(2, ""), run("parse", valid, "extra"));
    assertEquals(new Result(2, ""), run("parse", valid, "--unknown", "1"));
    assertEquals(new Result(2, ""), run("parse", valid, "--version"));
    assertEquals(new Result(2, ""), run("parse", valid, "--version", "1.0", "--version", "1.0"));
    assertEquals(new Result(2, ""), run("parse", valid, "--params", "{\"a\":\"1\"}"));
    assertEquals(new Result(2, ""), run("parse", valid, "--format", "json"));
    assertEquals(new Result(2, ""), run("read", valid, "in", "--format", "json"));
    for (String operation : List.of("read_all", "catalog")) {
      assertEquals(new Result(2, ""), run(operation, valid, input, "--selector", "{\"index\":0}"));
    }
    assertEquals(new Result(2, ""), run("parse", valid, "--selector", "{\"index\":0}"));
    assertEquals(new Result(2, ""), run("catalog", valid, "in", "--format", "xml"));
    assertEquals(new Result(2, ""), run("catalog", valid, "in", "--format"));
  }

  @Test
  void aCatalogInDznIsMisuse() {
    var errors = new ByteArrayOutputStream();
    assertEquals(new Result(2, ""), run(errors, "catalog", valid, "in", "--format", "dzn"));
    String diagnostic = errors.toString(UTF_8);
    assertTrue(diagnostic.contains("no dzn form"), diagnostic);
  }
}
