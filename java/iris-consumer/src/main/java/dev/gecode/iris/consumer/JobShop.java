package dev.gecode.iris.consumer;

import dev.gecode.iris.Data;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import java.util.ArrayList;
import java.util.List;

/**
 * A job shop instance, read with the opening reader of the Specification and copied into the types
 * a solver would use.
 *
 * @param jobs the jobs, each with its steps in order
 */
public record JobShop(List<Job> jobs) {
  /** The opening reader: a count of jobs, then one line per job with its steps. */
  public static final String READER =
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

  /** The prepared reader, which every read shares. */
  public static final Spec SPEC = Spec.parse(READER, "jobshop.iris");

  /** Copies the list, so that the instance is immutable. */
  public JobShop {
    jobs = List.copyOf(jobs);
  }

  /**
   * One job.
   *
   * @param steps the steps, in the order they run
   */
  public record Job(List<Step> steps) {
    /** Copies the list, so that the job is immutable. */
    public Job {
      steps = List.copyOf(steps);
    }
  }

  /**
   * One step of a job.
   *
   * @param machine the machine it runs on
   * @param duration how long it takes
   */
  public record Step(long machine, long duration) {}

  /**
   * Reads an instance.
   *
   * @param input the text of the instance
   * @return the instance
   * @throws dev.gecode.iris.IrisException if the input does not match the reader
   */
  public static JobShop read(String input) {
    return of(SPEC.read(input, "instance"));
  }

  /**
   * Copies read data by walking its records.
   *
   * @param data data that {@link #SPEC} read, or an instance of a JSPLIB or OR-Library file that
   *     the reader in {@code formats/jobshop} read, as both have the same jobs
   * @return the instance
   */
  public static JobShop of(Data data) {
    List<Job> jobs = new ArrayList<>();
    for (Value job : data.root().getArray("jobs")) {
      List<Step> steps = new ArrayList<>();
      for (Value step : ((Value.RecordValue) job).getArray("steps")) {
        var fields = (Value.RecordValue) step;
        steps.add(new Step(fields.getLong("machine"), fields.getLong("duration")));
      }
      jobs.add(new Job(steps));
    }
    return new JobShop(jobs);
  }

  /**
   * Returns the durations of each job's steps, through the projection {@code jobs.steps.duration}.
   *
   * @param data data that {@link #SPEC} read
   * @return one array per job, empty for a job without steps
   */
  public static List<long[]> durations(Data data) {
    List<long[]> durations = new ArrayList<>();
    for (Value job : data.root().getArray("jobs").project("steps", "duration")) {
      durations.add(((Value.ArrayValue) job).toLongArray());
    }
    return durations;
  }
}
