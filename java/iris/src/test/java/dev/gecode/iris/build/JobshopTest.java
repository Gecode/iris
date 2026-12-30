package dev.gecode.iris.build;

import static dev.gecode.iris.build.Iris.*;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import dev.gecode.iris.Data;
import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.FieldPath;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import java.lang.invoke.MethodHandles;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/** The running example of {@code docs/builders.md}. */
class JobshopTest {
  static final StringField<@Nullable String> name = optional(stringField("name"));
  static final IntField<Long> nJobs = intField("n_jobs");
  static final IntField<Long> nMachines = intField("n_machines");
  static final RecordField<List<Value.RecordValue>> jobs = record1("jobs");
  static final RecordField<List<List<Value.RecordValue>>> steps = record2("jobs.steps");
  static final IntField<List<long[]>> machine = int2("jobs.steps.machine");
  static final IntField<List<long[]>> duration = int2("jobs.steps.duration");

  static final Builder builder = builder(JobshopTest::jobshop);

  private static void jobshop() {
    comment("#", "+++");
    ignoreBlankLines();
    instances(
        key(name),
        () -> {
          sections(
              until("{} {}", capture(nJobs, atLeast(1)), capture(nMachines, atLeast(1))),
              skipOther(),
              () -> arm(name, "instance", optional(), word()));
          read(jobs, array(nJobs, line(block(JobshopTest::job))));
        });
  }

  private static void job() {
    read(
        steps,
        array(
            nMachines,
            block(() -> {
              read(machine, atLeast(0).below(nMachines));
              read(duration, atLeast(0));
            })));
    check(distinct(machine), "a job uses a machine twice");
  }

  private static Path format() {
    return Path.of(System.getProperty("iris.repository"), "formats", "jobshop");
  }

  private static Path input(String test) {
    return format().resolve("cases").resolve(test).resolve("input.txt");
  }

  @Test
  void theBuilderPrintsTheFormatsReaderSpec() throws Exception {
    assertEquals(Files.readString(format().resolve("jobshop.iris")), builder.source());
  }

  @Test
  void theHandlesReadTheFormatsCases() {
    Spec spec = builder.build();
    Data unnamed = spec.read(input("jsplib"));
    assertNull(unnamed.get(name));
    assertEquals(3L, unnamed.get(nJobs));
    assertEquals(3L, unnamed.get(nMachines));
    assertArrayEquals(new long[] {0, 2, 1}, unnamed.get(machine).get(0));
    assertArrayEquals(new long[] {4, 3, 2}, unnamed.get(duration).get(2));
    assertEquals(2, unnamed.get(steps).get(0).get(1).getLong("machine"));
    Data chosen = spec.read(input("or-library"), Selector.key("handmade-or"));
    assertEquals("handmade-or", chosen.get(name));
    assertEquals(3, chosen.get(jobs).size());
  }

  @Test
  void aFailedCheckNamesItsCall() {
    Spec spec = builder.build();
    var error =
        assertThrows(
            IrisException.class,
            () -> spec.read(input("duplicate-machine"), Selector.key("handmade-invalid")));
    assertEquals(ErrorCode.E_CHECK_FAILED, error.error().code());
    assertEquals("job", error.callSite().orElseThrow().getMethodName());
  }

  record Step(long machine, long duration) {}

  record Job(List<Step> steps) {}

  record Shop(@Nullable String name, @FieldPath("n_jobs") long nJobs, List<Job> jobs) {}

  @Test
  void aReaderMakesRecords() {
    Shop shop = builder.build().reader(Shop.class, MethodHandles.lookup()).read(input("jsplib"));
    assertNull(shop.name());
    assertEquals(shop.nJobs(), shop.jobs().size());
    assertEquals(new Step(2, 2), shop.jobs().get(0).steps().get(1));
  }
}
