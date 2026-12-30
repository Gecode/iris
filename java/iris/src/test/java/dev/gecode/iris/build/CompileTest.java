package dev.gecode.iris.build;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertLinesMatch;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.MethodInvocationTree;
import com.sun.source.util.JavacTask;
import com.sun.source.util.TreePathScanner;
import com.sun.source.util.Trees;
import java.io.File;
import java.io.IOException;
import java.net.URI;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.TimeUnit;
import javax.tools.Diagnostic;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.SimpleJavaFileObject;
import javax.tools.ToolProvider;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Compiles user code against the builder: what {@code get} returns for each handle, the code that
 * javac rejects, and the absence that NullAway reports in JSpecify mode.
 */
class CompileTest {
  private static final String IMPORTS =
      """
      import static dev.gecode.iris.build.Iris.*;

      import dev.gecode.iris.Data;
      import dev.gecode.iris.Params;
      import dev.gecode.iris.Value;
      import dev.gecode.iris.build.*;
      import java.util.List;
      import org.jspecify.annotations.NullMarked;
      import org.jspecify.annotations.Nullable;

      """;

  private static final class Source extends SimpleJavaFileObject {
    private final String text;

    Source(String name, String text) {
      super(URI.create("string:///" + name + ".java"), Kind.SOURCE);
      this.text = text;
    }

    @Override
    public CharSequence getCharContent(boolean ignoreEncodingErrors) {
      return text;
    }
  }

  private static JavacTask task(DiagnosticCollector<JavaFileObject> diagnostics, Source source) {
    JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
    List<String> options =
        List.of(
            "-proc:none", "--release", "27", "-classpath", System.getProperty("java.class.path"));
    return (JavacTask) compiler.getTask(null, null, diagnostics, options, null, List.of(source));
  }

  /** The type of each {@code get(...)} call in {@code body}, by the text of its argument. */
  private static Map<String, String> typesOfGet(String body) throws IOException {
    Source source = new Source("Types", IMPORTS + "class Types {\n" + body + "\n}\n");
    DiagnosticCollector<JavaFileObject> diagnostics = new DiagnosticCollector<>();
    JavacTask task = task(diagnostics, source);
    Iterable<? extends CompilationUnitTree> units = task.parse();
    task.analyze();
    assertEquals(List.of(), diagnostics.getDiagnostics());
    Trees trees = Trees.instance(task);
    Map<String, String> types = new LinkedHashMap<>();
    for (CompilationUnitTree unit : units) {
      new TreePathScanner<Void, Void>() {
        @Override
        public Void visitMethodInvocation(MethodInvocationTree call, Void unused) {
          if (call.getMethodSelect() instanceof MemberSelectTree select
              && select.getIdentifier().contentEquals("get")
              && select.getExpression().toString().equals("data")) {
            types.put(
                call.getArguments().getFirst().toString(),
                String.valueOf(trees.getTypeMirror(getCurrentPath()))
                    .replace("@org.jspecify.annotations.Nullable", "@Nullable"));
          }
          return super.visitMethodInvocation(call, null);
        }
      }.scan(unit, null);
    }
    return types;
  }

  private static List<String> lines(Map<String, String> types) {
    return types.entrySet().stream().map(type -> type.getKey() + " " + type.getValue()).toList();
  }

  /** The error messages that javac reports for {@code body}, by line of the body. */
  private static Map<Long, String> errors(String body) {
    String prefix = IMPORTS + "class Errors {\n";
    long offset = prefix.lines().count();
    Source source = new Source("Errors", prefix + body + "\n}\n");
    DiagnosticCollector<JavaFileObject> diagnostics = new DiagnosticCollector<>();
    task(diagnostics, source).call();
    Map<Long, String> errors = new TreeMap<>();
    for (Diagnostic<? extends JavaFileObject> diagnostic : diagnostics.getDiagnostics()) {
      if (diagnostic.getKind() == Diagnostic.Kind.ERROR) {
        errors.merge(
            diagnostic.getLineNumber() - offset,
            diagnostic.getMessage(null),
            (a, b) -> a + "\n" + b);
      }
    }
    return errors;
  }

  @Test
  void getReturnsTheTypeOfTheHandle() throws IOException {
    Map<String, String> types =
        typesOfGet(
            """
            void m(Data data) {
              data.get(intField("a"));
              data.get(int1("a"));
              data.get(int3("a"));
              data.get(intN("a", 5));
              data.get(optional(intField("a")));
              data.get(optionalInt2("a"));
              data.get(bigintField("a"));
              data.get(bigint1("a"));
              data.get(bigint3("a"));
              data.get(bigintN("a", 5));
              data.get(optional(bigintField("a")));
              data.get(optionalBigint2("a"));
              data.get(floatField("a"));
              data.get(float1("a"));
              data.get(float3("a"));
              data.get(floatN("a", 5));
              data.get(optional(floatField("a")));
              data.get(optionalFloat2("a"));
              data.get(boolField("a"));
              data.get(bool1("a"));
              data.get(bool3("a"));
              data.get(boolN("a", 5));
              data.get(optional(boolField("a")));
              data.get(optionalBool2("a"));
              data.get(stringField("a"));
              data.get(string1("a"));
              data.get(string3("a"));
              data.get(stringN("a", 5));
              data.get(optional(stringField("a")));
              data.get(optionalString2("a"));
              data.get(recordField("a"));
              data.get(record1("a"));
              data.get(record3("a"));
              data.get(recordN("a", 5));
              data.get(optional(recordField("a")));
              data.get(optionalRecord2("a"));
              data.get(variantField("a"));
              data.get(variant1("a"));
              data.get(variant3("a"));
              data.get(variantN("a", 5));
              data.get(optional(variantField("a")));
              data.get(optionalVariant2("a"));
              data.get(intMatrixField("a"));
              data.get(intMatrix1("a"));
              data.get(intMatrix3("a"));
              data.get(intMatrixN("a", 5));
              data.get(optional(intMatrixField("a")));
              data.get(optionalIntMatrix2("a"));
              data.get(bigintMatrixField("a"));
              data.get(bigintMatrix1("a"));
              data.get(bigintMatrix3("a"));
              data.get(bigintMatrixN("a", 5));
              data.get(optional(bigintMatrixField("a")));
              data.get(optionalBigintMatrix2("a"));
              data.get(floatMatrixField("a"));
              data.get(floatMatrix1("a"));
              data.get(floatMatrix3("a"));
              data.get(floatMatrixN("a", 5));
              data.get(optional(floatMatrixField("a")));
              data.get(optionalFloatMatrix2("a"));
              data.get(dynamic("a"));
              data.get(new Shop().machine);
            }

            static final class Shop {
              final IntField<List<long[]>> machine = int2("jobs.steps.machine");
            }
            """);
    Map<String, String> expected = new LinkedHashMap<>();
    expected.put("intField(\"a\")", "java.lang.Long");
    expected.put("int1(\"a\")", "long[]");
    expected.put("int3(\"a\")", "java.util.List<java.util.List<long[]>>");
    expected.put("intN(\"a\", 5)", "dev.gecode.iris.Values");
    expected.put("optional(intField(\"a\"))", "java.lang.Long");
    expected.put(
        "optionalInt2(\"a\")",
        "java.util.List<java.util.@Nullable List<java.lang.@Nullable Long>>");
    expected.put("bigintField(\"a\")", "java.math.BigInteger");
    expected.put("bigint1(\"a\")", "java.util.List<java.math.BigInteger>");
    expected.put(
        "bigint3(\"a\")", "java.util.List<java.util.List<java.util.List<java.math.BigInteger>>>");
    expected.put("bigintN(\"a\", 5)", "dev.gecode.iris.Values");
    expected.put("optional(bigintField(\"a\"))", "java.math.BigInteger");
    expected.put(
        "optionalBigint2(\"a\")",
        "java.util.List<java.util.@Nullable List<java.math.@Nullable BigInteger>>");
    expected.put("floatField(\"a\")", "java.lang.Double");
    expected.put("float1(\"a\")", "double[]");
    expected.put("float3(\"a\")", "java.util.List<java.util.List<double[]>>");
    expected.put("floatN(\"a\", 5)", "dev.gecode.iris.Values");
    expected.put("optional(floatField(\"a\"))", "java.lang.Double");
    expected.put(
        "optionalFloat2(\"a\")",
        "java.util.List<java.util.@Nullable List<java.lang.@Nullable Double>>");
    expected.put("boolField(\"a\")", "java.lang.Boolean");
    expected.put("bool1(\"a\")", "java.util.List<java.lang.Boolean>");
    expected.put(
        "bool3(\"a\")", "java.util.List<java.util.List<java.util.List<java.lang.Boolean>>>");
    expected.put("boolN(\"a\", 5)", "dev.gecode.iris.Values");
    expected.put("optional(boolField(\"a\"))", "java.lang.Boolean");
    expected.put(
        "optionalBool2(\"a\")",
        "java.util.List<java.util.@Nullable List<java.lang.@Nullable Boolean>>");
    expected.put("stringField(\"a\")", "java.lang.String");
    expected.put("string1(\"a\")", "java.util.List<java.lang.String>");
    expected.put(
        "string3(\"a\")", "java.util.List<java.util.List<java.util.List<java.lang.String>>>");
    expected.put("stringN(\"a\", 5)", "dev.gecode.iris.Values");
    expected.put("optional(stringField(\"a\"))", "java.lang.String");
    expected.put(
        "optionalString2(\"a\")",
        "java.util.List<java.util.@Nullable List<java.lang.@Nullable String>>");
    expected.put("recordField(\"a\")", "dev.gecode.iris.Value.RecordValue");
    expected.put("record1(\"a\")", "java.util.List<dev.gecode.iris.Value.RecordValue>");
    expected.put(
        "record3(\"a\")",
        "java.util.List<java.util.List<java.util.List<dev.gecode.iris.Value.RecordValue>>>");
    expected.put("recordN(\"a\", 5)", "dev.gecode.iris.Values");
    expected.put("optional(recordField(\"a\"))", "dev.gecode.iris.Value.RecordValue");
    expected.put(
        "optionalRecord2(\"a\")",
        "java.util.List<java.util.@Nullable List<dev.gecode.iris.Value.@Nullable RecordValue>>");
    expected.put("variantField(\"a\")", "dev.gecode.iris.Value.VariantValue");
    expected.put("variant1(\"a\")", "java.util.List<dev.gecode.iris.Value.VariantValue>");
    expected.put(
        "variant3(\"a\")",
        "java.util.List<java.util.List<java.util.List<dev.gecode.iris.Value.VariantValue>>>");
    expected.put("variantN(\"a\", 5)", "dev.gecode.iris.Values");
    expected.put("optional(variantField(\"a\"))", "dev.gecode.iris.Value.VariantValue");
    expected.put(
        "optionalVariant2(\"a\")",
        "java.util.List<java.util.@Nullable List<dev.gecode.iris.Value.@Nullable VariantValue>>");
    expected.put("intMatrixField(\"a\")", "dev.gecode.iris.Value.MatrixValue");
    expected.put("intMatrix1(\"a\")", "java.util.List<dev.gecode.iris.Value.MatrixValue>");
    expected.put(
        "intMatrix3(\"a\")",
        "java.util.List<java.util.List<java.util.List<dev.gecode.iris.Value.MatrixValue>>>");
    expected.put("intMatrixN(\"a\", 5)", "dev.gecode.iris.Values");
    expected.put("optional(intMatrixField(\"a\"))", "dev.gecode.iris.Value.MatrixValue");
    expected.put(
        "optionalIntMatrix2(\"a\")",
        "java.util.List<java.util.@Nullable List<dev.gecode.iris.Value.@Nullable MatrixValue>>");
    expected.put("bigintMatrixField(\"a\")", "dev.gecode.iris.Value.MatrixValue");
    expected.put("bigintMatrix1(\"a\")", "java.util.List<dev.gecode.iris.Value.MatrixValue>");
    expected.put(
        "bigintMatrix3(\"a\")",
        "java.util.List<java.util.List<java.util.List<dev.gecode.iris.Value.MatrixValue>>>");
    expected.put("bigintMatrixN(\"a\", 5)", "dev.gecode.iris.Values");
    expected.put("optional(bigintMatrixField(\"a\"))", "dev.gecode.iris.Value.MatrixValue");
    expected.put(
        "optionalBigintMatrix2(\"a\")",
        "java.util.List<java.util.@Nullable List<dev.gecode.iris.Value.@Nullable MatrixValue>>");
    expected.put("floatMatrixField(\"a\")", "dev.gecode.iris.Value.MatrixValue");
    expected.put("floatMatrix1(\"a\")", "java.util.List<dev.gecode.iris.Value.MatrixValue>");
    expected.put(
        "floatMatrix3(\"a\")",
        "java.util.List<java.util.List<java.util.List<dev.gecode.iris.Value.MatrixValue>>>");
    expected.put("floatMatrixN(\"a\", 5)", "dev.gecode.iris.Values");
    expected.put("optional(floatMatrixField(\"a\"))", "dev.gecode.iris.Value.MatrixValue");
    expected.put(
        "optionalFloatMatrix2(\"a\")",
        "java.util.List<java.util.@Nullable List<dev.gecode.iris.Value.@Nullable MatrixValue>>");
    expected.put("dynamic(\"a\")", "dev.gecode.iris.Values");
    expected.put("new Shop().machine", "java.util.List<long[]>");
    assertLinesMatch(lines(expected), lines(types));
  }

  @Test
  void javacRejectsAWrongTypeOrDepth() {
    Map<Long, String> errors =
        errors(
            """
            void m(Data data) {
              long fine = data.get(intField("a"));
              String type = data.get(intField("a"));
              long[] depth = data.get(int2("a"));
              long scalar = data.get(int1("a"));
              List<long[]> rows = data.get(float2("a"));
              List<String> strings = data.get(string2("a"));
              read(intField("x"), word());
              IntField<Long> field = stringField("x");
              Params.of().with(intParam("n"), "3");
              IntExpr text = lit("a").plus(1);
              IntExpr mixed = lit(1).plus(lit(1.5));
              BoolExpr kinds = intField("a").eq(stringField("b"));
              check(intField("a"), "an int is no condition");
              arm(intField("a"), after("A"), intType().withDefault(1));
              arm(record1("b"), after("B"), keyed(range(1, 2), () -> {}));
            }
            """);
    assertEquals(
        List.of(3L, 4L, 5L, 6L, 7L, 8L, 9L, 10L, 11L, 12L, 13L, 14L, 15L, 16L),
        List.copyOf(errors.keySet()),
        errors.toString());
    Map<Long, List<String>> expected = new LinkedHashMap<>();
    expected.put(
        3L, List.of("equality constraints: java.lang.Long", "upper bounds: java.lang.String"));
    expected.put(
        4L, List.of("equality constraints: java.util.List<long[]>", "upper bounds: long[]"));
    expected.put(5L, List.of("equality constraints: long[]", "upper bounds: java.lang.Long"));
    expected.put(
        6L,
        List.of(
            "equality constraints: java.util.List<double[]>",
            "upper bounds: java.util.List<long[]>"));
    expected.put(
        7L,
        List.of(
            "equality constraints: java.util.List<java.util.List<java.lang.String>>",
            "upper bounds: java.util.List<java.lang.String>"));
    expected.forEach((line, parts) -> {
      String message = String.valueOf(errors.get(line));
      parts.forEach(part -> assertTrue(message.contains(part), line + ": " + message));
    });
  }

  /**
   * NullAway in JSpecify mode reports the use of an optional value or element without a check, and
   * nothing for a required field, a checked optional one or a dynamic one.
   */
  @Test
  void nullAwayReportsAnAbsentValue(@TempDir Path directory)
      throws IOException, InterruptedException {
    List<Long> lines =
        errorProne(
            directory,
            "NullAway",
            " -XepOpt:NullAway:OnlyNullMarked=true -XepOpt:NullAway:JSpecifyMode=true",
            """
            @NullMarked
            class Optional {
              static final StringField<@Nullable String> name = optional(stringField("name"));
              static final StringField<String> label = stringField("label");
              static final DynField open = dynamic("open");

              int readOptional(Data data) {
                return data.get(name).length();
              }

              int readRequired(Data data) {
                return data.get(label).length();
              }

              int readChecked(Data data) {
                String value = data.get(name);
                return value == null ? 0 : value.length();
              }

              int readDynamic(Data data) {
                return data.get(open).value().hashCode();
              }
            }
            """);
    assertEquals(List.of(8L), lines);
  }

  /**
   * Error Prone reports a reader, an expression or a handle that no statement uses, and no
   * statement.
   */
  @Test
  void errorProneReportsAnUnusedResult(@TempDir Path directory)
      throws IOException, InterruptedException {
    List<Long> lines =
        errorProne(
            directory,
            "CheckReturnValue",
            "",
            """
            class Unused {
              static final IntField<Long> n = intField("n");

              static void body() {
                array(3, intType());
                read(n, intType());
                n.gt(0);
                check(n.gt(0), "positive");
                line(() -> read(n, intType()));
                intField("m");
                under("a").int1("b");
                let("half", n.div(2));
                defineType("Row", array(3, intType()));
              }
            }
            """);
    assertEquals(List.of(5L, 7L, 9L, 10L, 11L), lines);
  }

  /** The lines of {@code body} where Error Prone's {@code check}, run alone, reports an error. */
  private static List<Long> errorProne(Path directory, String check, String options, String body)
      throws IOException, InterruptedException {
    long offset = IMPORTS.lines().count();
    Path file = directory.resolve("Checked.java");
    Files.writeString(file, IMPORTS + body, UTF_8);
    String errorProne = System.getProperty("iris.errorprone");
    assertTrue(errorProne != null && !errorProne.isEmpty(), "iris.errorprone is not set");
    List<String> command = new ArrayList<>();
    command.add(javac());
    for (String pkg :
        List.of("api", "file", "main", "model", "parser", "processing", "tree", "util")) {
      command.add("-J--add-exports=jdk.compiler/com.sun.tools.javac." + pkg + "=ALL-UNNAMED");
    }
    for (String pkg : List.of("code", "comp")) {
      command.add("-J--add-opens=jdk.compiler/com.sun.tools.javac." + pkg + "=ALL-UNNAMED");
    }
    command.addAll(
        List.of(
            "-XDcompilePolicy=simple",
            "--should-stop=ifError=FLOW",
            "-processorpath",
            errorProne,
            "-Xplugin:ErrorProne -XepDisableAllChecks -Xep:" + check + ":ERROR" + options,
            "-classpath",
            System.getProperty("java.class.path"),
            "-d",
            directory.resolve("classes").toString(),
            file.toString()));
    Process process = new ProcessBuilder(command).redirectErrorStream(true).start();
    String output = new String(process.getInputStream().readAllBytes(), UTF_8);
    assertTrue(process.waitFor(5, TimeUnit.MINUTES));
    assertEquals(1, process.exitValue(), output);
    List<Long> lines = new ArrayList<>();
    String prefix = file + ":";
    for (String line : output.lines().toList()) {
      if (line.startsWith(prefix) && line.contains("error: [" + check + "]")) {
        lines.add(
            Long.parseLong(line.substring(prefix.length(), line.indexOf(':', prefix.length())))
                - offset);
      }
    }
    return lines;
  }

  private static String javac() {
    String name = File.separatorChar == '\\' ? "javac.exe" : "javac";
    return Path.of(System.getProperty("java.home"), "bin", name).toString();
  }
}
