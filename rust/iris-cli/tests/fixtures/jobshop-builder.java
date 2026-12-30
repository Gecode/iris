import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Value;
import dev.gecode.iris.build.Builder;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.RecordField;
import java.util.List;

final class SpecBuilder {
  static final IntField<Long> n = intField("n");
  static final RecordField<List<Value.RecordValue>> jobs = record1("jobs");
  static final IntField<long[]> jobsM = int1("jobs.m");
  static final RecordField<List<List<Value.RecordValue>>> jobsSteps = record2("jobs.steps");
  static final IntField<List<long[]>> jobsStepsMachine = int2("jobs.steps.machine");
  static final IntField<List<long[]>> jobsStepsDuration = int2("jobs.steps.duration");

  private SpecBuilder() {}

  static Builder specBuilder() {
    return builder(SpecBuilder::body);
  }

  private static void body() {
    read(n, atLeast(1));
    read(
        jobs,
        array(
            n,
            line(
                block(() -> {
                  read(jobsM, atLeast(0));
                  read(
                      jobsSteps,
                      array(
                          jobsM,
                          block(() -> {
                            read(jobsStepsMachine, atLeast(0).below(jobsM));
                            read(jobsStepsDuration, atLeast(0));
                          })));
                  check(distinct(jobsStepsMachine), "machine used twice");
                }))));
  }

  public static void main(String[] args) {
    System.out.print(specBuilder().source());
  }
}
