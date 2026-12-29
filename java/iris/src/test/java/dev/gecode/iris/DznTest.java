package dev.gecode.iris;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.EnabledIfEnvironmentVariable;
import org.junit.jupiter.api.io.TempDir;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;
import org.junit.jupiter.params.provider.ValueSource;

/** The dzn of data, and its loading into MiniZinc where {@code IRIS_MINIZINC} names it. */
class DznTest {
  /** Two levels of rows, with an empty row at each. */
  private static final String NESTED_SPEC =
      """
      n: 0..
      shops: [n] {
        m: 0..
        jobs: [m] { k: 0.., name: word, steps: [k] { machine: int, time: float } }
      }
      grid: [2] [until 0] int
      """;

  private static final String NESTED_INPUT = "3 2 1 a 4 2.5 0 b 0 1 2 c 5 1 6 1e20 7 8 0 0";

  private static final String CHOICE_SPEC =
      """
      n: 0..
      clauses: [n] {
        kind: choice {
          "h" => hard { size: int }
          "s" => soft { weight: bigint, size: int, note: word }
        }
      }
      only: [2] choice { "h" => hard { size: int }, "s" => soft { weight: bigint } }
      """;

  private static String dzn(String spec, String input) {
    return Spec.parse(spec).read(input).toDzn();
  }

  private static IrisError error(String spec, String input) {
    Data data = Spec.parse(spec).read(input, "in");
    IrisError error = assertThrows(IrisException.class, data::toDzn).error();
    assertNull(error.specSpan());
    assertNull(error.inputSpan());
    return error;
  }

  private static void assertError(ErrorCode code, String path, String spec, String input) {
    IrisError error = error(spec, input);
    assertEquals(code, error.code(), error.message());
    List<PathElement> at = error.path();
    assertEquals(path, at == null ? "null" : PathElement.text(at));
  }

  @Test
  void eachLevelHasOneArrayOfOffsets() {
    assertEquals(
        """
        n = 3;
        shops_m = [2, 0, 1];
        shops_jobs_offsets = [0, 2, 2, 3];
        shops_jobs_k = [1, 0, 2];
        shops_jobs_name = ["a", "b", "c"];
        shops_jobs_steps_offsets = [0, 1, 1, 3];
        shops_jobs_steps_machine = [4, 5, 6];
        shops_jobs_steps_time = [2.5, 1.0, 1.0e+20];
        grid_offsets = [0, 2, 2];
        grid_values = [7, 8];
        """,
        dzn(NESTED_SPEC, NESTED_INPUT));
  }

  @Test
  void aLevelWithoutElementsKeepsItsArrays() {
    assertEquals(
        """
        n = 0;
        shops_m = [];
        shops_jobs_offsets = [0];
        shops_jobs_k = [];
        shops_jobs_name = [];
        shops_jobs_steps_offsets = [0];
        shops_jobs_steps_machine = [];
        shops_jobs_steps_time = [];
        grid_offsets = [0, 0, 0];
        grid_values = [];
        """,
        dzn(NESTED_SPEC, "0 0 0"));
  }

  @Test
  void aChoiceIsARecordOfEveryField() {
    assertEquals(
        """
        n = 2;
        clauses_kind = [(tag: "hard", size: 3, weight: <>, note: <>), \
        (tag: "soft", size: 4, weight: "99999999999999999999", note: "x")];
        only = [(tag: "soft", size: <>, weight: "7"), (tag: "hard", size: 1, weight: <>)];
        """,
        dzn(CHOICE_SPEC, "2 h 3 s 99999999999999999999 4 x s 007 h 1"));
  }

  @Test
  void matricesAndAbsentScalarsKeepTheirForm() {
    assertEquals(
        """
        m = array2d(1..2, 1..3, [1, 2, 3, 4, 5, 6]);
        z = array2d(1..0, 1..2, []);
        k = [<>, 5];
        a = <>;
        """,
        dzn(
            """
            m: matrix[2, 3] int
            z: matrix[0, 2] int
            sections until eof { k: "K" keyed 1..2 of int, optional a: "A" int }
            """,
            "1 2 3 4 5 6\nK 2 5\n"));
  }

  @ParameterizedTest
  @CsvSource({
    "0, 0.0",
    "-0, -0.0",
    "5, 5.0",
    "0.1, 0.1",
    "0.0001, 0.0001",
    "0.00001, 1.0e-05",
    "-1.25e-7, -1.25e-07",
    "1e15, 1000000000000000.0",
    "9007199254740993, 9007199254740992.0",
    "12345678901234567, 12345678901234568.0",
    "1e16, 10000000000000000.0",
    "1e17, 1.0e+17",
    "1.5e300, 1.5e+300",
    "5e-324, 5.0e-324",
    "2.2250738585072014e-308, 2.2250738585072014e-308",
    "1.7976931348623157e308, 1.7976931348623157e+308",
  })
  void aFloatHasAPointAndADigitAfterIt(String input, String expected) {
    assertEquals("x = " + expected + ";\n", dzn("x: float\n", input));
  }

  @Test
  void aStringEscapesItsControls() {
    // An input cannot hold every character, but a literal can.
    assertEquals(
        "x = \"\\\"\\\\\\n\\t\\x0d\\x1f\u007få😀\";\n",
        dzn("x = \"\\\"\\\\\\n\\t\\r\\u{1f}\u007få😀\"\n", ""));
  }

  @Test
  void everyNameIsCheckedBeforeAnyValue() {
    assertError(
        ErrorCode.E_EXPORT_NAME,
        "jobs.steps",
        "jobs_steps_offsets = \"\\u{0}\"\njobs: [1] { steps: [1] int }\n",
        "1");
    assertError(ErrorCode.E_EXPORT_NAME, "array", "a = 1\narray = 2\n", "");
    assertError(ErrorCode.E_EXPORT_NAME, "p.var", "p: { a: int, var: int }\n", "1 2");
    assertError(ErrorCode.E_EXPORT_NAME, "_a", "_a: int\n", "1");
    assertError(ErrorCode.E_EXPORT_NAME, "c.tag", "c: choice { \"a\" => a { tag: int } }\n", "a 1");
    assertError(ErrorCode.E_EXPORT_NAME, "a.b", "a_b_offsets: int\na: [1] { b: [1] int }\n", "1 2");
  }

  @ParameterizedTest
  @ValueSource(
      strings = {
        "x: { a: [0] int }\n",
        "x: [0] { a: matrix[1, 1] int }\n",
        "x: [0] choice { \"a\" => a { p: [1] int } }\n",
        "x: [0] choice { \"a\" => a { p: int }, \"b\" => b { p: float } }\n",
      })
  void aShapeWithoutAFormFailsForAnyValue(String spec) {
    String path = spec.contains("choice") ? "x" : spec.startsWith("x: {") ? "x" : "x.a";
    assertError(ErrorCode.E_EXPORT_SCHEMA, path, spec, "");
  }

  @Test
  void aStringWithNulIsNamedByItsPath() {
    assertError(
        ErrorCode.E_EXPORT_VALUE,
        "x[1].b",
        """
        x: [2] choice { "a" => a { b = "" }, "z" => z { b = "\\u{0}" } }
        y = "\\u{0}"
        """,
        "a z");
  }

  @Test
  void anInstanceExportsLikeTheDataOfItsSpec() {
    Instances all = Spec.parse("instances { n: int }\n").readAll("1 2");
    assertEquals("n = 2;\n", all.get(1).toDzn());
  }

  /** Runs MiniZinc on {@code model} with the dzn of {@code input} and returns what it prints. */
  private static String solve(Path directory, String model, String spec, String input)
      throws IOException, InterruptedException {
    Path file =
        Files.writeString(directory.resolve("model.mzn"), model + "solve satisfy;\n", UTF_8);
    Path data = Files.writeString(directory.resolve("data.dzn"), dzn(spec, input), UTF_8);
    Process process =
        new ProcessBuilder(
                System.getenv("IRIS_MINIZINC"),
                "--solution-separator",
                "",
                file.toString(),
                data.toString())
            .redirectErrorStream(true)
            .start();
    String output = new String(process.getInputStream().readAllBytes(), UTF_8);
    assertEquals(0, process.waitFor(), output);
    return output.strip();
  }

  @Test
  @EnabledIfEnvironmentVariable(named = "IRIS_MINIZINC", matches = ".+")
  void miniZincRebuildsTheRows(@TempDir Path directory) throws Exception {
    String model =
        """
        int: n; array[int] of int: shops_m; array[int] of int: shops_jobs_offsets;
        array[int] of int: shops_jobs_k; array[int] of string: shops_jobs_name;
        array[int] of int: shops_jobs_steps_offsets; array[int] of int: shops_jobs_steps_machine;
        array[int] of float: shops_jobs_steps_time;
        array[int] of int: grid_offsets; array[int] of int: grid_values;
        output ["\\(s)\\(shops_jobs_name[j])\\([shops_jobs_steps_machine[k]
            | k in shops_jobs_steps_offsets[j] + 1 .. shops_jobs_steps_offsets[j + 1]]) "
          | s in 1..n, j in shops_jobs_offsets[s] + 1 .. shops_jobs_offsets[s + 1]]
          ++ [show(shops_jobs_steps_time[3] = 1e20), show(length(grid_values))];
        """;
    assertEquals(
        "1a[4] 1b[] 3c[5, 6] true2",
        solve(directory, model, NESTED_SPEC, NESTED_INPUT).replace("\"", ""));
  }

  @Test
  @EnabledIfEnvironmentVariable(named = "IRIS_MINIZINC", matches = ".+")
  void miniZincReadsChoicesAndExactWeights(@TempDir Path directory) throws Exception {
    String model =
        """
        int: n;
        array[int] of record(string: tag, opt int: size, opt string: weight, opt string: note):
          clauses_kind;
        array[int] of record(string: tag, opt int: size, opt string: weight): only;
        output ["\\(c.tag) \\(c.size) \\(c.weight) \\(c.note);" | c in clauses_kind]
          ++ ["\\(c.tag) \\(c.size) \\(c.weight);" | c in only];
        """;
    assertEquals(
        "hard 3 <> <>;soft 4 99999999999999999999 x;soft <> 7;hard 1 <>;",
        solve(directory, model, CHOICE_SPEC, "2 h 3 s 99999999999999999999 4 x s 007 h 1")
            .replace("\"", ""));
  }

  @Test
  @EnabledIfEnvironmentVariable(named = "IRIS_MINIZINC", matches = ".+")
  void miniZincReadsTheScalars(@TempDir Path directory) throws Exception {
    String model =
        """
        float: a; float: b; float: c; string: s; bool: t; array[int, int] of int: m;
        output [show([a = -1e-5, b = 12345678901234568.0, c = 1.7976931348623157e308, t]),
          " ", show(string_length(s)), " ", show(card(index_set_2of2(m)))];
        """;
    assertEquals(
        "[true, true, true, true] 6 2",
        solve(
            directory,
            model,
            """
            a: float
            b: float
            c: float
            m: matrix[1, 2] int
            s = "\\"\\\\\\n\\t\\r\\u{1f}"
            t = a < b
            """,
            "-1e-5 12345678901234567 1.7976931348623157e308 1 2"));
  }
}
