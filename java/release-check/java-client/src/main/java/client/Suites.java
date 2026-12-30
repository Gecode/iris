package client;

import static client.Checks.equal;
import static client.Checks.error;
import static client.Checks.require;
import static client.Checks.thrown;

import client.views.Jobshop;
import dev.gecode.iris.Catalog;
import dev.gecode.iris.CatalogEntry;
import dev.gecode.iris.Data;
import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.InstanceKey;
import dev.gecode.iris.Instances;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.ReadOptions;
import dev.gecode.iris.ResourceStopException;
import dev.gecode.iris.Schema;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Span;
import dev.gecode.iris.Spec;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/** Whole files: an instance by its key or its index, every instance, and the catalog. */
final class Suites {
  private final Checks files;
  private final Spec spec = SuiteHandles.spec;
  private final Path file;

  Suites(Checks files) {
    this.files = files;
    this.file = files.path("suite.txt");
  }

  void check() {
    selection();
    rejection();
    catalog();
    all();
    onlyInstance();
  }

  private void selection() {
    require(spec.keySchema() instanceof Schema.StringSchema, "a string key");
    Data byKey = spec.read(file, Selector.key("ft03"));
    Data byIndex = spec.read(file, Selector.index(2));
    equal("ft03", byKey.get(client.views.Suite.name), "the key of the instance");
    equal(3L, byKey.get(client.views.Suite.count), "the prefix that each instance repeats");
    equal(byKey.toJson(), byIndex.toJson(), "an instance by its key and by its index");
    SuiteData record = SuiteHandles.reader.read(file, Selector.key("ft03"));
    equal(
        new SuiteData(
            3, "ft03", 1, List.of(new SuiteData.Jobs(1, List.of(new SuiteData.JobsSteps(0, 7))))),
        record,
        "the record of an instance");
    equal(record, SuiteHandles.reader.read(file, Selector.index(2)), "the record by its index");

    // A key is never a position, and an int is no key of a string path.
    error(ErrorCode.E_CALL_SELECTION, () -> spec.read(file, Selector.key("2")));
    error(ErrorCode.E_CALL_SELECTOR, () -> spec.read(file, Selector.key(2)));
    error(ErrorCode.E_CALL_SELECTION, () -> spec.read(file, Selector.index(3)));
    error(ErrorCode.E_CALL_SELECTION, () -> spec.read(file));
  }

  /** The rejected instance fails with its index, its path and both of its places. */
  private void rejection() {
    IrisException rejected =
        error(ErrorCode.E_CHECK_FAILED, () -> spec.read(file, Selector.key("ft02")));
    located(rejected.error());
    error(ErrorCode.E_CHECK_FAILED, () -> spec.readAll(file));
    error(ErrorCode.E_CHECK_FAILED, () -> SuiteHandles.reader.readAll(file));
  }

  private void located(IrisError error) {
    equal(1L, error.instance(), "the index of the instance");
    equal("jobs[0].steps[1].machine", JobShops.path(new IrisException(error)), "its path");
    equal(new Span(file.toString(), 34, 35, 6, 7), error.inputSpan(), "its place in the input");
    Span check = Objects.requireNonNull(error.specSpan());
    equal("specs/suite.iris", check.origin(), "the reader spec of the check");
    equal(11L, check.line(), "its line in the reader spec");
  }

  private void catalog() {
    Catalog catalog = spec.catalog(file);
    List<InstanceKey> keys = new ArrayList<>();
    for (CatalogEntry entry : catalog) {
      keys.add(Objects.requireNonNull(entry.key()));
    }
    equal(
        List.of(
            new InstanceKey.StringKey("ft01"),
            new InstanceKey.StringKey("ft02"),
            new InstanceKey.StringKey("ft03")),
        keys,
        "the keys of the catalog");
    equal(null, catalog.get(0).rejection(), "a valid instance");
    equal(1L, catalog.get(1).index(), "the index of an entry");
    IrisError rejection = Objects.requireNonNull(catalog.get(1).rejection());
    equal(ErrorCode.E_CHECK_FAILED, rejection.code(), "the code of the rejection");
    located(rejection);
    equal(null, rejection.callSite(), "the call site of a spec that no builder made");
    require(
        catalog
            .toJson()
            .startsWith(
                """
                {"iris":"1.0","catalog":[{"index":0,"key":{"type":"string","value":"ft01"},\
                "rejection":null},\
                """),
        "the catalog document");
    thrown(ResourceStopException.class, () -> spec.catalog(file, ReadOptions.of().withMaxWork(1)));
  }

  private void all() {
    String valid = files.text("suite.txt").replace("2 0 2 0 3", "2 0 2 1 3");
    Instances instances = spec.readAll(valid, "valid.txt");
    equal(3, instances.size(), "every instance");
    List<String> names = new ArrayList<>();
    for (Data instance : instances) {
      names.add(instance.get(SuiteHandles.name));
    }
    equal(List.of("ft01", "ft02", "ft03"), names, "the names of the instances");
    List<SuiteData> records = SuiteHandles.reader.readAll(valid, "valid.txt");
    equal(names, records.stream().map(SuiteData::name).toList(), "the names of the records");
    equal(SuiteHandles.reader.of(instances.get(1)), records.get(1), "a record of an instance");
    require(instances.toJson().startsWith("{\"iris\":\"1.0\",\"schema\":"), "the document");
  }

  /** A file whose spec has no {@code instances} is one instance, at index 0. */
  private void onlyInstance() {
    Path jobs = files.path("jobs.txt");
    Instances instances = ShopHandles.spec.readAll(jobs);
    equal(1, instances.size(), "the only instance");
    equal(new long[] {2, 0, 1}, instances.get(0).get(Jobshop.jobsM), "its sizes");
    equal(
        instances.get(0).toJson(),
        ShopHandles.spec.read(jobs, Selector.index(0)).toJson(),
        "the only instance by its index");
    equal(null, ShopHandles.spec.keySchema(), "a spec without a key");
    error(ErrorCode.E_CALL_SELECTOR, () -> ShopHandles.spec.read(jobs, Selector.key("ft01")));
  }
}
