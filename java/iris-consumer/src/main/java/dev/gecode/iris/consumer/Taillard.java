package dev.gecode.iris.consumer;

import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.LongStream;

/**
 * One of Taillard's flow shop or job shop instances, whose header says which it is.
 *
 * @param lower the lower bound on the makespan that the file gives
 * @param upper the upper bound on the makespan that the file gives
 * @param durations how long each step of each job takes, in the order the steps run
 * @param machines the machine of each step of each job, which count from 0
 */
public record Taillard(
    long lower, long upper, List<List<Long>> durations, List<List<Long>> machines) {
  /** Reads one instance; a flow shop has a row for each machine and a job shop one for each job. */
  public static final String READER =
      """
      type Count = 1..
      shop: choice {
        line "number of jobs, number of machines, initial seed, upper bound and lower bound :" => flow {
          line "{jobs:Count} {machines:Count} {seed:int} {upper:int} {lower:int}"
          line "processing times :"
          duration_by_machine: matrix[machines, jobs] 0.. strict
        }
        line "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound" => job {
          line "{jobs:Count} {machines:Count} {seed:int} {machine_seed:int} {upper:int} {lower:int}"
          line "Times"
          duration_by_job: matrix[jobs, machines] 0.. strict
          line "Machines"
          order: matrix[jobs, machines] 1..machines subtract 1 strict
          check all(row in order: distinct(row)) "machine repeated"
        }
      }
      check shop.lower <= shop.upper "bounds reversed"
      """;

  /** The prepared reader, which every read shares. */
  public static final Spec SPEC = Spec.parse(READER, "taillard.iris");

  /** Copies the lists, so that the instance is immutable. */
  public Taillard {
    durations = durations.stream().map(List::copyOf).toList();
    machines = machines.stream().map(List::copyOf).toList();
  }

  /**
   * Reads an instance.
   *
   * @param input the text of the instance
   * @return the instance
   * @throws dev.gecode.iris.IrisException if the input does not match the reader
   */
  public static Taillard read(String input) {
    Value.VariantValue variant = SPEC.read(input, "instance").root().getVariant("shop");
    Value.RecordValue shop = variant.record();
    List<List<Long>> durations;
    List<List<Long>> machines;
    if (variant.tag().equals("flow")) {
      Value.MatrixValue times = shop.getMatrix("duration_by_machine");
      durations = new ArrayList<>();
      machines = new ArrayList<>();
      for (int job = 0; job < times.columns(); job++) {
        List<Long> steps = new ArrayList<>();
        for (int machine = 0; machine < times.rows(); machine++) {
          steps.add(times.getLong(machine, job));
        }
        durations.add(steps);
        machines.add(LongStream.range(0, times.rows()).boxed().toList());
      }
    } else {
      durations = Longs.rows(shop.getMatrix("duration_by_job"));
      machines = Longs.rows(shop.getMatrix("order"));
    }
    return new Taillard(shop.getLong("lower"), shop.getLong("upper"), durations, machines);
  }
}
