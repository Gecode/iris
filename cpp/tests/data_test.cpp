// Tests of the public API for data: values, schemas and projections of the
// opening job shop, strings and discarded reads, matrices, floats and
// decimals, absent values, the misuse that AccessError reports, and the
// driver's JSON of data.

#include <iris/iris.hpp>

#include "json.hpp"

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
  for (const iris::Field field : jobs[0].fields())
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
  const iris::Projection records = data.project("jobs.steps");
  check(records.kind() == iris::Kind::Array && records.rank() == 1 &&
            records[0].size() == 2,
        "projection to arrays");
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
  check(iris::driver::encode_data(data) ==
            R"({"iris":"1.0","schema":{"record":[["name","string"],)"
            R"(["title","string"],["length","int"]]},"data":{"name":")"
            "\xc3\xa9"
            R"(","title":"a b","length":1}})"
            "\n",
        "the driver's JSON of strings");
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
  check(iris::driver::encode_data(data) ==
            R"({"iris":"1.0","schema":{"record":[["n","int"],)"
            R"(["cost",{"matrix":"int"}],["pairs",{"matrix":"int"}]]},)"
            R"("data":{"n":0,"cost":{"shape":[0,3],"rows":[]},)"
            R"("pairs":{"shape":[2,2],"rows":[[1,2],[3,4]]}}})"
            "\n",
        "the driver's JSON of matrices");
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
  check(iris::driver::encode_data(
            iris::Spec::parse("x: float\nd: decimal places 2\n")
                .read_text("2 -0.05")) ==
            R"({"iris":"1.0","schema":{"record":[["x","float"],)"
            R"(["d",{"type":"int","places":2}]]},"data":{"x":2.0,"d":-5}})"
            "\n",
        "the driver's JSON of a float and a decimal");
}

/// A reader whose optional arms and keyed rows leave values absent
constexpr std::string_view sparse = R"(sections until "END" {
  optional title: "t" rest
  optional values: "v" [] int
  optional grid: "g" matrix[1, 2] int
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
      iris::driver::encode_data(data) ==
          R"({"iris":"1.0","schema":{"record":[["title",{"optional":"string"}],)"
          R"(["values",{"optional":{"array":"int"}}],)"
          R"(["grid",{"optional":{"matrix":"int"}}],)"
          R"(["point",{"optional":{"record":[["x","int"],["y","int"]]}}],)"
          R"(["weights",{"array":{"optional":"int"}}],)"
          R"(["pts",{"array":{"record":[["p",{"optional":{"record":[["x","int"]]}}]]}}]]},)"
          R"("data":{"weights":[5,null],"pts":[{"p":{"x":3}},{}]}})"
          "\n",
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

void encodes_json() {
  const std::filesystem::path opening_case =
      "conformance/cases/1.0/spec-examples/README--opening-jobshop";
  const iris::Spec spec = iris::Spec::load(
      std::filesystem::path(IRIS_REPOSITORY) / opening_case / "spec.iris");
  const iris::Data data = spec.read(std::filesystem::path(IRIS_REPOSITORY) /
                                    opening_case / "input.bin");
  check(iris::driver::encode_data(data) ==
            repository_file(opening_case / "expected.json"),
        "the driver's JSON is the case's");
}

void reads_on_threads() {
  const iris::Spec spec = iris::Spec::parse(opening, "opening.iris");
  std::array<std::string, 4> results;
  {
    std::array<std::jthread, 4> threads;
    for (std::size_t i = 0; i < threads.size(); i++)
      threads.at(i) = std::jthread([&spec, &results, i] {
        for (int k = 0; k < 20; k++)
          results.at(i) = iris::driver::encode_data(spec.read_text(jobs_input));
      });
  }
  for (const std::string &result : results)
    check(result == results[0] && !result.empty(), "same data on threads");
}

} // namespace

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
    reads_on_threads();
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
