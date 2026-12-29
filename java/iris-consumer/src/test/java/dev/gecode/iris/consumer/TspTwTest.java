package dev.gecode.iris.consumer;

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

/** Reads the Specification's examples of time windows through the public module. */
class TspTwTest {
  private static final Example WINDOWS = Example.load("formats--format-tsptw");
  private static final Example REVERSED = Example.load("cases--format-tsptw-window");

  @Test
  void readsDistancesAndWindows() {
    assertEquals(
        new TspTw(
            List.of(List.of(0L, 2L, 4L), List.of(3L, 0L, 2L), List.of(4L, 3L, 0L)),
            List.of(new TspTw.Window(0, 20), new TspTw.Window(2, 8), new TspTw.Window(5, 12))),
        TspTw.of(WINDOWS.spec().read(WINDOWS.input(), "handmade.txt")));
  }

  @Test
  void aReversedWindowIsLocatedAtItsDueTime() {
    IrisError error =
        assertThrows(IrisException.class, () -> REVERSED.spec().read(REVERSED.input(), "in"))
            .error();
    assertEquals(ErrorCode.E_CHECK_FAILED, error.code());
    assertEquals("window closes before it opens", error.message());
    assertEquals(new Span("in", 27, 28, 6, 3), error.inputSpan());
    assertEquals("nodes[1].due", PathElement.text(Objects.requireNonNull(error.path())));
  }
}
