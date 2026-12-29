package dev.gecode.iris.consumer;

import dev.gecode.iris.Data;
import dev.gecode.iris.Value;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.LongStream;

/**
 * One of Taillard's flow shop or job shop instances, whose header says which it is. A file has
 * several, and {@code formats/taillard} has their reader.
 *
 * @param seed the seed that generated the times, which is the key of the instance
 * @param lower the lower bound on the makespan that the file gives
 * @param upper the upper bound on the makespan that the file gives
 * @param durations how long each step of each job takes, in the order the steps run
 * @param machines the machine of each step of each job, which count from 0
 */
public record Taillard(
    long seed, long lower, long upper, List<List<Long>> durations, List<List<Long>> machines) {
  /** Copies the lists, so that the instance is immutable. */
  public Taillard {
    durations = durations.stream().map(List::copyOf).toList();
    machines = machines.stream().map(List::copyOf).toList();
  }

  /**
   * Copies read data.
   *
   * @param data an instance that the Taillard reader read
   * @return the instance
   */
  public static Taillard of(Data data) {
    Value.VariantValue variant = data.root().getVariant("shop");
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
    return new Taillard(
        shop.getLong("seed"), shop.getLong("lower"), shop.getLong("upper"), durations, machines);
  }
}
