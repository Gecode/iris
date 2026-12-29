package dev.gecode.iris.consumer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import dev.gecode.iris.Data;
import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.Schema;
import dev.gecode.iris.Span;
import java.util.List;
import java.util.Objects;
import org.junit.jupiter.api.Test;

/** Reads the Specification's QAPLIB examples through the public module. */
class QaplibTest {
  private static final Example QAPLIB = Example.load("formats--format-qaplib");
  private static final Example SHORT = Example.load("cases--format-qaplib-short");

  @Test
  void readsRowsThatContinueOnTheNextLine() {
    Data data = QAPLIB.spec().read(QAPLIB.input(), "small.dat");
    assertEquals(
        new Schema.MatrixSchema(Schema.IntSchema.INSTANCE), data.schema().field("a").orElseThrow());
    Qaplib instance = Qaplib.of(data);
    assertEquals(List.of(0L, 2L, 4L, 6L, 8L), instance.a().getFirst());
    assertEquals(List.of(3L, 0L, 6L, 1L, 0L), instance.b().getLast());
    assertEquals(208, instance.cost(List.of(0, 1, 2, 3, 4)));
  }

  @Test
  void aShortRowMakesTheNextRowTooLong() {
    IrisError error =
        assertThrows(IrisException.class, () -> SHORT.spec().read(SHORT.input(), "short.dat"))
            .error();
    assertEquals(ErrorCode.E_INPUT_LINE_EXTRA, error.code());
    assertEquals(new Span(null, 27, 34, 2, 21), error.specSpan());
    assertEquals(new Span("short.dat", 15, 16, 5, 3), error.inputSpan());
    assertEquals("a[1]", PathElement.text(Objects.requireNonNull(error.path())));
  }
}
