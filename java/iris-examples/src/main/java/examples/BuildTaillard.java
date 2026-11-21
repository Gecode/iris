package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.Params;
import dev.gecode.iris.Spec;
import dev.gecode.iris.build.Gecode;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.RecordName;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/**
 * A reader for Taillard's flow shop and job shop instances. A file holds several instances, each
 * named by its (time) seed; the label line before the counts tells the two kinds apart. A flow shop
 * instance has no machine orders.
 */
public final class BuildTaillard {
  // Both kinds of instance define these entries, each in its own optional arm.
  public static final IntField<@Nullable Long> name = int0("name").optional();
  public static final IntField<@Nullable Long> nJobs = int0("n_jobs").optional();
  public static final IntField<@Nullable Long> nMachines = int0("n_machines").optional();
  public static final IntField<@Nullable Long> upperBound = int0("upper_bound").optional();
  public static final IntField<@Nullable Long> lowerBound = int0("lower_bound").optional();
  public static final IntField<@Nullable List<long[]>> duration = int2("duration").optional();
  public static final IntField<@Nullable List<long[]>> machine = int2("machine").optional();

  private static final IntField<@Nullable Long> seed = int0("seed").optional();
  private static final IntField<@Nullable Long> timeSeed = int0("time_seed").optional();
  private static final IntField<@Nullable Long> machineSeed = int0("machine_seed").optional();

  private static final RecordName job = recordName("job", "jobs");

  /** The label line before the counts of a flow shop instance. */
  private static final String FLOW_SHOP =
      "number of jobs, number of machines, initial seed, upper bound and lower bound :";

  /** The label line before the counts of a job shop instance. */
  private static final String JOB_SHOP =
      "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound";

  public static final Spec spec =
      spec(
          "taillard",
          () ->
              instances(() -> {
                sections(() -> {
                  arm(
                      FLOW_SHOP,
                      optional(),
                      last(),
                      () -> {
                        line(
                            capture(nJobs, atLeast(1)),
                            " ",
                            capture(nMachines, atLeast(1)),
                            " ",
                            capture(seed, intType()),
                            " ",
                            capture(upperBound, intType()),
                            " ",
                            capture(lowerBound, intType()));
                        let(name, seed);
                        line("processing times :");
                        // One row per machine, one column per job
                        read(duration, atLeast(0).dim(nMachines).dim(nJobs));
                      });
                  arm(
                      JOB_SHOP,
                      optional(),
                      last(),
                      () -> {
                        line(
                            capture(nJobs, atLeast(1)),
                            " ",
                            capture(nMachines, atLeast(1)),
                            " ",
                            capture(timeSeed, intType()),
                            " ",
                            capture(machineSeed, intType()),
                            " ",
                            capture(upperBound, intType()),
                            " ",
                            capture(lowerBound, intType()));
                        let(name, timeSeed);
                        line("Times");
                        read(duration, atLeast(0).dim(nJobs).dim(nMachines));
                        line("Machines");
                        repeat(
                            nJobs,
                            job,
                            () -> read(machine, range(1).to(nMachines).dim(nMachines).offset(-1)));
                        check(
                            distinct(job.get(machine)),
                            "a job uses a machine twice; each job must use every machine once");
                      });
                });

                check(lowerBound.le(upperBound), "the lower bound exceeds the upper bound");
                check(sum(duration).le(Gecode.intMax), "the total duration is too large");
              }));

  private BuildTaillard() {}

  public static void main(String[] args) {
    // A number selects an instance by its position, so a seed is no selector.
    printInstance("flow-shop-second", Params.of("instance", "2"));
    printInstance("job-shop", Params.of());
  }

  /** Reads the case {@code example} and prints its instance. */
  private static void printInstance(String example, Params params) {
    Data data = spec.read(Path.of("formats/taillard/cases/" + example + "/input.txt"), params);
    System.out.printf(
        "instance %d: %d jobs on %d machines, bounds %d..%d%n",
        data.get(name),
        data.get(nJobs),
        data.get(nMachines),
        data.get(lowerBound),
        data.get(upperBound));
    // Each kind of instance reads the durations.
    for (long[] row : Objects.requireNonNull(data.get(duration))) {
      System.out.println("  durations " + Arrays.toString(row));
    }
    List<long[]> machines = data.get(machine);
    if (machines != null) {
      for (long[] row : machines) {
        System.out.println("  machines " + Arrays.toString(row));
      }
    }
  }
}
