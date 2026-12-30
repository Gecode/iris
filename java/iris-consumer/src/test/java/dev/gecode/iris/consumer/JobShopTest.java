package dev.gecode.iris.consumer;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import dev.gecode.iris.Data;
import dev.gecode.iris.ErrorClass;
import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Library;
import dev.gecode.iris.Params;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.ReadOptions;
import dev.gecode.iris.ResourceStopException;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Span;
import dev.gecode.iris.Spec;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** Reads the opening job shop through the public module, as an application would. */
class JobShopTest {
  private static final Library GECODE = Library.of("Gecode").with("max_int", 2147483646);

  private static final String INSTANCE = "2\n2 0 4 1 3\n0\n";

  private static JobShop.Job job(long... machineDuration) {
    List<JobShop.Step> steps = new ArrayList<>();
    for (int k = 0; k < machineDuration.length; k += 2) {
      steps.add(new JobShop.Step(machineDuration[k], machineDuration[k + 1]));
    }
    return new JobShop.Job(steps);
  }

  private static String path(IrisError error) {
    return PathElement.text(Objects.requireNonNull(error.path()));
  }

  private static void assertDurations(List<long[]> expected, List<long[]> actual) {
    assertEquals(expected.size(), actual.size());
    for (int k = 0; k < expected.size(); k++) {
      assertArrayEquals(expected.get(k), actual.get(k), "job " + k);
    }
  }

  @Test
  void theLibraryReadsIrisOneZero() {
    assertEquals("1.0", Spec.languageVersion());
  }

  @Test
  void readsTheJobsByWalkingTheRecords() {
    JobShop shop = JobShop.read(INSTANCE);
    assertEquals(new JobShop(List.of(job(0, 4, 1, 3), job())), shop);
    assertEquals(3, shop.jobs().getFirst().steps().get(1).duration());
  }

  @Test
  void readsTheDurationsThroughAProjection() {
    assertDurations(
        List.of(new long[] {4, 3}, new long[] {}), JobShop.durations(JobShop.SPEC.read(INSTANCE)));
  }

  @Test
  void keepsAnEmptyJobInTheMiddle() {
    String input = "3\n1 0 7\n0\n1 0 9\n";
    assertDurations(
        List.of(new long[] {7}, new long[] {}, new long[] {9}),
        JobShop.durations(JobShop.SPEC.read(input)));
    assertEquals(new JobShop(List.of(job(0, 7), job(), job(0, 9))), JobShop.read(input));
  }

  @Test
  void aRepeatedMachineFailsTheCheckOfItsJob() {
    var failure = assertThrows(IrisException.class, () -> JobShop.read("1\n2 0 4 0 3\n"));
    IrisError error = failure.error();
    assertEquals(ErrorCode.E_CHECK_FAILED, error.code());
    assertEquals(ErrorClass.CHECK, error.errorClass());
    assertEquals(new Span("jobshop.iris", 91, 96, 8, 3), error.specSpan());
    assertEquals(new Span("instance", 8, 9, 2, 7), error.inputSpan());
    assertEquals("jobs[0].steps[1].machine", path(error));
  }

  @Test
  void aMissingDurationIsMissingAtTheEndOfItsLine() {
    var failure = assertThrows(IrisException.class, () -> JobShop.read("2\n1 0\n0\n"));
    IrisError error = failure.error();
    assertEquals(ErrorCode.E_INPUT_MISSING, error.code());
    assertEquals(new Span("jobshop.iris", 81, 84, 6, 15), error.specSpan());
    assertEquals(new Span("instance", 5, 5, 2, 4), error.inputSpan());
    assertEquals("jobs[0].steps[0].duration", path(error));
  }

  @Test
  void aLaterReadLeavesTheFirstResultIntact() {
    Data first = JobShop.SPEC.read(INSTANCE);
    String document = first.toJson();
    JobShop.SPEC.read("1\n1 0 9\n");
    assertThrows(IrisException.class, () -> JobShop.SPEC.read("1\n2 0 4 0 3\n"));
    assertEquals(document, first.toJson());
    assertEquals(JobShop.read(INSTANCE), JobShop.of(first));
  }

  @Test
  void anUnboundNameFailsBeforeAnyInput() {
    var failure =
        assertThrows(IrisException.class, () -> Spec.parse("jobs: [n] line {\n  m: 0..\n}\n"));
    assertEquals(ErrorCode.E_SOURCE_NAME, failure.code());
    assertEquals(new Span(null, 7, 8, 1, 8), failure.error().specSpan());
  }

  @Test
  void aHugeCountFailsOnTheInputWithoutAllocatingForIt() {
    var failure = assertThrows(IrisException.class, () -> JobShop.read("9223372036854775807\n0\n"));
    assertEquals(ErrorCode.E_INPUT_MISSING, failure.code());
    assertEquals(new Span("instance", 22, 22, 3, 1), failure.error().inputSpan());
    assertEquals("jobs[1]", path(failure.error()));
  }

  /** The columns of all these instances would take 96 MB, more than the heap of these tests. */
  @Test
  void aSelectionKeepsOneInstance() {
    Spec spec = Spec.parse("instances {\n  n: 0..\n  xs: [n] int\n}\n");
    byte[] instance =
        ("200000\n" + "7 ".repeat(200_000) + "\n").getBytes(StandardCharsets.US_ASCII);
    ByteBuffer input = ByteBuffer.allocate(30 * instance.length);
    while (input.hasRemaining()) {
      input.put(instance);
    }
    ReadOptions options = ReadOptions.of().withMaxWork(1_000_000_000);
    Data last = spec.read(input.array(), "instances", Selector.index(29), options);
    assertEquals(200_000, last.root().getArray("xs").size());
    assertEquals(30, spec.catalog(input.array(), "instances", options).size());
  }

  /** The limits of a solver come from a portable library, and one of them from a parameter. */
  @Test
  void aSolverBoundsTheReaderAndExportsItsRows(@TempDir Path directory) throws IOException {
    Library gecode = Library.parse("library Gecode\nlet max_int = 2147483646\n");
    assertEquals(gecode.constants(), GECODE.constants());
    String bounded =
        "param longest: 0..Gecode.max_int = Gecode.max_int\n"
            + JobShop.READER.replace("duration: 0..", "duration: 0..longest");
    Spec spec = Spec.parse(bounded, "jobshop.iris", List.of(gecode));
    Path input = Files.writeString(directory.resolve("instance"), "3\n1 0 7\n0\n1 0 9\n");
    assertEquals(
        """
        n = 3;
        jobs_m = [1, 0, 1];
        jobs_steps_offsets = [0, 1, 1, 2];
        jobs_steps_machine = [0, 0];
        jobs_steps_duration = [7, 9];
        """,
        spec.read(input).toDzn());
    ReadOptions shorter = ReadOptions.of().withParams(Params.of("longest", "8"));
    var failure = assertThrows(IrisException.class, () -> spec.read(input, shorter));
    assertEquals(ErrorCode.E_INPUT_BOUNDS, failure.code());
    assertEquals("jobs[2].steps[0].duration", path(failure.error()));
    ReadOptions beyond = ReadOptions.of().withParams(Params.of("longest", "2147483647"));
    failure = assertThrows(IrisException.class, () -> spec.read(input, beyond));
    assertEquals(ErrorCode.E_CALL_PARAMETER, failure.code());
    ReadOptions hurried = ReadOptions.of().withMaxWork(20);
    assertThrows(ResourceStopException.class, () -> spec.catalog(input, hurried));
  }

  private static final String LIBRARY =
      """
      # two instances
      instance ft02
      2 2
      0 3 1 2

      1 2 0 1
      +++
      instance bad
      1 2
      0 3 0 4
      instance ft02
      1 1
      0 5
      """;

  @Test
  void aNamedInstanceOfALibraryFileIsTheSameJobShop() {
    Example example = Example.format("jobshop", "or-library");
    Data data = example.spec().read(example.input(), Selector.key("handmade-or"));
    assertEquals(job(0, 2, 1, 3, 2, 1), JobShop.of(data).jobs().getFirst());
    assertEquals("handmade-or", data.root().getString("name"));
  }

  @Test
  void aNameThatTwoInstancesHaveSelectsNone() {
    Spec spec = Example.format("jobshop", "or-library").spec();
    var repeated =
        assertThrows(IrisException.class, () -> spec.read(LIBRARY, Selector.key("ft02")));
    assertEquals(ErrorCode.E_CALL_SELECTION, repeated.code());
    assertEquals(
        new JobShop(List.of(job(0, 3, 1, 2), job(1, 2, 0, 1))),
        JobShop.of(spec.read(LIBRARY, Selector.index(0))));
    assertEquals(
        new JobShop(List.of(job(0, 5))), JobShop.of(spec.read(LIBRARY, Selector.index(2))));
    var rejected = assertThrows(IrisException.class, () -> spec.read(LIBRARY, Selector.key("bad")));
    assertEquals(1L, rejected.error().instance());
    assertEquals("jobs[0].steps[1].machine", path(rejected.error()));
  }
}
