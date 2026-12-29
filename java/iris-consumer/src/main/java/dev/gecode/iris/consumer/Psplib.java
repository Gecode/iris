package dev.gecode.iris.consumer;

import dev.gecode.iris.Data;
import dev.gecode.iris.Value;
import java.util.ArrayList;
import java.util.List;

/**
 * A single-mode PSPLIB project, read with the PSPLIB reader of the Specification and copied into
 * the types a scheduler would use.
 *
 * @param horizon the upper bound on the makespan
 * @param jobs the jobs, the source first and the sink last
 * @param capacity the capacity of each resource
 */
public record Psplib(long horizon, List<Job> jobs, List<Long> capacity) {
  /** Copies the lists, so that the instance is immutable. */
  public Psplib {
    jobs = List.copyOf(jobs);
    capacity = List.copyOf(capacity);
  }

  /**
   * One job.
   *
   * @param duration how long it takes
   * @param demand what it uses of each resource
   * @param successors the numbers of the jobs that start after it ends, from 1
   */
  public record Job(long duration, List<Long> demand, List<Long> successors) {
    /** Copies the lists, so that the job is immutable. */
    public Job {
      demand = List.copyOf(demand);
      successors = List.copyOf(successors);
    }
  }

  /**
   * Copies read data, joining each job's successors with its request.
   *
   * @param data data that the PSPLIB reader read
   * @return the project
   */
  public static Psplib of(Data data) {
    Value.ArrayValue precedence = data.root().getArray("precedence");
    Value.ArrayValue requests = data.root().getArray("requests");
    List<Job> jobs = new ArrayList<>();
    for (int k = 0; k < requests.size(); k++) {
      Value.RecordValue request = requests.getRecord(k);
      jobs.add(
          new Job(
              request.getLong("duration"),
              longs(request.getArray("demand")),
              longs(precedence.getRecord(k).getArray("successors"))));
    }
    return new Psplib(
        data.root().getLong("horizon"), jobs, longs(data.root().getArray("capacity")));
  }

  private static List<Long> longs(Value.ArrayValue array) {
    List<Long> values = new ArrayList<>();
    for (long value : array.toLongArray()) {
      values.add(value);
    }
    return values;
  }
}
