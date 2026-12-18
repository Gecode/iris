package dev.gecode.iris;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** Preparation of a reader spec, its source errors and refusals, and the read overloads. */
class SpecTest {
  private static IrisError sourceError(String spec) {
    return assertThrows(IrisException.class, () -> Spec.parse(spec, "spec")).error();
  }

  private static void assertRefused(String task, Runnable call) {
    var refusal = assertThrows(UnsupportedOperationException.class, call::run);
    assertTrue(
        String.valueOf(refusal.getMessage()).endsWith("(task " + task + ")"), refusal.getMessage());
  }

  @Test
  void readsLanguageVersionOneZero() {
    assertEquals("1.0", Spec.languageVersion());
  }

  @Test
  void reportsTheMaximalInvalidSubpartOfTheSource() {
    byte[] source = {'n', ':', ' ', 'i', 'n', 't', '\n', '#', ' ', (byte) 0xe2, (byte) 0x82, '('};
    var failure = assertThrows(IrisException.class, () -> Spec.parse(source));
    assertEquals(ErrorCode.E_SPEC_UTF8, failure.code());
    assertEquals(new Span(null, 9, 11, 2, 3), failure.error().specSpan());
    assertNull(failure.error().inputSpan());
    assertNull(failure.error().path());
  }

  @Test
  void reportsAnUnpairedSurrogateWhereItsBytesWouldBe() {
    IrisError error = sourceError("# 😀 paired\nn: int # \uD83D\n");
    assertEquals(ErrorCode.E_SPEC_UTF8, error.code());
    Span span = error.specSpan();
    assertEquals(23, span == null ? -1 : span.start());
    assertEquals(2, span == null ? -1 : span.line());
    assertEquals(10, span == null ? -1 : span.column());
  }

  @Test
  void textAndBytesPrepareTheSameSpec() {
    String source = "# 😀 å\nn: 0..\nxs: [n] int\n";
    assertEquals(Spec.parse(source).schema(), Spec.parse(source.getBytes(UTF_8)).schema());
  }

  @Test
  void reportsTheSecondOfTwoDeclarations() {
    IrisError error = sourceError("n: int\nn: int\n");
    assertEquals(ErrorCode.E_SOURCE_DUPLICATE, error.code());
    assertEquals(new Span("spec", 7, 8, 2, 1), error.specSpan());
    assertNull(error.path());
  }

  @Test
  void bindsEveryNameBeforeAnyInput() {
    IrisError error = sourceError("x: 0..y\ny: int\n");
    assertEquals(ErrorCode.E_SOURCE_NAME, error.code());
    assertEquals(new Span("spec", 6, 7, 1, 7), error.specSpan());
    assertEquals(ErrorCode.E_SOURCE_NAME, sourceError("x: [n] int\n").code());
    assertEquals(ErrorCode.E_SOURCE_NAME, sourceError("int: 0..\n").code());
  }

  @Test
  void aQualifiedUnboundNameNamesAMissingLibrary() {
    IrisError error = sourceError("x: 0..Gecode.max_int\n");
    assertEquals(ErrorCode.E_SOURCE_LIBRARY, error.code());
    assertEquals(new Span("spec", 6, 12, 1, 7), error.specSpan());
    assertRefused("v1-043", () -> Spec.parse("x: 0..iris.max_int\n"));
  }

  @Test
  void rejectsANestedLine() {
    IrisError error = sourceError("x: line {\n  y: line int\n}\n");
    assertEquals(ErrorCode.E_SOURCE_CONTEXT, error.code());
    assertEquals(new Span("spec", 15, 19, 2, 6), error.specSpan());
  }

  @Test
  void refusesALaterFormWithItsTask() {
    assertRefused("v1-037", () -> Spec.parse("_: int\n"));
    assertRefused("v1-037", () -> Spec.parse("n: int\ncheck 1 < 2 \"never\"\n"));
    assertRefused("v1-039", () -> Spec.parse("xs: [2] int\ncheck present(xs) \"x\"\n"));
    Spec spec = Spec.parse("n: int\n");
    assertRefused("v1-043", () -> spec.read("1".getBytes(UTF_8), "in", Params.of("k", "1")));
    assertEquals(1, spec.read("1".getBytes(UTF_8), "in", Params.of()).root().getLong("n"));
  }

  @Test
  void aHugeCountFailsAtTheEndOfTheInput() {
    Spec spec = Spec.parse("n: 0..\nxs: [n] int\n");
    var failure = assertThrows(IrisException.class, () -> spec.read("9223372036854775807\n1\n"));
    assertEquals(ErrorCode.E_INPUT_MISSING, failure.code());
    assertEquals(new Span(null, 22, 22, 3, 1), failure.error().inputSpan());
    assertEquals(
        List.of(new PathElement.Name("xs"), new PathElement.Index(1)), failure.error().path());
  }

  @Test
  void aNegativeCountIsAnEvaluationError() {
    var failure =
        assertThrows(IrisException.class, () -> Spec.parse("n: int\nxs: [n] int\n").read("-1"));
    assertEquals(ErrorCode.E_EVAL_COUNT, failure.code());
    assertNull(failure.error().inputSpan());
    assertEquals(List.of(new PathElement.Name("xs")), failure.error().path());
  }

  @Test
  void readsAFileWithItsPathAsOrigin(@TempDir Path directory) throws IOException {
    Spec spec = Spec.parse("n: int\n");
    Path input = Files.writeString(directory.resolve("in.txt"), "x\n");
    var failure = assertThrows(IrisException.class, () -> spec.read(input));
    assertEquals(ErrorCode.E_INPUT_TOKEN, failure.code());
    Span span = failure.span();
    assertEquals(input.toString(), span == null ? null : span.origin());
    assertEquals(7, spec.read(Files.writeString(input, "7\n")).root().getLong("n"));
  }

  @Test
  void aStringWithAnUnpairedSurrogateIsNoInput() {
    Spec spec = Spec.parse("n: int\n");
    assertThrows(IllegalArgumentException.class, () -> spec.read("1 \uD83D"));
  }

  @Test
  void legalNestingReads() {
    int depth = 200;
    String nested = "a: {\n".repeat(depth) + "x: int\n" + "}\n".repeat(depth);
    Value value = Spec.parse(nested).read("5").root();
    for (int k = 0; k < depth; k++) {
      value = assertInstanceOf(Value.RecordValue.class, value).get("a");
    }
    assertEquals(5, assertInstanceOf(Value.RecordValue.class, value).getLong("x"));
  }

  @Test
  void nestingBeyondTheStackIsAResourceStop() {
    int depth = 1_000_000;
    String nested = "a: {\n".repeat(depth) + "x: int\n" + "}\n".repeat(depth);
    var failure = assertThrows(IllegalStateException.class, () -> Spec.parse(nested));
    assertInstanceOf(StackOverflowError.class, failure.getCause());
  }
}
