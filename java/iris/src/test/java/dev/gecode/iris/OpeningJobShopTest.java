package dev.gecode.iris;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/** The opening reader of the Specification's introduction, read through the record API. */
class OpeningJobShopTest {
  static final String READER =
      """
      n: 1..
      jobs: [n] line {
        m: 0..
        steps: [m] {
          machine: 0..<m
          duration: 0..
        }
        check distinct(steps.machine) "machine used twice"
      }
      """;

  private static final Spec SPEC = Spec.parse(READER, "jobshop.iris");

  private static final String SCHEMA =
      "{\"record\":[[\"n\",\"int\"],[\"jobs\",{\"array\":{\"record\":[[\"m\",\"int\"],"
          + "[\"steps\",{\"array\":{\"record\":[[\"machine\",\"int\"],[\"duration\",\"int\"]]}}]]}}]]}";

  private static List<PathElement> path(Object... elements) {
    List<PathElement> path = new ArrayList<>();
    for (Object element : elements) {
      path.add(
          element instanceof String name
              ? new PathElement.Name(name)
              : new PathElement.Index((Integer) element));
    }
    return path;
  }

  private static List<List<Long>> lists(Value.ArrayValue rows) {
    List<List<Long>> lists = new ArrayList<>();
    for (Value row : rows) {
      lists.add(
          java.util.Arrays.stream(assertInstanceOf(Value.ArrayValue.class, row).toLongArray())
              .boxed()
              .toList());
    }
    return lists;
  }

  @Test
  void preparesTheSchemaBeforeAnyInput() {
    assertEquals(SCHEMA, SPEC.schema().toJson());
    assertEquals("1.0", Spec.languageVersion());
  }

  @Test
  void readsNestedRecordsByName() {
    Data data = SPEC.read("2\n2 0 4 1 3\n0\n");
    Value.RecordValue root = data.root();
    assertEquals(List.of("n", "jobs"), root.names());
    assertEquals(2, root.getLong("n"));
    Value.RecordValue job = root.getArray("jobs").getRecord(0);
    assertEquals(3, job.getArray("steps").getRecord(1).getLong("duration"));
    assertEquals(new Value.IntValue(1), job.getArray("steps").getRecord(1).get("machine"));
    assertEquals(0, root.getArray("jobs").getRecord(1).getArray("steps").size());
    assertEquals(SPEC.schema(), data.schema());
  }

  @Test
  void projectsAFieldThroughArraysWithoutCopying() {
    Data data = SPEC.read("2\n2 0 4 1 3\n0\n");
    Value.ArrayValue durations = data.root().getArray("jobs").project("steps", "duration");
    assertEquals(List.of(List.of(4L, 3L), List.of()), lists(durations));
    assertEquals(durations.toString(), data.root().project("jobs", "steps", "duration").toString());
    assertEquals("[[4,3],[]]", durations.toString());
  }

  @Test
  void keepsAnEmptyJobInTheMiddle() {
    Data data = SPEC.read("3\n1 0 7\n0\n1 0 9\n");
    assertEquals(
        List.of(List.of(7L), List.of(), List.of(9L)),
        lists(data.root().getArray("jobs").project("steps", "duration")));
  }

  @Test
  void writesTheCanonicalDocumentWithTheEmptyJob() {
    assertEquals(
        "{\"iris\":\"1.0\",\"schema\":"
            + SCHEMA
            + ",\"data\":{\"n\":2,\"jobs\":[{\"m\":2,\"steps\":[{\"machine\":0,\"duration\":4},"
            + "{\"machine\":1,\"duration\":3}]},{\"m\":0,\"steps\":[]}]}}\n",
        SPEC.read("2\n2 0 4 1 3\n0\n").toJson());
  }

  @Test
  void aRepeatedMachineFailsItsCheck() {
    var failure = assertThrows(IrisException.class, () -> SPEC.read("1\n2 0 4 0 3\n", "in.txt"));
    IrisError error = failure.error();
    assertEquals(ErrorCode.E_CHECK_FAILED, error.code());
    assertEquals(ErrorClass.CHECK, error.errorClass());
    assertEquals("machine used twice", error.message());
    assertEquals(new Span("jobshop.iris", 91, 96, 8, 3), error.specSpan());
    assertEquals(new Span("in.txt", 8, 9, 2, 7), error.inputSpan());
    assertEquals(path("jobs", 0, "steps", 1, "machine"), error.path());
    assertNull(error.instance());
    assertEquals(List.of(), error.context());
    assertEquals(
        "E-CHECK-FAILED: machine used twice at in.txt:2:7 (jobs[0].steps[1].machine)",
        failure.getMessage());
  }

  @Test
  void aMissingDurationEndsAtTheBoundedLine() {
    var failure = assertThrows(IrisException.class, () -> SPEC.read("2\n1 0\n0\n"));
    IrisError error = failure.error();
    assertEquals(ErrorCode.E_INPUT_MISSING, error.code());
    assertEquals(new Span("jobshop.iris", 81, 84, 6, 15), error.specSpan());
    assertEquals(new Span(null, 5, 5, 2, 4), error.inputSpan());
    assertEquals(path("jobs", 0, "steps", 0, "duration"), error.path());
    assertEquals(
        "{\"iris\":\"1.0\",\"code\":\"E-INPUT-MISSING\",\"class\":\"input\",\"message\":"
            + "\""
            + error.message()
            + "\",\"spec_span\":{\"origin\":\"jobshop.iris\",\"start\":81,\"end\":84,\"line\":6,"
            + "\"column\":15},\"input_span\":{\"origin\":null,\"start\":5,\"end\":5,\"line\":2,"
            + "\"column\":4},\"path\":[\"jobs\",0,\"steps\",0,\"duration\"],\"instance\":null,"
            + "\"context\":[]}\n",
        error.toJson());
  }

  @Test
  void aLaterReadLeavesAnEarlierResultIntact() {
    Data first = SPEC.read("1\n1 0 5\n");
    String before = first.toJson();
    Value.ArrayValue jobs = first.root().getArray("jobs");
    SPEC.read("2\n2 1 8 0 9\n0\n");
    assertThrows(IrisException.class, () -> SPEC.read("1\n2 0 4 0 3\n"));
    assertEquals(before, first.toJson());
    assertEquals(1, jobs.size());
    assertEquals(5, jobs.getRecord(0).getArray("steps").getRecord(0).getLong("duration"));
  }

  @Test
  void aWrongKindOfValueNamesTheField() {
    Value.RecordValue root = SPEC.read("1\n0\n").root();
    var failure = assertThrows(IllegalStateException.class, () -> root.getRecord("n"));
    assertTrue(String.valueOf(failure.getMessage()).contains("n"), failure.getMessage());
    assertThrows(IllegalArgumentException.class, () -> root.get("missing"));
    assertThrows(IndexOutOfBoundsException.class, () -> root.getArray("jobs").get(1));
  }
}
