package examples;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Spec;
import java.nio.file.Path;
import java.util.List;
import java.util.Objects;
import java.util.Optional;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.FieldSource;

/** The span translation and the call site check of {@link FormatBuilderDriver}. */
class FormatBuilderDriverTest {
  static final List<String> LANGUAGES = FormatBuilder.LANGUAGES;

  private static final Path DUPLICATE_MACHINE =
      Path.of(System.getProperty("iris.repository", ""))
          .resolve("formats/jobshop/cases/duplicate-machine/input.txt");

  private static final byte[] BUILT = "n: int\ncheck n > 0 \"no } work\"\n".getBytes(UTF_8);
  private static final byte[] READER = "n: int\n\n  check n > 0 \"no } work\"\n".getBytes(UTF_8);

  /** Returns an answer whose spec span has these offsets and an origin with JSON syntax in it. */
  private static String answer(String message, String origin, int start, int end) {
    return "{\"message\":\"%s\",\"spec_span\":{\"origin\":%s,\"start\":%d,\"end\":%d},\"n\":1}"
        .formatted(message, origin, start, end);
  }

  @Test
  void spansOfTheSameTextTakeTheReaderSpecsPlace() {
    String reference = answer("no } work", "\"a}\\\"start\\\":9.iris\"", 10, 33);
    var translation =
        FormatBuilderDriver.translate(answer("no } work", "null", 7, 30), BUILT, reference, READER);
    assertNull(translation.mismatch());
    assertEquals(reference, translation.answer());
  }

  @Test
  void spansOfOtherTextStay() {
    String answer = answer("no } work", "null", 0, 6);
    var translation =
        FormatBuilderDriver.translate(answer, BUILT, answer("no } work", "null", 10, 33), READER);
    assertEquals(
        "spec span 0 selects 'n: int' in the built spec but 'check n > 0 \"no } work\"' in the"
            + " reader spec",
        translation.mismatch());
    assertEquals(answer, translation.answer());
  }

  @Test
  void answersThatDifferElsewhereStay() {
    String answer = answer("no work", "null", 7, 30);
    var translation =
        FormatBuilderDriver.translate(answer, BUILT, answer("no } work", "null", 10, 33), READER);
    assertNotNull(translation.mismatch());
    assertEquals(answer, translation.answer());
  }

  @ParameterizedTest
  @FieldSource("LANGUAGES")
  void aLocatedErrorNeedsACallSiteInTheBuilder(String language) {
    FormatBuilder jobshop = FormatBuilder.of(language, "jobshop");
    Spec spec = jobshop.spec().get();
    var located =
        assertThrows(
            IrisException.class,
            () -> spec.read(DUPLICATE_MACHINE, Selector.key("handmade-invalid")));
    assertEquals(Optional.empty(), FormatBuilderDriver.strayCallSite(located, jobshop.file()));
    String other = FormatBuilder.of(language, "wcnf").file();
    assertTrue(FormatBuilderDriver.strayCallSite(located, other).isPresent());

    var unlocated =
        assertThrows(
            IrisException.class, () -> spec.read(DUPLICATE_MACHINE, Selector.key("another")));
    assertNull(unlocated.error().specSpan());
    assertEquals(Optional.empty(), FormatBuilderDriver.strayCallSite(unlocated, jobshop.file()));
  }

  @ParameterizedTest
  @FieldSource("LANGUAGES")
  void anErrorKeepsItsTokenAndPath(String language) {
    Spec spec = FormatBuilder.of(language, "jobshop").spec().get();
    var e =
        assertThrows(
            IrisException.class,
            () -> spec.read(DUPLICATE_MACHINE, Selector.key("handmade-invalid")));
    var span = Objects.requireNonNull(e.error().inputSpan());
    assertEquals(3, span.line());
    assertEquals(5, span.column());
    assertEquals(1, span.end() - span.start());
    assertEquals(
        "jobs[0].steps[1].machine", PathElement.text(Objects.requireNonNull(e.error().path())));
  }
}
