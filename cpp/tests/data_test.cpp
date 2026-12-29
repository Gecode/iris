// Tests of the public API for data: values, schemas and projections of the
// opening job shop, strings and discarded reads, matrices, floats and
// decimals, absent values, bigints and variants of WCNF and Taillard
// headers, the misuse that AccessError reports, the canonical JSON of
// data, instances, catalogs and errors, and dzn.

#include <iris/iris.hpp>

#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iterator>
#include <optional>
#include <source_location>
#include <span>
#include <sstream>
#include <string>
#include <string_view>
#include <thread>
#include <vector>

namespace {

int failures = 0;

void check(bool condition, std::string_view what,
           std::source_location where = std::source_location::current()) {
  if (condition)
    return;
  failures++;
  std::cerr << where.file_name() << ':' << where.line()
            << ": check failed: " << what << '\n';
}

/// Whether `call` throws AccessError
template <class Call> bool misuse(Call call) {
  try {
    call();
  } catch (const iris::AccessError &) {
    return true;
  }
  return false;
}

/// The opening job shop reader of spec/1.0/README.md
constexpr std::string_view opening = R"(n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
)";

/// Its input: a job of two steps and a job of none
constexpr std::string_view jobs_input = "2\n2 0 4 1 3\n0\n";

iris::Data read_jobs() {
  return iris::Spec::parse(opening, "opening.iris").read_text(jobs_input);
}

template <class Range>
std::vector<std::int64_t> to_vector(const Range &values) {
  return {std::begin(values), std::end(values)};
}

void reads_records_and_arrays() {
  const iris::Data data = read_jobs();
  const iris::Value root = data.root();
  check(root.kind() == iris::Kind::Record && root.size() == 2, "root record");
  check(data["n"].integer() == 2, "count");
  const iris::Value jobs = data["jobs"];
  check(jobs.kind() == iris::Kind::Array && jobs.size() == 2, "jobs");
  std::vector<std::int64_t> durations;
  for (const iris::Value job : jobs)
    for (const iris::Value step : job["steps"])
      durations.push_back(step.field("duration").integer());
  check(durations == std::vector<std::int64_t>{4, 3}, "nested iteration");
  check(jobs[1]["m"].integer() == 0 && jobs[1]["steps"].size() == 0,
        "empty job");
  check(jobs[1]["steps"].begin() == jobs[1]["steps"].end(),
        "empty steps iterate nothing");
  std::vector<std::string_view> names;
  for (const iris::FieldValue field : jobs[0].fields())
    names.push_back(field.name);
  check(names == std::vector<std::string_view>{"m", "steps"},
        "fields in declaration order");
  check(jobs[0].fields()[1].value.size() == 2, "field value");
}

void describes_the_schema() {
  const iris::Data data = read_jobs();
  const iris::Schema schema = data.schema();
  check(schema.kind() == iris::Kind::Record && schema.size() == 2 &&
            schema.name(0) == "n" && schema.name(1) == "jobs",
        "root schema");
  const iris::Schema step =
      schema.field("jobs").element().field("steps").element();
  check(step.size() == 2 && step.name(0) == "machine" &&
            step.field(1).kind() == iris::Kind::Int,
        "step schema");
  check(data["jobs"][0].schema().name(1) == "steps", "schema of a value");
  check(iris::kind_name(iris::Kind::Array) == "array", "kind names");
}

void projects_columns() {
  const iris::Data data = read_jobs();
  const iris::Projection machines = data.project("jobs.m");
  check(machines.rank() == 1 && machines.kind() == iris::Kind::Int,
        "rank of one level");
  check(to_vector(machines.ints()) == std::vector<std::int64_t>{2, 0},
        "jobs.m");
  check(machines[1].integer() == 0, "an element of a projection");

  const iris::Projection durations = data.project("jobs.steps.duration");
  check(durations.rank() == 2 && durations.size() == 2, "rank of two levels");
  const iris::IntRows rows = durations.int_rows();
  check(rows.size() == 2 &&
            to_vector(rows[0]) == std::vector<std::int64_t>{4, 3} &&
            rows[1].empty(),
        "rows [[4, 3], []]");
  check(to_vector(durations.row(0).ints()) == std::vector<std::int64_t>{4, 3},
        "a row of a projection");
  check(durations.row(1).ints().empty(), "an empty row");
  std::size_t counted = 0;
  for (const std::span<const std::int64_t> row : rows)
    counted += row.size();
  check(counted == 2, "iterate rows");

  // A projection from a value starts at that value
  const iris::Projection first = data["jobs"][0].project("steps.machine");
  check(first.rank() == 1 &&
            to_vector(first.ints()) == std::vector<std::int64_t>{0, 1},
        "projection of one job");
  // A projection goes on through the arrays of its last field
  const iris::Projection records = data.project("jobs.steps");
  check(records.kind() == iris::Kind::Record && records.rank() == 2 &&
            records.row(0).size() == 2 &&
            records.row(0)[1]["duration"].integer() == 3,
        "projection through trailing arrays");
  const iris::Data arrays =
      iris::Spec::parse("xs: [3] int\nrows: [2] [2] int\n")
          .read_text("1 2 3 4 5 6 7");
  check(to_vector(arrays.project("xs").ints()) ==
            std::vector<std::int64_t>{1, 2, 3},
        "the integers of an array field");
  const iris::IntRows array_rows = arrays.project("rows").int_rows();
  check(array_rows.size() == 2 &&
            to_vector(array_rows[1]) == std::vector<std::int64_t>{6, 7},
        "the rows of an array of arrays");
}

void reports_misuse() {
  const iris::Data data = read_jobs();
  check(misuse([&] { static_cast<void>(data["n"]["x"]); }), "field of an int");
  check(misuse([&] { static_cast<void>(data["missing"]); }), "unknown field");
  check(misuse([&] { static_cast<void>(data["jobs"][2]); }),
        "index out of range");
  check(misuse([&] { static_cast<void>(data["jobs"].integer()); }),
        "integer of an array");
  check(misuse([&] { static_cast<void>(data["n"].size()); }), "size of an int");
  check(misuse([&] { static_cast<void>(iris::Value().kind()); }),
        "an empty view");
  check(misuse([&] { static_cast<void>(data.project("")); }), "empty path");
  check(misuse([&] { static_cast<void>(data.project("jobs.x")); }),
        "unknown field in a path");
  check(misuse([&] { static_cast<void>(data.project("n.x")); }),
        "a path through an int");
  const iris::Projection durations = data.project("jobs.steps.duration");
  check(misuse([&] { static_cast<void>(durations.ints()); }),
        "ints of rank two");
  check(misuse([&] { static_cast<void>(durations[0]); }), "values of rank two");
  check(misuse([&] { static_cast<void>(data.project("jobs.m").row(0)); }),
        "rows of rank one");
  check(misuse([&] { static_cast<void>(durations.row(2)); }),
        "row out of range");
  check(misuse([&] { static_cast<void>(data.schema().element()); }),
        "element of a record schema");
}

/// A reader of strings, with a discarded read and a discarded capture
constexpr std::string_view labels = R"(_: int
name: word
line "title {_:int} {title:rest}"
length = size(name)
)";

void reads_strings_and_discards() {
  const iris::Data data = iris::Spec::parse(labels, "labels.iris")
                              .read_text("7 \xc3\xa9\ntitle 3  a b \n");
  const iris::Value name = data["name"];
  check(name.kind() == iris::Kind::String && name.text() == "\xc3\xa9",
        "a word");
  check(data["title"].text() == "a b",
        "the rest of a line without its outer blanks");
  check(data["length"].integer() == 1, "size counts Unicode scalar values");
  const iris::Schema schema = data.schema();
  check(schema.size() == 3 && schema.name(0) == "name" &&
            schema.name(1) == "title" && schema.name(2) == "length",
        "discarded reads have no field");
  check(schema.field("name").kind() == iris::Kind::String, "string schema");
  check(iris::kind_name(iris::Kind::String) == "string", "string kind name");
  check(misuse([&] { static_cast<void>(name.integer()); }),
        "integer of a string");
  check(misuse([&] { static_cast<void>(name.size()); }), "size of a string");
  check(misuse([&] { static_cast<void>(data["length"].text()); }),
        "text of an int");
  check(data.canonical_json() ==
            R"({"iris":"1.0","schema":{"record":[["name","string"],)"
            R"(["title","string"],["length","int"]]},"data":{"name":")"
            "\xc3\xa9"
            R"(","title":"a b","length":1}})",
        "the JSON of strings");
}

/// A matrix without rows, which keeps its columns, and a matrix whose rows
/// start on fresh lines
constexpr std::string_view matrices = R"(n: int
cost: matrix[n, 3] int
pairs: matrix[2, 2] int wrapped
)";

void reads_matrices() {
  const iris::Data data =
      iris::Spec::parse(matrices, "matrices.iris").read_text("0\n1\n2\n3 4\n");
  const iris::Value cost = data["cost"];
  check(cost.kind() == iris::Kind::Matrix, "a matrix");
  const iris::IntMatrix empty = cost.int_matrix();
  check(empty.rows() == 0 && empty.columns() == 3 && empty.cells().empty() &&
            empty.begin() == empty.end(),
        "a matrix without rows keeps its columns");
  const iris::IntMatrix pairs = data["pairs"].int_matrix();
  check(pairs.rows() == 2 && pairs.columns() == 2 &&
            to_vector(pairs.cells()) == std::vector<std::int64_t>{1, 2, 3, 4},
        "cells in row order");
  check(to_vector(pairs[1]) == std::vector<std::int64_t>{3, 4}, "a row");
  std::vector<std::int64_t> firsts;
  for (const std::span<const std::int64_t> row : pairs)
    firsts.push_back(row.front());
  check(firsts == std::vector<std::int64_t>{1, 3}, "iterate rows");
  const iris::Schema schema = data.schema().field("pairs");
  check(schema.kind() == iris::Kind::Matrix &&
            schema.element().kind() == iris::Kind::Int,
        "the schema of the cells");
  check(iris::kind_name(iris::Kind::Matrix) == "matrix", "matrix kind name");
  check(misuse([&] { static_cast<void>(pairs[2]); }), "row out of range");
  check(misuse([&] { static_cast<void>(cost.size()); }), "size of a matrix");
  check(misuse([&] { static_cast<void>(cost[0]); }), "element of a matrix");
  check(misuse([&] { static_cast<void>(data["n"].int_matrix()); }),
        "matrix of an int");
  check(data.canonical_json() ==
            R"({"iris":"1.0","schema":{"record":[["n","int"],)"
            R"(["cost",{"matrix":"int"}],["pairs",{"matrix":"int"}]]},)"
            R"("data":{"n":0,"cost":{"shape":[0,3],"rows":[]},)"
            R"("pairs":{"shape":[2,2],"rows":[[1,2],[3,4]]}}})",
        "the JSON of matrices");
}

/// Floats, exact decimals and a packed matrix of floats
constexpr std::string_view numbers = R"(x: float
tenths: [2] decimal places 1
total = sum(tenths)
points: [2] line { at: float, n: int }
type P = layouts { "L" => lower diagonal by rows }
packing: P
weights: matrix[2, 2] float layout packing
)";

void reads_floats_and_decimals() {
  const iris::Data data = iris::Spec::parse(numbers, "numbers.iris")
                              .read_text("-0.5 1.5 0.3\n2 1\n3.5 4\nL 1 2 3\n");
  check(data["x"].kind() == iris::Kind::Float && data["x"].number() == -0.5,
        "a float");
  check(iris::kind_name(iris::Kind::Float) == "float", "float kind name");
  const iris::Schema schema = data.schema();
  check(schema.field("tenths").element().kind() == iris::Kind::Int &&
            schema.field("tenths").element().places() == 1,
        "a decimal is an int with places");
  check(!schema.field("x").places() && !schema.field("total").places(),
        "a float and a computed sum have no places");
  check(data["tenths"][0].integer() == 15 && data["tenths"][1].integer() == 3,
        "the scaled integers of decimals");
  check(data["total"].integer() == 18, "the sum of decimals");
  const std::span<const double> points = data.project("points.at").floats();
  check(points.size() == 2 && points[0] == 2.0 && points[1] == 3.5,
        "a projection of floats");
  check(misuse([&] { static_cast<void>(data.project("points.at").ints()); }),
        "ints of floats");
  check(misuse([&] { static_cast<void>(data.project("points.n").floats()); }),
        "floats of ints");
  check(misuse([&] { static_cast<void>(data["x"].integer()); }),
        "integer of a float");
  check(misuse([&] { static_cast<void>(data["total"].number()); }),
        "number of an int");
  const iris::FloatMatrix weights = data["weights"].float_matrix();
  check(
      weights.rows() == 2 && weights.columns() == 2 &&
          std::vector<double>(weights.cells().begin(), weights.cells().end()) ==
              std::vector<double>{1.0, 2.0, 2.0, 3.0},
      "a packed matrix mirrored into row order");
  check(weights[1][0] == 2.0, "a row of floats");
  check(misuse([&] { static_cast<void>(weights[2]); }),
        "float row out of range");
  check(misuse([&] { static_cast<void>(data["weights"].int_matrix()); }),
        "an int matrix of floats");
  check(data.schema().field("weights").element().kind() == iris::Kind::Float,
        "the schema of float cells");
  check(iris::Spec::parse("x: float\nd: decimal places 2\n")
                .read_text("2 -0.05")
                .canonical_json() ==
            R"({"iris":"1.0","schema":{"record":[["x","float"],)"
            R"(["d",{"type":"int","places":2}]]},"data":{"x":2.0,"d":-5}})",
        "the JSON of a float and a decimal");
}

/// A reader whose optional arms and keyed rows leave values absent
constexpr std::string_view sparse = R"(sections until "END" {
  optional title: "t" rest
  optional values: after "v" line [] int
  optional grid: after "g" matrix[1, 2] int
  optional point: "p" { x: int, y: int }
  weights: "w" keyed 1..2 of int
}
pts: [2] {
  sections until "END" { optional p: "p" { x: int } }
}
)";

void reads_absent_values() {
  const iris::Data data = iris::Spec::parse(sparse, "sparse.iris")
                              .read_text("w 1 5\nEND\np 3\nEND\nEND\n");
  // An absent value keeps its kind and schema, but has no payload
  const iris::Value title = data["title"];
  check(title.schema().optional() && (title.kind() == iris::Kind::String),
        "optional schema of an absent string");
  check(!title.present(), "absent string");
  check(misuse([&] { static_cast<void>(title.text()); }), "text of absent");
  const iris::Value values = data["values"];
  check(misuse([&] { static_cast<void>(values.size()); }), "size of absent");
  check(misuse([&] { static_cast<void>(values[0]); }), "element of absent");
  check(misuse([&] { static_cast<void>(values.begin()); }),
        "iteration of absent");
  check(misuse([&] { static_cast<void>(data["grid"].int_matrix()); }),
        "matrix of absent");
  const iris::Value point = data["point"];
  check(misuse([&] { static_cast<void>(point["x"]); }), "field of absent");
  check(misuse([&] { static_cast<void>(point.fields()); }), "fields of absent");
  check(misuse([&] { static_cast<void>(point.project("x")); }),
        "projection of absent");
  const iris::Value weights = data["weights"];
  check(!weights.schema().optional() && weights.schema().element().optional(),
        "optional elements");
  check(weights[0].present() && (weights[0].integer() == 5), "present weight");
  check(misuse([&] { static_cast<void>(weights[1].integer()); }),
        "integer of absent");
  // A field of an absent record is absent too
  const iris::Projection xs = data.project("pts.p.x");
  check(xs.optional(), "optional projection");
  check(misuse([&] { static_cast<void>(xs.ints()); }),
        "integers of an optional projection");
  check(data.project("pts.p").optional(),
        "a projection ending at an optional schema");
  check(xs[0].present() && (xs[0].integer() == 3) && !xs[1].present(),
        "values of an optional projection");
  check(!data.project("pts").optional(), "projection without optional");
  check(
      data.canonical_json() ==
          R"({"iris":"1.0","schema":{"record":[["title",{"optional":"string"}],)"
          R"(["values",{"optional":{"array":"int"}}],)"
          R"(["grid",{"optional":{"matrix":"int"}}],)"
          R"(["point",{"optional":{"record":[["x","int"],["y","int"]]}}],)"
          R"(["weights",{"array":{"optional":"int"}}],)"
          R"(["pts",{"array":{"record":[["p",{"optional":{"record":[["x","int"]]}}]]}}]]},)"
          R"("data":{"weights":[5,null],"pts":[{"p":{"x":3}},{}]}})",
      "JSON of absent values");
}

/// Whether checking `check` after an optional arm of rows leaves the arm
/// optional
bool leaves_rows_optional(std::string_view check) {
  const std::string text = "sections until eof {\n"
                           "  optional rows: after \"R\" [] line { x: int }\n"
                           "}\n" +
                           std::string(check) + " \"r\"\n";
  const iris::Data data = iris::Spec::parse(text).read_text("R\n1\n2\n");
  return data.schema().field("rows").optional();
}

void keeps_optional_through_projections() {
  // A check establishes the presence of fixed field paths only: a
  // projection through an array is none
  check(leaves_rows_optional("check present(rows.x)"),
        "presence of a projection");
  check(leaves_rows_optional("check all(v in rows.x: v > 0)"),
        "a quantifier over a projection");
  check(!leaves_rows_optional("check present(rows)"), "presence of the arm");
}

void outlives_the_spec_and_later_reads() {
  std::optional<iris::Data> kept;
  {
    const iris::Spec spec = iris::Spec::parse(opening, "opening.iris");
    kept = spec.read_text(jobs_input);
    const iris::Data later = spec.read_text("1\n1 0 9\n");
    check(later["jobs"][0]["steps"][0]["duration"].integer() == 9,
          "a later read");
  }
  check(kept->schema().field("jobs").kind() == iris::Kind::Array,
        "the schema outlives the spec");
  const iris::Projection durations = kept->project("jobs.steps.duration");
  // Copies share the data, and a view stays valid while one copy lives
  const iris::Data copy = *kept;
  kept.reset();
  check(copy["jobs"][0]["steps"][1]["duration"].integer() == 3,
        "a copy reads the same values");
  check(to_vector(copy.project("jobs.m").ints()) ==
            std::vector<std::int64_t>{2, 0},
        "a projection of a copy");
  check(durations.int_rows()[0].size() == 2,
        "a projection stays valid while a copy lives");
}

/// The contents of `path` below the repository
std::string repository_file(const std::filesystem::path &path) {
  std::ifstream file(std::filesystem::path(IRIS_REPOSITORY) / path,
                     std::ios::binary);
  std::ostringstream text;
  text << file.rdbuf();
  return text.str();
}

/// The document in the file `path` below the repository, without the
/// newline that ends the file
std::string expected_document(const std::filesystem::path &path) {
  std::string text = repository_file(path);
  if (text.ends_with('\n'))
    text.pop_back();
  return text;
}

void encodes_json() {
  const std::filesystem::path opening_case =
      "conformance/cases/1.0/spec-examples/README--opening-jobshop";
  const iris::Spec spec = iris::Spec::load(
      std::filesystem::path(IRIS_REPOSITORY) / opening_case / "spec.iris");
  const iris::Data data = spec.read(std::filesystem::path(IRIS_REPOSITORY) /
                                    opening_case / "input.bin");
  check(data.canonical_json() ==
            std::string_view(expected_document(opening_case / "expected.json")),
        "the canonical JSON is the case's");
}

void encodes_instances_and_catalogs() {
  const std::filesystem::path all_case =
      "conformance/cases/1.0/spec-examples/cases--all-shared-fields";
  const iris::Spec spec = iris::Spec::load(
      std::filesystem::path(IRIS_REPOSITORY) / all_case / "spec.iris");
  check(spec.read_all(std::filesystem::path(IRIS_REPOSITORY) / all_case /
                      "input.bin")
                .canonical_json() ==
            std::string_view(expected_document(all_case / "expected.json")),
        "the canonical JSON of instances is the case's");
  check(iris::Spec::parse("instances { x: int }\n")
                .read_all_text("")
                .canonical_json() ==
            R"({"iris":"1.0","schema":{"array":{"record":[["x","int"]]}},)"
            R"("data":[]})",
        "no instances keep their schema");
  const iris::Spec keyed =
      iris::Spec::parse("instances key k {\n  k: word\n  v: int\n"
                        "  check v > 0 \"positive\"\n}\n",
                        "keyed.iris");
  constexpr std::string_view rejection =
      "{\"iris\":\"1.0\",\"code\":\"E-CHECK-FAILED\",\"class\":\"check\","
      "\"message\":\"positive\",\"spec_span\":{\"origin\":\"keyed.iris\","
      "\"start\":39,\"end\":44,\"line\":4,\"column\":3},\"input_span\":{"
      "\"origin\":\"in\",\"start\":6,\"end\":7,\"line\":2,\"column\":3},"
      "\"path\":[\"v\"],\"instance\":1,\"context\":[]}";
  const iris::Catalog catalog = keyed.catalog_text("a 1\nb 0\n", "in");
  check(catalog.canonical_json() ==
            std::string_view(
                "{\"iris\":\"1.0\",\"catalog\":[{\"index\":0,\"key\":{\"type\":"
                "\"string\",\"value\":\"a\"},\"rejection\":null},{\"index\":1,"
                "\"key\":{\"type\":\"string\",\"value\":\"b\"},\"rejection\":" +
                std::string(rejection) + "}]}"),
        "the canonical JSON of a catalog, with a rejection");
  const std::optional<iris::Error> &rejected = catalog[1].rejection();
  check(rejected && (rejected->canonical_json() == rejection),
        "the rejection is an error document");
  const iris::Spec ints = iris::Spec::parse("instances key k { k: int }\n");
  check(ints.catalog_text("-4").canonical_json() ==
            R"({"iris":"1.0","catalog":[{"index":0,"key":{"type":)"
            R"("int","value":-4},"rejection":null}]})",
        "the canonical JSON of an int key");
  check(iris::Spec::parse("x: int\n").catalog_text("1").canonical_json() ==
            R"({"iris":"1.0","catalog":[{"index":0,"rejection":null}]})",
        "the canonical JSON of a file without instances");
}

void encodes_errors() {
  const auto read =
      iris::Spec::parse("x: int, check x > 0 \"positive\"", "s.iris")
          .try_read_text("0", "in");
  check(!read && read.error().canonical_json() ==
                     R"({"iris":"1.0","code":"E-CHECK-FAILED","class":"check",)"
                     R"("message":"positive","spec_span":{"origin":"s.iris",)"
                     R"("start":8,"end":13,"line":1,"column":9},"input_span":)"
                     R"({"origin":"in","start":0,"end":1,"line":1,"column":1},)"
                     R"("path":["x"],"instance":null,"context":[]})",
        "the canonical JSON of a failed check");
  // A host error with bytes that are not UTF-8 in its origin, message and
  // path, a witness and no instance
  const iris::Error error(
      iris::ErrorCode::InputToken, "bad \xff \"quote\"\n",
      {.input_span = iris::Span{.origin = "in\xc3",
                                .start = 1,
                                .end = 2,
                                .line = 1,
                                .column = 2},
       .path = iris::Path{"a\xfe", std::size_t{3}},
       .context = {iris::Witness{.path = iris::Path{"w"},
                                 .input_span = std::nullopt}},
       .call_site = std::source_location::current()});
  check(error.canonical_json() ==
            R"({"iris":"1.0","code":"E-INPUT-TOKEN","class":"input",)"
            "\"message\":\"bad \xef\xbf\xbd \\\"quote\\\"\\u000a\","
            R"("spec_span":null,"input_span":{"origin":"in)"
            "\xef\xbf\xbd"
            R"(","start":1,"end":2,"line":1,"column":2},"path":["a)"
            "\xef\xbf\xbd"
            R"(",3],"instance":null,"context":[{"path":["w"],)"
            R"("input_span":null}]})",
        "an error document repairs UTF-8 and leaves out the call site");
}

/// The WCNF reader of spec/1.0/formats.md, with `total` added to its
/// legacy arm
std::string wcnf_with_total() {
  std::string text = repository_file(
      "conformance/cases/1.0/spec-examples/formats--format-wcnf/spec.iris");
  const std::string_view after = "\"total weight too large\"\n";
  text.insert(text.find(after) + after.size(),
              "    total = sum(clauses.weight)\n");
  return text;
}

void reads_bigints_and_variants() {
  // Soft weights below 2^63 sum to 2^64 - 2, beyond any int
  const iris::Data legacy =
      iris::Spec::parse(wcnf_with_total(), "wcnf.iris")
          .read_text(repository_file("formats/wcnf/cases/top-beyond-64-bits/"
                                     "input.txt"));
  const iris::Value formula = legacy["formula"];
  check(formula.kind() == iris::Kind::Variant && formula.tag() == "legacy",
        "the tag of the selected arm");
  check(formula["top"].bigint() == "18446744073709551615", "a bigint read");
  check(formula["total"].bigint() == "18446744073709551614",
        "an exact bigint sum");
  check(!formula["clauses"][0]["hard"].boolean(), "a computed boolean");
  check(formula.size() == 5 && formula.fields()[4].name == "total" &&
            formula.arm().kind() == iris::Kind::Record,
        "the fields of the arm");
  check(misuse([&] { static_cast<void>(formula.integer()); }) &&
            misuse([&] { static_cast<void>(formula["top"].integer()); }) &&
            misuse([&] { static_cast<void>(formula["n"].bigint()); }) &&
            misuse([&] { static_cast<void>(formula["n"].boolean()); }) &&
            misuse([&] { static_cast<void>(formula["n"].tag()); }),
        "an access that does not fit the kind");

  const iris::Spec choices = iris::Spec::parse(
      "items: [] line { v: choice { \"{n:int}\" => a {}, otherwise => b { w: "
      "word } } }\n");
  const iris::Data data = choices.read_text("1\nz\n");
  const iris::Value first = data["items"][0]["v"];
  check(first.tag() == "a" && first["n"].integer() == 1, "a token arm");
  check(data["items"][1]["v"]["w"].text() == "z", "the fallback arm");
  bool unselected = false;
  try {
    static_cast<void>(first["w"]);
  } catch (const iris::AccessError &error) {
    unselected = std::string_view(error.what())
                     .contains("belongs to an arm that is not selected");
  }
  check(unselected, "a field of another arm");
  check(misuse([&] { static_cast<void>(first["x"]); }), "no arm has the field");
  check(misuse([&] { static_cast<void>(data.project("items.v.n")); }),
        "a projection through a variant of several arms");
  const iris::Schema variant =
      data.schema().field("items").element().field("v");
  check(variant.kind() == iris::Kind::Variant && variant.arms() == 2 &&
            variant.tag(1) == "b" &&
            variant.arm("a").field("n").kind() == iris::Kind::Int &&
            variant.arm(1).name(0) == "w",
        "the arms of a variant schema");
  check(misuse([&] { static_cast<void>(variant.arm("c")); }) &&
            misuse([&] { static_cast<void>(variant.tag(2)); }),
        "an arm that the variant does not show");

  // A check that establishes the tag shows that arm alone, which a
  // projection then passes through
  const iris::Data narrowed =
      iris::Spec::parse("items: [] line { v: choice { \"{n:int}\" => a {}, "
                        "otherwise => b { w: word } } }\n"
                        "check all(i in items: i.v is a) \"a\"\n")
          .read_text("1\n2\n");
  const iris::Schema shown =
      narrowed.schema().field("items").element().field("v");
  check(shown.arms() == 1 && shown.tag(0) == "a" &&
            misuse([&] { static_cast<void>(shown.arm("b")); }),
        "the established arm alone");
  check(to_vector(narrowed.project("items.v.n").ints()) ==
            std::vector<std::int64_t>{1, 2},
        "a projection through the established arm");
}

void reads_bigint_matrices() {
  const iris::Data data = iris::Spec::parse("m: matrix[2, 2] bigint\n")
                              .read_text("1 -2\n30000000000000000000 0\n");
  const iris::BigIntMatrix matrix = data["m"].bigint_matrix();
  check(matrix.rows() == 2 && matrix.columns() == 2 &&
            matrix.cell(0, 1) == "-2" &&
            matrix.cell(1, 0) == "30000000000000000000",
        "the cells of a bigint matrix");
  check(misuse([&] { static_cast<void>(matrix.cell(2, 0)); }) &&
            misuse([&] { static_cast<void>(data["m"].int_matrix()); }),
        "a bigint matrix is no int matrix");
}

/// The Taillard choice of spec/1.0/formats.md, without `instances` and the
/// order check
constexpr std::string_view taillard_headers = R"(type Count = 1..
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
  }
}
check shop.lower <= shop.upper "bounds reversed"
)";

/// A flow-shop header of two jobs on three machines, then `rows`
std::string flow_shop(std::string_view rows) {
  return "number of jobs, number of machines, initial seed, upper bound and "
         "lower bound :\n"
         "          2           3        1234          20          15\n"
         "processing times :\n" +
         std::string(rows);
}

void reads_taillard_headers() {
  const iris::Spec spec = iris::Spec::parse(taillard_headers, "taillard.iris");
  const iris::Data job = spec.read_text(repository_file(
      "conformance/cases/1.0/spec-examples/formats--format-taillard/"
      "input.bin"));
  check(job["shop"].tag() == "job" &&
            job["shop"]["machine_seed"].integer() == 8765,
        "the job layout");
  check(job["shop"]["order"].int_matrix()[1][2] == 0,
        "an adjusted machine order");
  const iris::Data flow = spec.read_text(flow_shop(" 1 2\n 3 4\n 5 6\n"));
  const iris::IntMatrix durations =
      flow["shop"]["duration_by_machine"].int_matrix();
  check(flow["shop"].tag() == "flow" && durations.rows() == 3 &&
            durations.columns() == 2 && durations[2][1] == 6,
        "the flow layout, machines by jobs");
  const auto short_row = spec.try_read_text(flow_shop(" 1 2\n 3 4\n 5\n"));
  check(!short_row &&
            short_row.error().code() == iris::ErrorCode::InputMissing &&
            short_row.error().path() ==
                iris::Path{"shop", "duration_by_machine", std::size_t{2},
                           std::size_t{1}},
        "a short strict row");
  const auto extra = spec.try_read_text(flow_shop(" 1 2\n 3 4 9\n 5 6\n"));
  check(!extra && extra.error().code() == iris::ErrorCode::InputLineExtra &&
            extra.error().path() ==
                iris::Path{"shop", "duration_by_machine", std::size_t{1}},
        "an extra token in a strict row");
}

/// Whether the canonical JSON of the case `name` is its expected.json
bool encodes_case(std::string_view name) {
  const std::filesystem::path path =
      std::filesystem::path("conformance/cases/1.0/spec-examples") / name;
  const iris::Spec spec = iris::Spec::load(
      std::filesystem::path(IRIS_REPOSITORY) / path / "spec.iris");
  const iris::Data data =
      spec.read(std::filesystem::path(IRIS_REPOSITORY) / path / "input.bin");
  return data.canonical_json() ==
         std::string_view(expected_document(path / "expected.json"));
}

void encodes_variants_and_bigints() {
  check(encodes_case("formats--format-wcnf"), "the legacy WCNF form");
  check(encodes_case("cases--wcnf-optional-weights"),
        "the current WCNF form with optional weights");
  check(encodes_case("cases--empty-variant"), "the shape of an empty variant");
  check(encodes_case("cases--nested-variant"), "nested variants");
}

void reads_on_threads() {
  const iris::Spec spec = iris::Spec::parse(opening, "opening.iris");
  std::array<std::string, 4> results;
  {
    std::array<std::jthread, 4> threads;
    for (std::size_t i = 0; i < threads.size(); i++)
      threads.at(i) = std::jthread([&spec, &results, i] {
        for (int k = 0; k < 20; k++)
          results.at(i) =
              std::string(spec.read_text(jobs_input).canonical_json());
      });
  }
  for (const std::string &result : results)
    check(result == results[0] && !result.empty(), "same data on threads");
}

} // namespace

/// Return the error of exporting `data` as dzn, or an error that no check
/// expects
iris::Error export_error(const iris::Data &data) {
  const auto dzn = data.try_dzn();
  if (!dzn)
    return dzn.error();
  return {iris::ErrorCode::SourceSyntax, "no error"};
}

void spells_dzn() {
  // Scalars: a bigint as quoted digits, an escaped string, a lowercase
  // boolean, floats with a point before the exponent and a signed zero,
  // and a float matrix as array2d
  const iris::Data scalars =
      iris::Spec::parse("b: bigint\ns: word\nt = 1 < 2\nf: float\n"
                        "m: matrix[2,2] float\n")
          .read_text("-123456789012345678901234567890 a\\b\"c -0.0 "
                     "1e300 1e-5 2 0.1");
  check(scalars.dzn() == "b = \"-123456789012345678901234567890\";\n"
                         "s = \"a\\\\b\\\"c\";\n"
                         "t = true;\n"
                         "f = -0.0;\n"
                         "m = array2d(1..2, 1..2, [1.0e+300, 1.0e-05, 2.0, "
                         "0.1]);\n",
        "scalar spellings");

  // Nested arrays split into columns with offsets, and an empty middle
  // level keeps its offsets
  const iris::Data nested = iris::Spec::parse("xs: [2] { ys: line [] int }\n")
                                .read_text("1 5\n6 7 8");
  check(nested.dzn() == "xs_ys_offsets = [0, 2, 5];\n"
                        "xs_ys_values = [1, 5, 6, 7, 8];\n",
        "offsets and values");
  const iris::Data empty =
      iris::Spec::parse("n: int\nxs: [n] { ys: [1] { z: [1] int } }\n")
          .read_text("0");
  check(empty.dzn() == "n = 0;\nxs_ys_offsets = [0];\n"
                       "xs_ys_z_offsets = [0];\nxs_ys_z_values = [];\n",
        "offsets of empty levels");

  // A simple choice is a record of its tag and the union of its payload
  // fields, with <> for the fields its arm lacks
  const iris::Data choices =
      iris::Spec::parse("items: [2] choice {\n"
                        "  \"n\" => number { x: int }\n"
                        "  \"s\" => text { name: word, x: int }\n}\n")
          .read_text("n 3 s a 4");
  check(choices.dzn() == "items = [(tag: \"number\", x: 3, name: <>), "
                         "(tag: \"text\", x: 4, name: \"a\")];\n",
        "a simple choice");
}

void rejects_dzn_exports() {
  // An empty record has no dzn form, and the path names it by its fields
  const iris::Error schema =
      export_error(iris::Spec::parse("e: {}\n").read_text(""));
  check(schema.code() == iris::ErrorCode::ExportSchema &&
            schema.error_class() == iris::ErrorClass::Export &&
            schema.path() == iris::Path{"e"} && !schema.spec_span(),
        "an empty record");
  check(export_error(iris::Spec::parse("o: { p: [2] int }\n").read_text("5 6"))
                .path() == iris::Path{"o"},
        "an array in a record");
  // A MiniZinc keyword, a generated name that collides, and a payload
  // field named tag
  check(export_error(iris::Spec::parse("var: int\n").read_text("1")).code() ==
            iris::ErrorCode::ExportName,
        "a keyword");
  const iris::Error collision = export_error(
      iris::Spec::parse("xs: [1] { ys: [1] int }\nxs_ys_offsets: int\n")
          .read_text("1 2"));
  check(collision.code() == iris::ErrorCode::ExportName &&
            collision.path() == iris::Path{"xs_ys_offsets"},
        "a generated name that collides");
  check(export_error(
            iris::Spec::parse("items: [0] choice { \"a\" => a { tag: int } }\n")
                .read_text(""))
                .code() == iris::ErrorCode::ExportName,
        "a payload field named tag");
  // The first string with NUL in result order, not in the order of the text
  using namespace std::string_view_literals;
  const iris::Error nul =
      export_error(iris::Spec::parse("rows: [2] { a: word, b: word }\n")
                       .read_text("a b\0 c\0 d"sv));
  check(nul.code() == iris::ErrorCode::ExportValue &&
            nul.path() == iris::Path{"rows", std::size_t{0}, "b"},
        "a string that holds NUL");
  check(export_error(
            iris::Spec::parse("cs: [2] choice { \"s\" => some { w: word }, "
                              "\"n\" => none {} }\n")
                .read_text("n s \0"sv))
                .path() == iris::Path{"cs", std::size_t{1}, "w"},
        "NUL in a payload");
  bool thrown = false;
  try {
    static_cast<void>(iris::Spec::parse("e: {}\n").read_text("").dzn());
  } catch (const iris::Error &error) {
    thrown = error.code() == iris::ErrorCode::ExportSchema;
  }
  check(thrown, "dzn throws");
}

int main() {
  try {
    reads_records_and_arrays();
    describes_the_schema();
    projects_columns();
    reports_misuse();
    reads_strings_and_discards();
    reads_matrices();
    reads_floats_and_decimals();
    reads_absent_values();
    keeps_optional_through_projections();
    outlives_the_spec_and_later_reads();
    encodes_json();
    encodes_instances_and_catalogs();
    encodes_errors();
    reads_bigints_and_variants();
    reads_bigint_matrices();
    reads_taillard_headers();
    encodes_variants_and_bigints();
    reads_on_threads();
    spells_dzn();
    rejects_dzn_exports();
  } catch (const std::exception &error) {
    std::cerr << "unexpected exception: " << error.what() << '\n';
    return EXIT_FAILURE;
  }
  if (failures > 0) {
    std::cerr << failures << " checks failed\n";
    return EXIT_FAILURE;
  }
  std::cout << "all checks passed\n";
  return EXIT_SUCCESS;
}
