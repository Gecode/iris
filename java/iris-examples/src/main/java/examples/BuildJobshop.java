package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.FieldPath;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.RecordReader;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Span;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.RecordField;
import dev.gecode.iris.build.StringField;
import java.io.IOException;
import java.lang.invoke.MethodHandles;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;
import java.util.stream.Collectors;
import org.jspecify.annotations.Nullable;

/**
 * Reads OR-Library and JSPLIB files, one or more instances to a file: wrapper lines, an optional
 * name, a header line with the numbers of jobs and machines, then one line per job of machine and
 * duration pairs.
 */
public final class BuildJobshop {
  public static final StringField<@Nullable String> name = optionalString0("name");
  public static final IntField<Long> nJobs = int0("n_jobs");
  public static final IntField<Long> nMachines = int0("n_machines");
  public static final RecordField<List<Value.RecordValue>> jobs = record1("jobs");
  public static final RecordField<List<List<Value.RecordValue>>> steps = record2("jobs.steps");
  public static final IntField<List<long[]>> machine = int2("jobs.steps.machine");
  public static final IntField<List<long[]>> duration = int2("jobs.steps.duration");

  public static final Spec spec = spec(BuildJobshop::jobshop);

  /** The same data as records, which keep each machine with its duration. */
  record Shop(
      @Nullable String name,
      @FieldPath("n_jobs") long nJobs,
      @FieldPath("n_machines") long nMachines,
      List<Job> jobs) {}

  record Job(List<Step> steps) {}

  record Step(long machine, long duration) {
    @Override
    public String toString() {
      return "m" + machine + " for " + duration;
    }
  }

  private BuildJobshop() {}

  static void jobshop() {
    comment("#", "+++");
    ignoreBlankLines();
    instances(
        key(name),
        () -> {
          sections(
              until("{} {}", capture(nJobs, atLeast(1)), capture(nMachines, atLeast(1))),
              skipOther(),
              () -> arm(name, "instance", optional(), word()));
          read(jobs, array(nJobs, line(block(BuildJobshop::job))));
        });
  }

  private static void job() {
    read(
        steps,
        array(
            nMachines,
            block(() -> {
              read(machine, atLeast(0).below(nMachines));
              read(duration, atLeast(0));
            })));
    check(distinct(machine), "a job uses a machine twice");
  }

  public static void main(String[] args) throws IOException {
    RecordReader<Shop> reader = spec.reader(Shop.class, MethodHandles.lookup());
    Path orLibrary = Path.of("formats/jobshop/cases/or-library/input.txt");
    print(reader.of(spec.read(orLibrary, Selector.key("handmade-or"))));
    Data unnamed = spec.read(Path.of("formats/jobshop/cases/jsplib/input.txt"));
    print(reader.of(unnamed));
    // The handles read one field of every step.
    long work = unnamed.get(duration).stream().flatMapToLong(Arrays::stream).sum();
    System.out.println("  total duration " + work);

    // The read names its input itself, to print the same on every platform.
    String path = "formats/jobshop/cases/duplicate-machine/input.txt";
    byte[] input = Files.readAllBytes(Path.of(path));
    try {
      var _ = spec.read(input, path, Selector.key("handmade-invalid"));
    } catch (IrisException e) {
      IrisError error = e.error();
      Span span = Objects.requireNonNull(error.inputSpan());
      System.out.printf(
          "%n%s at %s:%d:%d%n", error.code().text(), span.origin(), span.line(), span.column());
      System.out.println(error.message());
      System.out.println("path " + PathElement.text(Objects.requireNonNull(error.path())));
      int start = Math.toIntExact(span.start());
      int length = Math.toIntExact(span.end()) - start;
      System.out.println("token " + new String(input, start, length, StandardCharsets.UTF_8));
      // The call site of the statement: the line of the check in job().
      System.out.println("call site " + e.callSite().orElseThrow());
    }
  }

  private static void print(Shop shop) {
    System.out.printf(
        "%s: %d jobs on %d machines%n",
        Objects.requireNonNullElse(shop.name(), "unnamed"), shop.nJobs(), shop.nMachines());
    for (int job = 0; job < shop.jobs().size(); job++) {
      String steps =
          shop.jobs().get(job).steps().stream()
              .map(Step::toString)
              .collect(Collectors.joining(", "));
      System.out.println("  job " + job + ": " + steps);
    }
  }
}
