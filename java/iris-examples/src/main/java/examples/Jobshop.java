package examples;

import dev.gecode.iris.Data;
import dev.gecode.iris.Selector;
import dev.gecode.iris.processor.IrisSpec;
import java.nio.file.Path;
import java.util.Arrays;

/** The job shop reader spec, whose handles and record iris-processor writes when this compiles. */
@IrisSpec("formats/jobshop/jobshop.iris")
public final class Jobshop {
  private Jobshop() {}

  public static void main(String[] args) {
    Path orLibrary = Path.of("formats/jobshop/cases/or-library/input.txt");
    Data data = JobshopHandles.spec.read(orLibrary, Selector.key("handmade-or"));
    long[] machines = data.get(JobshopHandles.jobsStepsMachine).get(0);
    System.out.printf(
        "%s: %d jobs, the first on machines %s%n",
        data.get(JobshopHandles.name), data.get(JobshopHandles.nJobs), Arrays.toString(machines));

    // The record's lists keep each machine with its duration.
    JobshopData shop =
        JobshopHandles.reader.read(Path.of("formats/jobshop/cases/jsplib/input.txt"));
    System.out.printf("%d jobs on %d machines, the first:%n", shop.nJobs(), shop.nMachines());
    for (var step : shop.jobs().get(0).steps()) {
      System.out.printf("  machine %d for %d%n", step.machine(), step.duration());
    }
  }
}
