package client;

import static client.Checks.equal;
import static client.Checks.error;
import static client.Checks.require;
import static client.Checks.thrown;

import client.views.Jobshop;
import dev.gecode.iris.Data;
import dev.gecode.iris.ErrorClass;
import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Library;
import dev.gecode.iris.NarrowingException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.ReadOptions;
import dev.gecode.iris.ResourceStopException;
import dev.gecode.iris.Span;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import java.io.UncheckedIOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;
import java.util.Optional;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import org.jspecify.annotations.Nullable;

/** The opening job shop: preparation with a library, typed and untyped reads, errors, limits. */
final class JobShops {
  private static final long MAX_INT = 2147483646;

  private final Checks files;
  private final Spec spec;

  JobShops(Checks files) {
    this.files = files;
    this.spec = prepare(declaration());
  }

  void check() {
    preparation();
    reads();
    retained();
    errors();
    narrowing();
    hostFailures();
    threads();
  }

  private Library declaration() {
    return Library.parse(files.text("gecode.iris-library"), "gecode.iris-library");
  }

  private Spec prepare(Library library) {
    return Spec.parse(files.text("jobshop.iris"), "jobshop.iris", List.of(library));
  }

  /**
   * What a program does with a code. A minor release can add codes, so the switch has a default.
   */
  private static String handling(ErrorCode code) {
    return switch (code) {
      case E_CHECK_FAILED -> "reject the instance";
      case E_CALL_SELECTION, E_CALL_SELECTOR -> "ask for another instance";
      default -> code.errorClass().text();
    };
  }

  private void preparation() {
    Library typed = Library.of("Gecode").with("max_int", MAX_INT).with("min_int", -MAX_INT);
    equal(typed.constants(), declaration().constants(), "the constants of the declaration");
    equal(
        spec.read(files.path("jobs.txt")).toJson(),
        prepare(typed).read(files.path("jobs.txt")).toJson(),
        "a read with the table and with the declaration");
    equal(files.text("jobshop.iris"), spec.source(), "the text of the spec");
    equal(spec.source(), ShopHandles.spec.source(), "the text that the processor kept");
    equal("1.0", Spec.languageVersion(), "the language");

    IrisException unbound =
        error(
            ErrorCode.E_SOURCE_LIBRARY,
            () -> Spec.parse(files.text("jobshop.iris"), "jobshop.iris"));
    equal(new Span("jobshop.iris", 6, 12, 1, 7), unbound.error().specSpan(), "the namespace");
    equal(null, unbound.error().inputSpan(), "an error before any input");
    equal(ErrorClass.SOURCE, unbound.error().errorClass(), "the class of a source error");
    IrisException member =
        error(ErrorCode.E_SOURCE_LIBRARY, () -> prepare(Library.of("Gecode").with("min_int", -1)));
    equal("max_int", selected(spec.source(), member.error().specSpan()), "the missing member");
    IrisException malformed =
        error(
            ErrorCode.E_LIBRARY_SYNTAX,
            () -> Library.parse("library Gecode\nlet max_int = \n", "broken.iris-library"));
    equal(
        "broken.iris-library",
        Objects.requireNonNull(malformed.error().specSpan()).origin(),
        "the declaration's name");
    equal(2L, malformed.line(), "the line of the declaration");
  }

  private static String selected(String text, @Nullable Span span) {
    Objects.requireNonNull(span);
    return text.substring((int) span.start(), (int) span.end());
  }

  private void reads() {
    // A job of two steps, a job of none and a job of one.
    Data data = spec.read(files.path("jobs.txt"));
    long n = data.get(Jobshop.n);
    long[] sizes = data.get(Jobshop.jobsM);
    List<long[]> machines = data.get(Jobshop.jobsStepsMachine);
    List<long[]> durations = data.get(Jobshop.jobsStepsDuration);
    List<Value.RecordValue> jobs = data.get(Jobshop.jobs);
    List<List<Value.RecordValue>> steps = data.get(Jobshop.jobsSteps);
    equal(3L, n, "n");
    equal(new long[] {2, 0, 1}, sizes, "the sizes");
    rows(List.of(new long[] {0, 1}, new long[] {}, new long[] {0}), machines, "machines");
    rows(List.of(new long[] {4, 3}, new long[] {}, new long[] {5}), durations, "durations");
    equal(3, jobs.size(), "a record for each job");
    equal(List.of(2, 0, 1), steps.stream().map(List::size).toList(), "the steps of each job");

    // The handles of the processor, of the same names, read the same.
    equal(sizes, data.get(ShopHandles.jobsM), "the sizes through the processor's handle");
    rows(durations, data.get(ShopHandles.jobsStepsDuration), "the processor's durations");

    // The record of the processor.
    ShopData shop = ShopHandles.reader.read(files.path("jobs.txt"));
    var expected =
        new ShopData(
            3,
            List.of(
                new ShopData.Jobs(
                    2, List.of(new ShopData.JobsSteps(0, 4), new ShopData.JobsSteps(1, 3))),
                new ShopData.Jobs(0, List.of()),
                new ShopData.Jobs(1, List.of(new ShopData.JobsSteps(0, 5)))));
    equal(expected, shop, "the record");
    equal(3L, shop.jobs().getFirst().steps().getLast().duration(), "a component of the record");
    equal(shop, ShopHandles.reader.of(data), "a record of data that was read before");

    // Untyped access: records, indices and projections, and an array without elements.
    Value.ArrayValue views = data.root().getArray("jobs");
    for (int job = 0; job < machines.size(); job++) {
      Value.ArrayValue own = views.getRecord(job).getArray("steps");
      equal((int) sizes[job], own.size(), "the steps of job " + job);
      equal(durations.get(job), own.project("duration").toLongArray(), "job " + job);
      equal(machines.get(job), steps(jobs.get(job), "machine"), "the machines of job " + job);
      for (int step = 0; step < own.size(); step++) {
        equal(machines.get(job)[step], own.getRecord(step).getLong("machine"), "a machine");
        equal(steps.get(job).get(step).toString(), own.get(step).toString(), "a step by its index");
      }
    }
    Value.ArrayValue projected = views.project("steps", "duration");
    equal("[[4,3],[],[5]]", projected.toString(), "the projection");
    equal(durations.getLast(), projected.getArray(2).toLongArray(), "a row of the projection");
    thrown(IndexOutOfBoundsException.class, () -> projected.getArray(1).getLong(0));
    thrown(IllegalArgumentException.class, () -> data.root().get("absent"));
    thrown(IllegalArgumentException.class, () -> data.get(client.views.Qaplib.a));
  }

  private static long[] steps(Value.RecordValue job, String field) {
    return job.getArray("steps").project(field).toLongArray();
  }

  /** Results stay as they are: after another read, without their spec, and when a copy changes. */
  private void retained() {
    Data first = prepare(declaration()).read(files.path("jobs.txt"));
    Value.RecordValue step =
        first.root().getArray("jobs").getRecord(0).getArray("steps").getRecord(1);
    long[] sizes = first.get(Jobshop.jobsM);
    spec.read(files.path("wide.txt"));
    equal(3L, step.getLong("duration"), "a view after another read");
    sizes[0] = 7;
    equal(new long[] {2, 0, 1}, first.get(Jobshop.jobsM), "the data after a change to a copy");
    thrown(
        UnsupportedOperationException.class,
        () -> first.get(Jobshop.jobsStepsDuration).set(0, sizes));
  }

  private void errors() {
    IrisException bounds =
        error(ErrorCode.E_INPUT_BOUNDS, () -> spec.read("2147483647\n", "big.txt"));
    equal(
        """
        {"iris":"1.0","code":"E-INPUT-BOUNDS","class":"input",\
        "message":"%s",\
        "spec_span":{"origin":"jobshop.iris","start":3,"end":20,"line":1,"column":4},\
        "input_span":{"origin":"big.txt","start":0,"end":10,"line":1,"column":1},\
        "path":["n"],"instance":null,"context":[]}
        """
            // The message is for people, and each implementation has its own.
            .formatted(bounds.error().message()),
        bounds.error().toJson(),
        "the error document");
    equal("input", handling(bounds.code()), "the handling of a code without a case");
    equal("E-INPUT-BOUNDS", bounds.code().toString(), "a code in text");
    equal(Optional.empty(), bounds.callSite(), "a call site without a spec builder");
    equal(Optional.of(ErrorCode.E_INPUT_BOUNDS), ErrorCode.of("E-INPUT-BOUNDS"), "a code by text");
    equal(Optional.empty(), ErrorCode.of("E-INPUT-FUTURE"), "a code of a later release");

    IrisException reused =
        error(ErrorCode.E_CHECK_FAILED, () -> spec.read("1\n2 0 4 0 3\n", "reused.txt"));
    equal("machine used twice", reused.error().message(), "the message of the check");
    equal("reject the instance", handling(reused.code()), "the handling of a failed check");
    equal(new Span("reused.txt", 8, 9, 2, 7), reused.span(), "the second use");
    equal(
        List.of(
            new PathElement.Name("jobs"),
            new PathElement.Index(0),
            new PathElement.Name("steps"),
            new PathElement.Index(1),
            new PathElement.Name("machine")),
        reused.error().path(),
        "the path of the second use");
    IrisException missing =
        error(ErrorCode.E_INPUT_MISSING, () -> spec.read("2\n1 0\n0\n", "short.txt"));
    equal("jobs[0].steps[0].duration", path(missing), "the path of a missing value");
    equal(new Span("short.txt", 5, 5, 2, 4), missing.span(), "the place of a missing value");
  }

  static String path(IrisException error) {
    return PathElement.text(Objects.requireNonNull(error.error().path()));
  }

  private void narrowing() {
    Data wide = spec.read(files.path("wide.txt"));
    Value.ArrayValue durations = wide.root().getArray("jobs").project("steps", "duration");
    NarrowingException misfit =
        thrown(NarrowingException.class, () -> durations.getArray(1).toIntArray());
    equal("jobs[1].steps[0].duration", PathElement.text(misfit.path()), "the first misfit");
    equal(3_000_000_000L, misfit.value(), "its value");
    // The read stays, and the rows that fit narrow.
    equal(new long[] {3_000_000_000L, 5}, durations.getArray(1).toLongArray(), "the wide row");
    equal(new int[] {4}, durations.getArray(0).toIntArray(), "a row that fits");
    equal(new int[] {1, 2, 1}, wide.root().getArray("jobs").project("m").toIntArray(), "sizes");
    equal(3, wide.root().getInt("n"), "a scalar");
    equal(5, durations.getArray(1).getInt(1), "an element that fits");
    NarrowingException element =
        thrown(NarrowingException.class, () -> durations.getArray(1).getInt(0));
    equal(misfit.path(), element.path(), "the path of an element");
  }

  /** A stop and an unreadable file are no language errors. */
  private void hostFailures() {
    thrown(
        ResourceStopException.class,
        () -> spec.read(files.path("jobs.txt"), ReadOptions.of().withMaxWork(1)));
    equal(
        3L,
        spec.read(files.path("jobs.txt"), ReadOptions.of().withMaxWork(1_000_000)).get(Jobshop.n),
        "a read within its limit");
    thrown(UncheckedIOException.class, () -> spec.read(files.path("absent.txt")));
  }

  /** One spec and one reader serve several threads, and results cross them. */
  private void threads() {
    String document = spec.read(files.path("jobs.txt")).toJson();
    ShopData record = ShopHandles.reader.read(files.path("jobs.txt"));
    try (var executor = Executors.newFixedThreadPool(4)) {
      List<Future<Data>> reads = new ArrayList<>();
      List<Future<ShopData>> records = new ArrayList<>();
      for (int read = 0; read < 16; read++) {
        reads.add(executor.submit(() -> spec.read(files.path("jobs.txt"))));
        records.add(executor.submit(() -> ShopHandles.reader.read(files.path("jobs.txt"))));
      }
      reads.forEach(read -> equal(document, result(read).toJson(), "a read on a thread"));
      records.forEach(read -> equal(record, result(read), "a record of a thread"));
    }
  }

  private static <T> T result(Future<T> read) {
    try {
      return read.get();
    } catch (ExecutionException | InterruptedException failure) {
      throw new AssertionError(failure);
    }
  }

  private static void rows(List<long[]> expected, List<long[]> actual, String what) {
    require(
        Arrays.deepEquals(expected.toArray(), actual.toArray()),
        what + ": " + Arrays.deepToString(actual.toArray()));
  }
}
