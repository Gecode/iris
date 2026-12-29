package dev.gecode.iris.consumer;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.Schema;
import dev.gecode.iris.Span;
import java.util.List;
import java.util.Objects;
import org.junit.jupiter.api.Test;

/** Reads the Specification's PSPLIB examples through the public module. */
class PsplibTest {
  private static final Example PSPLIB = Example.load("formats--format-psplib");
  private static final Example SHORT = Example.load("cases--format-psplib-short");

  private static Psplib.Job job(long duration, List<Long> demand, Long... successors) {
    return new Psplib.Job(duration, demand, List.of(successors));
  }

  @Test
  void readsTheProject() {
    Psplib project = Psplib.of(PSPLIB.spec().read(PSPLIB.input(), "handmade1.sm"));
    assertEquals(
        new Psplib(
            10,
            List.of(
                job(0, List.of(0L, 0L), 2L, 3L),
                job(3, List.of(2L, 1L), 4L),
                job(2, List.of(1L, 3L), 4L, 5L),
                job(4, List.of(3L, 0L), 6L),
                job(1, List.of(2L, 2L), 6L),
                job(0, List.of(0L, 0L))),
            List.of(4L, 4L)),
        project);
  }

  @Test
  void leavesLocalNamesIndexesAndDiscardedFieldsOutOfTheSchema() {
    Schema.RecordSchema schema = PSPLIB.spec().read(PSPLIB.input()).schema();
    List<String> names = schema.fields().stream().map(Schema.FieldSchema::name).toList();
    for (String name : List.of("resources", "i", "_", "Count", "ResourceLabels")) {
      assertTrue(!names.contains(name), name);
    }
    assertEquals(
        List.of("basedata", "seed", "jobs", "horizon"), names.subList(0, 4), names.toString());
    assertEquals(Schema.StringSchema.INSTANCE, schema.field("basedata").orElseThrow());
  }

  @Test
  void aShortSuccessorRowIsMissingAtItsLineEnd() {
    var failure =
        assertThrows(IrisException.class, () -> SHORT.spec().read(SHORT.input(), "short.sm"));
    IrisError error = failure.error();
    assertEquals(ErrorCode.E_INPUT_MISSING, error.code());
    assertEquals(new Span(null, 911, 918, 27, 26), error.specSpan());
    assertEquals(new Span("short.sm", 905, 905, 21, 37), error.inputSpan());
    assertEquals(
        "precedence[2].successors[1]", PathElement.text(Objects.requireNonNull(error.path())));
  }

  @Test
  void aHugeDiscardedCountFailsOnTheInputWithoutAllocatingForIt() {
    String input =
        new String(PSPLIB.input(), UTF_8)
            .replace("renewable                 :  2   R", "renewable : 9223372036854775807 R");
    var failure =
        assertThrows(IrisException.class, () -> PSPLIB.spec().read(input.getBytes(UTF_8)));
    assertEquals(ErrorCode.E_INPUT_MISSING, failure.code());
    assertEquals(27, Objects.requireNonNull(failure.error().inputSpan()).line());
  }
}
