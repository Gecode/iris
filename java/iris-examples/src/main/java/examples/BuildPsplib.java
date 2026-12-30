package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import dev.gecode.iris.build.Capture;
import dev.gecode.iris.build.IntExpr;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.IntOperand;
import dev.gecode.iris.build.RecordField;
import dev.gecode.iris.build.StringField;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;

/**
 * Reads the single-mode files (.sm) of PSPLIB: a fixed header, the project's line, the successors
 * of each job, the duration and resource demands of each job, and the capacity of each resource.
 * Jobs are numbered from 1. The first is the supersource, and the last the supersink.
 */
public final class BuildPsplib {
  public static final StringField<String> basedata = stringField("basedata");
  public static final IntField<Long> seed = intField("seed");
  public static final IntField<Long> jobs = intField("jobs");
  public static final IntField<Long> horizon = intField("horizon");
  public static final IntField<Long> renewable = intField("renewable");
  public static final IntField<Long> nonrenewable = intField("nonrenewable");
  public static final IntField<Long> doubly = intField("doubly");
  public static final IntField<Long> actual = intField("actual");
  public static final IntField<Long> release = intField("release");
  public static final IntField<Long> due = intField("due");
  public static final IntField<Long> cost = intField("cost");
  public static final IntField<Long> mpm = intField("mpm");
  public static final RecordField<List<Value.RecordValue>> precedence = record1("precedence");
  public static final IntField<long[]> precedenceId = int1("precedence.id");
  public static final IntField<List<long[]>> successors = int2("precedence.successors");
  public static final RecordField<List<Value.RecordValue>> requests = record1("requests");
  public static final IntField<long[]> requestId = int1("requests.id");
  public static final IntField<long[]> duration = int1("requests.duration");
  public static final IntField<List<long[]>> demand = int2("requests.demand");
  public static final IntField<long[]> capacity = int1("capacity");

  /** The number of a resource in a label, which the data does not have. */
  private static final IntField<Long> label = intField("k");

  public static final Spec spec = spec(BuildPsplib::psplib);

  private BuildPsplib() {}

  static void psplib() {
    var count = defineType("Count", atLeast(0));
    Capture one = ignored(range(1, 1));
    lineOf("*");
    readLine("file with basedata : {}", capture(basedata, word()));
    readLine("initial value random generator : {}", capture(seed, intType()));
    lineOf("*");
    readLine("projects : {}", one);
    readLine("jobs (incl. supersource/sink ) : {}", capture(jobs, count));
    check(jobs.ge(3), "project needs a job");
    readLine("horizon : {}", capture(horizon, count));
    readLine("RESOURCES");
    readLine("- renewable : {} R", capture(renewable, count));
    readLine("- nonrenewable : {} N", capture(nonrenewable, count));
    readLine("- doubly constrained : {} D", capture(doubly, count));
    var resources = let("resources", renewable.plus(nonrenewable).plus(doubly));

    lineOf("*");
    readLine("PROJECT INFORMATION:");
    readLine("pronr. #jobs rel.date duedate tardcost MPM-Time");
    readLine(
        "{} {} {} {} {} {}",
        one,
        capture(actual, count),
        capture(release, count),
        capture(due, count),
        capture(cost, count),
        capture(mpm, count));
    check(actual.eq(jobs.minus(2)), "wrong job count");

    lineOf("*");
    readLine("PRECEDENCE RELATIONS:");
    readLine("jobnr. #modes #successors successors");
    read(
        precedence,
        array(
            jobs,
            i ->
                line(
                    block(() -> {
                      jobNumber(precedenceId, i);
                      read(successors, array(atLeast(0).below(jobs), range(2, jobs)));
                      check(distinct(successors), "duplicate successor");
                    }))));
    IntExpr sink = jobs.minus(1);
    check(size(precedence.at(sink).get(successors)).eq(0), "sink has successors");

    lineOf("*");
    var labels =
        defineType(
            "ResourceLabels",
            block(() -> {
              resourceLabels("R", renewable);
              resourceLabels("N", nonrenewable);
              resourceLabels("D", doubly);
            }));
    readLine("REQUESTS/DURATIONS:");
    readLine(() -> {
      expect("jobnr.");
      expect("mode");
      expect("duration");
      discard(labels);
    });
    lineOf("-");
    read(
        requests,
        array(
            jobs,
            i ->
                line(
                    block(() -> {
                      jobNumber(requestId, i);
                      read(duration, count);
                      read(demand, array(resources, count));
                    }))));
    check(
        requests.at(0).get(duration).eq(0).and(requests.at(sink).get(duration).eq(0)),
        "nonzero endpoint");

    lineOf("*");
    readLine("RESOURCEAVAILABILITIES:");
    discard(line(labels));
    read(capacity, line(array(resources, count)));
    lineOf("*");
  }

  /** Reads the number of the job at index {@code i} and its number of modes, 1. */
  private static void jobNumber(IntField<long[]> id, IntExpr i) {
    read(id, intType());
    check(id.eq(i.plus(1)), "wrong job number");
    discard(range(1, 1));
  }

  /** Reads the labels of one kind of resource, such as {@code R 1 R 2}. */
  private static void resourceLabels(String letter, IntOperand count) {
    discard(
        array(
            count,
            i ->
                block(() -> {
                  expect(letter);
                  read(label, intType());
                  check(label.eq(i.plus(1)), "wrong " + letter);
                })));
  }

  public static void main(String[] args) {
    Data data = spec.read(Path.of("formats/psplib/cases/nonrenewable/input.txt"));
    System.out.printf(
        "%s: %d jobs, horizon %d%n", data.get(basedata), data.get(jobs), data.get(horizon));
    System.out.printf(
        "%d renewable and %d nonrenewable resources, capacities %s%n",
        data.get(renewable), data.get(nonrenewable), Arrays.toString(data.get(capacity)));
    long[] durations = data.get(duration);
    for (int job = 0; job < durations.length; job++) {
      System.out.printf(
          "job %d: duration %d, demand %s, successors %s%n",
          job + 1,
          durations[job],
          Arrays.toString(data.get(demand).get(job)),
          Arrays.toString(data.get(successors).get(job)));
    }

    try {
      var _ = spec.read(Path.of("formats/psplib/cases/unknown-successor/input.txt"));
    } catch (IrisException e) {
      String path = PathElement.text(Objects.requireNonNull(e.error().path()));
      System.out.printf("%n%s at line %d, path %s%n", e.code(), e.line(), path);
      System.out.println(e.error().message());
    }
  }
}
