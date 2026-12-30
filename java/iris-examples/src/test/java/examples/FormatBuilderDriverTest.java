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
import java.nio.file.Path;
import java.util.Objects;
import java.util.Optional;
import org.junit.jupiter.api.Test;

/** The span translation and the call site check of {@link FormatBuilderDriver}. */
class FormatBuilderDriverTest {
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

  @Test
  void aLocatedErrorNeedsACallSiteInTheBuilder() {
    Path input =
        Path.of(System.getProperty("iris.repository", ""))
            .resolve("formats/jobshop/cases/duplicate-machine/input.txt");
    var located =
        assertThrows(
            IrisException.class,
            () -> BuildJobshop.spec.read(input, Selector.key("handmade-invalid")));
    assertEquals(Optional.empty(), FormatBuilderDriver.strayCallSite(located, "BuildJobshop.java"));
    assertTrue(FormatBuilderDriver.strayCallSite(located, "BuildWcnf.java").isPresent());

    var unlocated =
        assertThrows(
            IrisException.class, () -> BuildJobshop.spec.read(input, Selector.key("another")));
    assertNull(unlocated.error().specSpan());
    assertEquals(
        Optional.empty(), FormatBuilderDriver.strayCallSite(unlocated, "BuildJobshop.java"));
  }

  @Test
  void anErrorKeepsItsTokenAndPath() {
    Path input =
        Path.of(System.getProperty("iris.repository", ""))
            .resolve("formats/jobshop/cases/duplicate-machine/input.txt");
    var e =
        assertThrows(
            IrisException.class,
            () -> BuildJobshop.spec.read(input, Selector.key("handmade-invalid")));
    var span = Objects.requireNonNull(e.error().inputSpan());
    assertEquals(3, span.line());
    assertEquals(5, span.column());
    assertEquals(1, span.end() - span.start());
    assertEquals(
        "jobs[0].steps[1].machine", PathElement.text(Objects.requireNonNull(e.error().path())));
  }
}
