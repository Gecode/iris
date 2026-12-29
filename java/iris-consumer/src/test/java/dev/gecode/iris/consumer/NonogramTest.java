package dev.gecode.iris.consumer;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.Span;
import java.util.List;
import java.util.Objects;
import org.junit.jupiter.api.Test;

/** Reads the Specification's nonogram examples through the public module. */
class NonogramTest {
  private static final Example NONOGRAM = Example.load("formats--format-nonogram");
  private static final Example WIDE = Example.load("cases--format-nonogram-wide");
  private static final List<List<Long>> CROSS =
      List.of(List.of(1L, 1L), List.of(1L, 1L), List.of(1L), List.of(1L, 1L), List.of(1L, 1L));

  @Test
  void readsTheCluesAfterTheirHeadings() {
    assertEquals(
        new Nonogram(5, 5, CROSS, CROSS),
        Nonogram.of(NONOGRAM.spec().read(NONOGRAM.input(), "x.non")));
  }

  @Test
  void readsTheOtherLabelsOfTheSizes() {
    // "rows 5" is the height and "rows" alone starts the clues.
    String input =
        new String(NONOGRAM.input(), UTF_8)
            .replace("height 5", "rows 5")
            .replace("width 5", "columns 5");
    assertEquals(
        new Nonogram(5, 5, CROSS, CROSS), Nonogram.of(NONOGRAM.spec().read(input, "x.non")));
  }

  @Test
  void aClueThatDoesNotFitIsLocatedAtItsRow() {
    IrisError error =
        assertThrows(IrisException.class, () -> WIDE.spec().read(WIDE.input(), "wide.non")).error();
    assertEquals(ErrorCode.E_CHECK_FAILED, error.code());
    assertEquals("row does not fit", error.message());
    assertEquals(new Span("wide.non", 53, 53, 5, 1), error.inputSpan());
    assertEquals("rows[0]", PathElement.text(Objects.requireNonNull(error.path())));
  }
}
