package examples;

import dev.gecode.iris.Data;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;

public final class Read {
  public static void main(String[] args) {
    Spec spec =
        Spec.parse(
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
            """,
            "jobshop.iris");
    Data data = spec.read("2\n2 0 4 1 3\n0\n", "jobs.txt");

    System.out.println(data.root().getLong("n"));
    Value.ArrayValue jobs = data.root().getArray("jobs");
    System.out.println(jobs.getRecord(0).getArray("steps").getRecord(1).getLong("duration"));
    System.out.println(jobs.getRecord(1));
    System.out.println(jobs.project("steps", "duration"));
  }
}
