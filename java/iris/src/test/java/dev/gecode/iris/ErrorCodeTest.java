package dev.gecode.iris;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/** The codes match the draft registry of {@code spec/1.0/errors.md}, in its order. */
class ErrorCodeTest {
  private static final Pattern ROW =
      Pattern.compile("\\| `(E-[A-Z0-9-]+)` \\| ([a-z]+) \\| ([^|]+?) \\| .*\\|");
  private static final Pattern CONSTANT =
      Pattern.compile(
          "  /\\*\\*[\\s*]+(.+?)\\s+\\*/\\n  (E_[A-Z0-9_]+)\\(\"(E-[A-Z0-9-]+)\", ErrorClass\\.",
          Pattern.DOTALL);

  /** A row of the registry: its code, class and failed invariant. */
  private record Row(String code, String errorClass, String invariant) {}

  private static Path repository() {
    return Path.of(System.getProperty("iris.repository"));
  }

  private static List<Row> registry() throws IOException {
    String text = Files.readString(repository().resolve("spec/1.0/errors.md"), UTF_8);
    String section =
        text.substring(text.indexOf("## Draft registry"), text.indexOf("## Mapping from 0.1"));
    List<Row> rows = new ArrayList<>();
    for (String line : section.lines().toList()) {
      Matcher row = ROW.matcher(line);
      if (row.matches()) {
        rows.add(new Row(row.group(1), row.group(2), row.group(3)));
      }
    }
    return rows;
  }

  @Test
  void theCodesAndClassesAreTheRegistrysInOrder() throws IOException {
    List<Row> rows = registry();
    assertEquals(
        rows.stream().map(Row::code).toList(),
        Stream.of(ErrorCode.values()).map(ErrorCode::text).toList());
    assertEquals(
        rows.stream().map(Row::errorClass).toList(),
        Stream.of(ErrorCode.values()).map(code -> code.errorClass().text()).toList());
  }

  @Test
  void eachConstantIsDocumentedWithItsInvariant() throws IOException {
    String source =
        Files.readString(
            repository().resolve("java/iris/src/main/java/dev/gecode/iris/ErrorCode.java"), UTF_8);
    List<Row> documented = new ArrayList<>();
    Matcher constant = CONSTANT.matcher(source);
    while (constant.find()) {
      assertEquals(constant.group(2), constant.group(3).replace('-', '_'));
      String invariant = constant.group(1).replaceAll("\\s*\\n\\s*\\*\\s*", " ");
      documented.add(new Row(constant.group(3), "", invariant));
    }
    assertEquals(
        registry().stream().map(row -> new Row(row.code(), "", row.invariant())).toList(),
        documented);
  }

  @Test
  void aCodeIsFoundByItsSpelling() {
    for (ErrorCode code : ErrorCode.values()) {
      assertEquals(Optional.of(code), ErrorCode.of(code.text()));
    }
    assertEquals(Optional.empty(), ErrorCode.of("E-SPEC-SYNTAX"));
  }

  @Test
  void codesAndClassesPrintAsInDocuments() {
    assertEquals("E-CHECK-FAILED check", ErrorCode.E_CHECK_FAILED + " " + ErrorClass.CHECK);
    for (ErrorCode code : ErrorCode.values()) {
      assertEquals(code.text(), code.toString());
      assertEquals(code.errorClass().text(), code.errorClass().toString());
    }
  }

  @Test
  void theClassesAreThoseOfTheRegistry() throws IOException {
    assertEquals(
        registry().stream().map(Row::errorClass).collect(Collectors.toSet()),
        Stream.of(ErrorClass.values()).map(ErrorClass::text).collect(Collectors.toSet()));
  }
}
