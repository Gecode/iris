package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.Spec;
import dev.gecode.iris.build.Gecode;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.Part;
import dev.gecode.iris.build.Pattern;
import dev.gecode.iris.build.RecordName;
import dev.gecode.iris.build.StringField;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;

/**
 * A PSPLIB reader for single-mode resource-constrained project scheduling: each job's successors,
 * duration and resource requests, and the capacity of each resource. Jobs are numbered from 1; the
 * first is the supersource and the last the supersink.
 */
public final class BuildPsplib {
  public static final IntField<Long> nJobs = int0("n_jobs");
  public static final IntField<Long> horizon = int0("horizon");
  public static final IntField<Long> nResources = int0("n_resources");
  public static final IntField<List<long[]>> successor = int2("successor");
  public static final IntField<long[]> duration = int1("duration");
  public static final IntField<List<long[]>> request = int2("request");
  public static final IntField<long[]> capacity = int1("capacity");

  private static final StringField<String> basedata = string0("basedata");
  private static final IntField<Long> seed = int0("seed");
  private static final IntField<Long> nRenewable = int0("n_renewable");
  private static final IntField<Long> nNonrenewable = int0("n_nonrenewable");
  private static final IntField<Long> nDoubly = int0("n_doubly");
  private static final IntField<Long> nProjectJobs = int0("n_project_jobs");
  private static final IntField<Long> releaseDate = int0("release_date");
  private static final IntField<Long> dueDate = int0("due_date");
  private static final IntField<Long> tardinessCost = int0("tardiness_cost");
  private static final IntField<Long> mpmTime = int0("mpm_time");
  private static final IntField<long[]> nSuccessors = int1("n_successors");

  private static final RecordName job = recordName("job", "jobs");
  private static final RecordName requests = recordName("_", "requests");

  /** A line of asterisks between the parts of a file. */
  private static final Pattern STARS = pattern("*", restOfLine());

  /** A file holds one project, number 1. */
  private static final Part PROJECT_ONE = validate(range(1).to(1));

  public static final Spec spec =
      spec(
          "psplib",
          () -> {
            line(STARS);
            line("file with basedata : ", capture(basedata, word()));
            line("initial value random generator : ", capture(seed, intType()));
            line(STARS);
            line("projects : ", PROJECT_ONE);
            line("jobs (incl. supersource/sink ) : ", capture(nJobs, atLeast(3)));
            line("horizon : ", capture(horizon, atLeast(0)));
            line("RESOURCES");
            line("- renewable : ", capture(nRenewable, atLeast(0)), " R");
            line("- nonrenewable : ", capture(nNonrenewable, atLeast(0)), " N");
            line("- doubly constrained : ", capture(nDoubly, atLeast(0)), " D");
            line(STARS);

            line("PROJECT INFORMATION:");
            line("pronr. #jobs rel.date duedate tardcost MPM-Time");
            line(
                PROJECT_ONE,
                " ",
                capture(nProjectJobs, intType()),
                " ",
                capture(releaseDate, atLeast(0)),
                " ",
                capture(dueDate, atLeast(0)),
                " ",
                capture(tardinessCost, atLeast(0)),
                " ",
                capture(mpmTime, atLeast(0)));
            check(
                nProjectJobs.eq(nJobs.minus(2)),
                "#jobs must be the number of jobs without the supersource and the supersink");

            line(STARS);
            line("PRECEDENCE RELATIONS:");
            line("jobnr. #modes #successors successors");
            repeat(
                nJobs,
                job,
                () -> {
                  index(1);
                  read(discard(), range(1).to(1)); // the number of modes
                  read(nSuccessors, range(0).to(nJobs.minus(1)));
                  read(successor, range(2).to(nJobs).dim(nSuccessors));
                });
            check(distinct(job.get(successor)), "a job lists a successor twice");
            check(
                job.at(nJobs.minus(1)).get(nSuccessors).eq(0),
                "the supersink must have no successors");

            line(STARS);
            line("REQUESTS/DURATIONS:");
            line("jobnr. mode duration ", restOfLine());
            line("-", restOfLine());
            let(nResources, nRenewable.plus(nNonrenewable).plus(nDoubly));
            repeat(
                nJobs,
                requests,
                () -> {
                  index(1);
                  read(discard(), range(1).to(1)); // the mode
                  read(duration, atLeast(0));
                  read(request, atLeast(0).dim(nResources));
                });
            var supersource = requests.at(0).get(duration);
            var supersink = requests.at(nJobs.minus(1)).get(duration);
            check(
                supersource.eq(0).and(supersink.eq(0)),
                "the supersource and the supersink must have duration 0");
            check(
                sum(over(duration).named("d"), d -> d).le(Gecode.intMax),
                "the total duration is too large");

            line(STARS);
            line("RESOURCEAVAILABILITIES:");
            line(restOfLine());
            read(capacity, atLeast(0).dim(nResources));
            line(STARS);
          });

  private BuildPsplib() {}

  public static void main(String[] args) {
    Data data = spec.read(Path.of("formats/psplib/cases/four-jobs/input.txt"));
    System.out.printf("%d jobs, horizon %d%n", data.get(nJobs), data.get(horizon));
    System.out.printf(
        "%d resources with capacities %s%n",
        data.get(nResources), Arrays.toString(data.get(capacity)));
    List<long[]> successors = data.get(successor);
    long[] durations = data.get(duration);
    List<long[]> requests = data.get(request);
    for (int j = 0; j < durations.length; j++) {
      System.out.printf(
          "job %d: duration %d, requests %s, successors %s%n",
          j + 1,
          durations[j],
          Arrays.toString(requests.get(j)),
          Arrays.toString(successors.get(j)));
    }
  }
}
