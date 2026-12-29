// The release check of the C++ API: a client written by hand against the
// reading, data, error, narrowing and view interfaces of an installed
// library, through <iris/iris.hpp> alone.
//
// Every generated name, type, depth and presence it uses is written out
// here rather than taken from the generator, so that a breaking rename or
// retyping fails to compile. The views jobshop.hpp, suite.hpp, qaplib.hpp
// and wcnf.hpp are generated fresh by `iris gen --lang cpp` from the fixed
// reader specs in specs/ and the format library; the only argument is the
// directory that holds those specs and their inputs. Until publication,
// update this client with each intentional change.

#include "jobshop.hpp"
#include "qaplib.hpp"
#include "suite.hpp"
#include "wcnf.hpp"

#include <iris/iris.hpp>

#include <array>
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <expected>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iterator>
#include <optional>
#include <source_location>
#include <span>
#include <string>
#include <string_view>
#include <system_error>
#include <thread>
#include <utility>
#include <variant>
#include <vector>

static_assert(iris::Spec::language_version() == "1.0");

// The handles of the job shop reader, with their exact types.
static_assert(
    std::same_as<decltype(jobshop::n),
                 const iris::Field<std::int64_t, 0, iris::Presence::Required>>);
static_assert(
    std::same_as<decltype(jobshop::jobs), const iris::Field<iris::Record, 1>>);
static_assert(std::same_as<decltype(jobshop::jobs_m),
                           const iris::Field<std::int64_t, 1>>);
static_assert(std::same_as<decltype(jobshop::jobs_steps),
                           const iris::Field<iris::Record, 2>>);
static_assert(std::same_as<decltype(jobshop::jobs_steps_machine),
                           const iris::Field<std::int64_t, 2>>);
static_assert(std::same_as<decltype(jobshop::jobs_steps_duration),
                           const iris::Field<std::int64_t, 2>>);

// The handles of the keyed suite, whose prefix field `count` every instance
// repeats.
static_assert(
    std::same_as<decltype(suite::count), const iris::Field<std::int64_t>>);
static_assert(
    std::same_as<decltype(suite::name), const iris::Field<std::string>>);
static_assert(std::same_as<decltype(suite::jobs_steps_duration),
                           const iris::Field<std::int64_t, 2>>);

// The handles of the WCNF reader: a choice whose arms share some fields,
// exact bigints and fields that one arm lacks.
static_assert(
    std::same_as<decltype(wcnf::formula), const iris::Field<iris::Record>>);
static_assert(
    std::same_as<decltype(wcnf::formula_vars),
                 const iris::Field<std::int64_t, 0, iris::Presence::Maybe>>);
static_assert(
    std::same_as<decltype(wcnf::formula_top),
                 const iris::Field<iris::BigInt, 0, iris::Presence::Maybe>>);
static_assert(std::same_as<decltype(wcnf::formula_clauses),
                           const iris::Field<iris::Record, 1>>);
static_assert(
    std::same_as<decltype(wcnf::formula_clauses_weight),
                 const iris::Field<iris::BigInt, 1, iris::Presence::Maybe>>);
static_assert(std::same_as<decltype(wcnf::formula_clauses_literals),
                           const iris::Field<std::int64_t, 2>>);
static_assert(
    std::same_as<decltype(wcnf::formula_clauses_cost_weight),
                 const iris::Field<iris::BigInt, 1, iris::Presence::Maybe>>);

// The handles of the QAPLIB reader: matrices keep their shape.
static_assert(std::same_as<decltype(qaplib::a),
                           const iris::Field<iris::Matrix<std::int64_t>>>);
static_assert(std::same_as<decltype(qaplib::b),
                           const iris::Field<iris::Matrix<std::int64_t>>>);

// What Data::get returns for each kind of handle.
static_assert(std::same_as<decltype(jobshop::n)::View, std::int64_t>);
static_assert(
    std::same_as<decltype(jobshop::jobs)::View,
                 iris::Column<iris::Record, iris::Presence::Required>>);
static_assert(
    std::same_as<decltype(jobshop::jobs_m)::View,
                 iris::Column<std::int64_t, iris::Presence::Required>>);
static_assert(
    std::same_as<decltype(jobshop::jobs_steps_duration)::View,
                 iris::Rows<std::int64_t, 2, iris::Presence::Required>>);
static_assert(std::same_as<decltype(suite::name)::View, std::string_view>);
static_assert(std::same_as<decltype(wcnf::formula_top)::View,
                           std::optional<std::string_view>>);
static_assert(std::same_as<decltype(wcnf::formula_vars)::View,
                           std::optional<std::int64_t>>);
static_assert(
    std::same_as<decltype(wcnf::formula_clauses)::View,
                 iris::Column<iris::Record, iris::Presence::Required>>);
static_assert(
    std::same_as<
        decltype(wcnf::formula_clauses_weight)::View,
        std::optional<iris::Column<iris::BigInt, iris::Presence::Maybe>>>);
static_assert(std::same_as<decltype(qaplib::a)::View, iris::IntMatrix>);
static_assert(std::same_as<decltype(qaplib::b)::View, iris::IntMatrix>);

namespace {

int failures = 0;

/// Count and report a check that does not hold
void check(bool condition, std::string_view what,
           std::source_location where = std::source_location::current()) {
  if (condition)
    return;
  failures++;
  std::cerr << where.file_name() << ':' << where.line()
            << ": check failed: " << what << '\n';
}

/// The (machine, duration) pairs of each job
using Pairs = std::vector<std::vector<std::pair<std::int64_t, std::int64_t>>>;

/// The directory of the reader specs and inputs
std::filesystem::path fixtures;

/// Return the text of the file `name` among the fixtures
std::string text_of(std::string_view name) {
  std::ifstream file(fixtures / name, std::ios::binary);
  return {std::istreambuf_iterator<char>(file),
          std::istreambuf_iterator<char>()};
}

/// Return the integers of `values`
std::vector<std::int64_t> copy(std::span<const std::int64_t> values) {
  return {values.begin(), values.end()};
}

/// Return the Error that `result` holds, or report that it holds none
template <class T>
std::optional<iris::Error>
error_of(const std::expected<T, iris::Error> &result,
         std::source_location where = std::source_location::current()) {
  if (result)
    check(false, "an error", where);
  else
    return result.error();
  return std::nullopt;
}

/// Return the path `path` in Iris notation, such as
/// `jobs[1].steps[0].duration`
std::string shown(const iris::Path &path) {
  std::string text;
  for (const iris::PathElement &element : path) {
    if (const auto *name = std::get_if<std::string>(&element)) {
      if (!text.empty())
        text += '.';
      text += *name;
    } else {
      text += '[' + std::to_string(std::get<std::size_t>(element)) + ']';
    }
  }
  return text;
}

/// Return what a client does with `code`. The registry grows in minor
/// releases, so a switch over ErrorCode has a default branch.
std::string_view handling(iris::ErrorCode code) {
  switch (code) {
  case iris::ErrorCode::CheckFailed:
    return "reject the instance";
  case iris::ErrorCode::CallSelection:
  case iris::ErrorCode::CallSelector:
    return "ask for another instance";
  default:
    return iris::class_name(iris::class_of(code));
  }
}

/// Return the declaration of Gecode's integer limits
iris::Library gecode() {
  return iris::Library::parse(text_of("gecode.iris-library"),
                              "gecode.iris-library");
}

// Preparation with the library declaration, and with an equal typed table.
iris::Spec preparation() {
  const std::array libraries{gecode()};
  const iris::Spec declared =
      iris::Spec::load(fixtures / "jobshop.iris", libraries);
  const std::array table{
      iris::Library("Gecode")
          .constant("max_int", std::int64_t{2'147'483'646})
          .constant("min_int", std::int64_t{-2'147'483'646})};
  const iris::Spec typed = iris::Spec::load(fixtures / "jobshop.iris", table);
  check(declared.read(fixtures / "jobs.txt").canonical_json() ==
            typed.read(fixtures / "jobs.txt").canonical_json(),
        "the declaration and the table read alike");

  // Without the library, its namespace is unknown: the span is in the
  // reader spec.
  const auto missing =
      error_of(iris::Spec::try_load(fixtures / "jobshop.iris"));
  check(missing && (missing->code() == iris::ErrorCode::SourceLibrary) &&
            (iris::code_name(missing->code()) == "E-SOURCE-LIBRARY") &&
            (missing->error_class() == iris::ErrorClass::Source) &&
            missing->spec_span() &&
            missing->spec_span()->origin.ends_with("jobshop.iris") &&
            (missing->spec_span()->line == 1) &&
            (missing->spec_span()->column == 7) && !missing->input_span(),
        "a missing library at its reference");

  // A library without the member: the span is the member's name.
  const std::array partial{
      iris::Library("Gecode").constant("min_int", std::int64_t{-1})};
  const auto unknown =
      error_of(iris::Spec::try_load(fixtures / "jobshop.iris", partial));
  const std::string source = text_of("jobshop.iris");
  check(unknown && (unknown->code() == iris::ErrorCode::SourceLibrary) &&
            unknown->spec_span() &&
            (std::string_view(source).substr(unknown->spec_span()->start,
                                             unknown->spec_span()->end -
                                                 unknown->spec_span()->start) ==
             "max_int"),
        "an unknown member at its name");

  // A malformed declaration names its origin and line.
  const auto malformed = error_of(iris::Library::try_parse(
      "library Gecode\nlet max_int = \n", "broken.iris-library"));
  check(malformed && (malformed->code() == iris::ErrorCode::LibrarySyntax) &&
            malformed->spec_span() &&
            (malformed->spec_span()->origin == "broken.iris-library") &&
            (malformed->spec_span()->line == 3),
        "a malformed declaration");
  return declared;
}

// A value outside its declared range, bounded by the library, with the
// whole error document.
void input_bounds() {
  const std::array libraries{gecode()};
  const iris::Spec spec =
      iris::Spec::parse(text_of("jobshop.iris"), "jobshop.iris", libraries);
  const auto beyond = error_of(spec.try_read_text("2147483647\n", "big.txt"));
  check(beyond && (beyond->code() == iris::ErrorCode::InputBounds) &&
            (beyond->error_class() == iris::ErrorClass::Input) &&
            (handling(beyond->code()) == "input") &&
            (beyond->path() == iris::Path{std::string("n")}),
        "a count beyond the library's bound");
  check(beyond && (beyond->canonical_json() ==
                   R"({"iris":"1.0","code":"E-INPUT-BOUNDS","class":"input",)"
                   R"("message":"the integer is outside the declared range",)"
                   R"("spec_span":{"origin":"jobshop.iris","start":3,"end":20,)"
                   R"("line":1,"column":4},"input_span":{"origin":"big.txt",)"
                   R"("start":0,"end":10,"line":1,"column":1},"path":["n"],)"
                   R"("instance":null,"context":[]})"),
        "the document of the error");
}

/// Return the pairs of each job through the records of `data`
Pairs dynamic_pairs(const iris::Data &data) {
  Pairs pairs;
  for (const iris::Value job : data["jobs"]) {
    pairs.emplace_back();
    for (const iris::Value step : job["steps"])
      pairs.back().emplace_back(step["machine"].integer(),
                                step["duration"].integer());
  }
  return pairs;
}

/// Return the pairs of each job through the handles of the view
Pairs handle_pairs(const iris::Data &data) {
  const iris::Rows<std::int64_t, 2, iris::Presence::Required> machines =
      data.get(jobshop::jobs_steps_machine);
  const iris::Rows<std::int64_t, 2, iris::Presence::Required> durations =
      data.get(jobshop::jobs_steps_duration);
  Pairs pairs;
  for (std::size_t job = 0; job < machines.size(); job++) {
    const iris::Column<std::int64_t, iris::Presence::Required> machine =
        machines[job];
    const iris::Column<std::int64_t, iris::Presence::Required> duration =
        durations[job];
    pairs.emplace_back();
    for (std::size_t step = 0; step < machine.size(); step++)
      pairs.back().emplace_back(machine[step], duration[step]);
  }
  return pairs;
}

// The same input through the generated view's handles, dynamic records and
// a projection, and checked narrowing through the handles.
void typed_and_dynamic(const iris::Spec &spec) {
  const iris::Data data = spec.read(fixtures / "jobs.txt");
  const std::int64_t n = data.get(jobshop::n);
  const iris::Column<iris::Record, iris::Presence::Required> jobs =
      data.get(jobshop::jobs);
  const iris::Column<std::int64_t, iris::Presence::Required> m =
      data.get(jobshop::jobs_m);
  const iris::Rows<iris::Record, 2, iris::Presence::Required> steps =
      data.get(jobshop::jobs_steps);
  check((n == 3) && (jobs.size() == 3) && (m.size() == 3) && (m[0] == 2) &&
            (m[1] == 0) && (m[2] == 1) && steps[1].empty(),
        "the handles of the job shop");
  check(jobs[2]["steps"][0]["duration"].integer() == 5,
        "a record through a handle");

  const Pairs expected{{{0, 4}, {1, 3}}, {}, {{0, 5}}};
  check(handle_pairs(data) == expected, "the pairs through the handles");
  check(dynamic_pairs(data) == expected, "the pairs through the records");
  std::vector<std::vector<std::int64_t>> projected;
  for (const std::span<const std::int64_t> row :
       data.project("jobs.steps.duration").int_rows())
    projected.push_back(copy(row));
  check(projected == std::vector<std::vector<std::int64_t>>{{4, 3}, {}, {5}},
        "the projection of the durations");
  check(data["n"].integer() == n, "n through the record");

  // Checked narrowing through the handles, of a scalar and in bulk
  check(iris::narrow<std::uint16_t>(data, jobshop::n) == 3,
        "n narrowed to uint16");
  check(iris::narrow<int>(data, jobshop::jobs_steps_duration) ==
            std::vector<int>{4, 3, 5},
        "the durations narrowed to int");
  check(iris::narrow<std::size_t>(data, jobshop::jobs_m) ==
            std::vector<std::size_t>{2, 0, 1},
        "the job sizes narrowed to size_t");
}

/// Return the data of the job shop read by a spec that ends before it
iris::Data outliving_its_spec() {
  const std::array libraries{gecode()};
  return iris::Spec::load(fixtures / "jobshop.iris", libraries)
      .read(fixtures / "jobs.txt");
}

// A later read leaves earlier results intact, a result outlives its spec,
// and a value beyond int fails to narrow at its path, leaving the read
// valid.
void retained_and_narrowed(const iris::Spec &spec) {
  const iris::Data first = spec.read(fixtures / "jobs.txt");
  const iris::Column<std::int64_t, iris::Presence::Required> durations =
      first.get(jobshop::jobs_steps_duration)[0];
  const iris::Data wide = spec.read(fixtures / "wide.txt");
  check((durations.size() == 2) && (durations[0] == 4) && (durations[1] == 3),
        "a view after a later read");
  check(handle_pairs(outliving_its_spec()) == handle_pairs(first),
        "a result after its spec");

  try {
    static_cast<void>(iris::narrow<int>(wide, jobshop::jobs_steps_duration));
    check(false, "a narrowing error");
  } catch (const iris::NarrowingError &error) {
    check(error.path() && (shown(*error.path()) == "jobs[1].steps[0].duration"),
          "the path of the misfit");
    check((error.value() == 3'000'000'000) && (error.min() == -2'147'483'648) &&
              (error.max() == 2'147'483'647) &&
              (std::vector<std::size_t>(error.indices().begin(),
                                        error.indices().end()) ==
               std::vector<std::size_t>{1, 0}),
          "the value, range and position of the misfit");
    check(std::string_view(error.what())
              .starts_with("jobs[1].steps[0].duration is 3000000000, which "
                           "does not fit in the target range "
                           "-2147483648..2147483647"),
          "the message of the misfit");
  }
  check(iris::narrow<std::int64_t>(wide, jobshop::jobs_steps_duration) ==
            std::vector<std::int64_t>{4, 3'000'000'000, 5, 9},
        "the durations of the wide input");
  check(wide.get(jobshop::jobs_steps_duration)[1][0] == 3'000'000'000,
        "the read after a failed conversion");
}

// Whole files: a selected instance by key or index, every instance, and the
// catalog; the rejection keeps its spans and path.
void whole_files(const iris::Spec &spec) {
  const std::array libraries{gecode()};
  const iris::Spec keyed = iris::Spec::load(fixtures / "suite.iris", libraries);
  const std::filesystem::path file = fixtures / "suite.txt";
  check(keyed.key_kind() == iris::Kind::String, "a string key");

  const iris::Data by_key = keyed.read(file, iris::Selector::key("ft03"));
  const iris::Data by_index = keyed.read(file, iris::Selector::index(2));
  check((by_key.get(suite::name) == "ft03") &&
            (by_key.canonical_json() == by_index.canonical_json()) &&
            (by_key.get(suite::count) == 3),
        "an instance by key and by index");
  // A string key never selects by position: no instance has the key "2".
  const auto numeral = error_of(keyed.try_read(file, iris::Selector::key("2")));
  check(numeral && (numeral->code() == iris::ErrorCode::CallSelection),
        "a key that no instance has");
  // An int key does not fit a string key path.
  const auto typed = error_of(keyed.try_read_text(
      text_of("suite.txt"), iris::Selector::key(std::int64_t{2}), "suite.txt"));
  check(typed && (typed->code() == iris::ErrorCode::CallSelector) &&
            (handling(typed->code()) == "ask for another instance"),
        "an int key of a string key path");

  const auto rejected =
      error_of(keyed.try_read(file, iris::Selector::key("ft02")));
  check(rejected && (rejected->code() == iris::ErrorCode::CheckFailed) &&
            (handling(rejected->code()) == "reject the instance") &&
            (rejected->instance() == 1) && rejected->path() &&
            (shown(*rejected->path()) == "jobs[0].steps[1].machine") &&
            rejected->input_span() && (rejected->input_span()->start == 34) &&
            (rejected->input_span()->end == 35) &&
            (rejected->input_span()->origin == file.string()) &&
            (rejected->input_span()->line == 6) &&
            (rejected->input_span()->column == 7) && rejected->spec_span() &&
            (rejected->spec_span()->line == 11),
        "the rejected instance");
  check(
      rejected &&
          std::string_view(rejected->canonical_json())
              .starts_with(
                  R"({"iris":"1.0","code":"E-CHECK-FAILED","class":"check",)"),
      "the error document");

  // Reading all stops at the rejection; the catalog lists it.
  const auto all = error_of(keyed.try_read_all(file));
  check(all && (all->code() == iris::ErrorCode::CheckFailed),
        "reading all stops at the rejection");
  const iris::Catalog catalog = keyed.catalog(file);
  std::vector<std::string> keys;
  keys.reserve(catalog.size());
  for (const iris::CatalogEntry &entry : catalog)
    keys.emplace_back(entry.key() ? entry.key()->text() : "");
  check(keys == std::vector<std::string>{"ft01", "ft02", "ft03"},
        "the keys of the catalog");
  const std::optional<iris::Error> &rejection = catalog[1].rejection();
  check(
      !catalog[0].rejection() && rejection &&
          (rejection->code() == iris::ErrorCode::CheckFailed) &&
          (rejection->path() == iris::Path{std::string("jobs"), std::size_t{0},
                                           std::string("steps"), std::size_t{1},
                                           std::string("machine")}) &&
          (catalog[1].index() == 1),
      "the rejection in the catalog");
  check(
      std::string_view(catalog.canonical_json())
          .starts_with(
              R"({"iris":"1.0","catalog":[{"index":0,"key":{"type":"string","value":"ft01"},"rejection":null},)"),
      "the catalog document");

  // A file without `instances` is one instance at index 0.
  const iris::Instances jobs = spec.read_all(fixtures / "jobs.txt");
  check(
      (jobs.size() == 1) && (jobs[0].get(jobshop::jobs_m).size() == 3) &&
          (iris::narrow<std::int64_t>(jobs[0], jobshop::jobs_steps_duration) ==
           std::vector<std::int64_t>{4, 3, 5}),
      "every instance of a file without instances");
  check(std::string_view(jobs.canonical_json())
            .starts_with(R"({"iris":"1.0","schema":{"array":)"),
        "the document of every instance");
  check(spec.read(fixtures / "jobs.txt", iris::Selector::index(0))
                .get(jobshop::n) == 3,
        "the only instance by index");
  check(iris::narrow<std::int64_t>(
            keyed.read(file, iris::Selector::key("ft01")),
            suite::jobs_steps_duration) == std::vector<std::int64_t>{4, 3},
        "the durations of a selected instance");

  // A missing file is a host failure, not a language error.
  bool unreadable = false;
  try {
    const auto read = spec.try_read(fixtures / "absent.txt");
    check(false,
          read ? "a host failure, not data" : "a host failure, not an Error");
  } catch (const std::system_error &) {
    unreadable = true;
  }
  check(unreadable, "a missing input file");
}

// Limits are opt-in host stops, which no try_ function returns.
void limits(const iris::Spec &spec) {
  bool stopped = false;
  try {
    const auto read = spec.try_read(fixtures / "jobs.txt", {},
                                    iris::ReadOptions{.max_work = 1});
    check(false, read ? "a stop, not data" : "a stop, not an Error");
  } catch (const iris::ResourceStop &) {
    stopped = true;
  }
  check(stopped, "the caller's maximum of work");
  check(spec.try_read(fixtures / "jobs.txt", {},
                      iris::ReadOptions{.max_work = 1'000'000})
            .has_value(),
        "a read within the caller's maximum");
}

// One spec serves reads on many threads; results cross threads.
void threads(const iris::Spec &spec) {
  std::vector<std::optional<iris::Data>> results(4);
  {
    std::vector<std::jthread> readers;
    readers.reserve(results.size());
    for (std::optional<iris::Data> &result : results)
      readers.emplace_back(
          [&spec, &result] { result = spec.read(fixtures / "jobs.txt"); });
  }
  for (const std::optional<iris::Data> &result : results)
    check(result &&
              (dynamic_pairs(*result)[2] ==
               std::vector<std::pair<std::int64_t, std::int64_t>>{{0, 5}}),
          "a read on a thread");
}

// The WCNF reader: exact bigints, absent fields and the arms of a choice.
void choices() {
  const iris::Spec spec = iris::Spec::load(fixtures / "wcnf.iris");
  const iris::Data legacy =
      spec.read_text("p wcnf 2 2 18446744073709551615\n"
                     "9223372036854775807 -1 0\n9223372036854775807 -2 0\n",
                     "top.wcnf");
  const std::optional<std::string_view> top = legacy.get(wcnf::formula_top);
  check(top == "18446744073709551615", "the exact top");
  check(legacy.get(wcnf::formula_vars) == 2, "a field of one arm");
  check(legacy.get(wcnf::formula).tag() == "legacy", "the arm by its tag");
  const auto clauses = legacy.get(wcnf::formula_clauses);
  check((clauses.size() == 2) &&
            (clauses[0]["weight"].bigint() == "9223372036854775807"),
        "the clauses of the legacy arm");
  // A handle reads through both arms, and a field that only the other arm
  // has is absent.
  const auto weights = legacy.get(wcnf::formula_clauses_weight);
  check(weights && (weights->size() == 2) &&
            ((*weights)[1] == "9223372036854775807"),
        "the weights of the legacy arm");
  const auto absent = legacy.get(wcnf::formula_clauses_cost_weight);
  check(absent && !(*absent)[0], "the weights that the other arm has");
  check(legacy.get(wcnf::formula_clauses_literals)[1][0] == -2,
        "the literals of the legacy arm");
  check(legacy["formula"]["clauses"][1]["weight"].bigint() ==
            "9223372036854775807",
        "a bigint through the records");

  const iris::Data current =
      spec.read_text("h 1 2 0\n5 -1 0\n", "current.wcnf");
  check(!current.get(wcnf::formula_top) &&
            (current.get(wcnf::formula).tag() == "current"),
        "a field that the other arm lacks");
  check(current.get(wcnf::formula_clauses_literals)[0][1] == 2,
        "the literals of the current arm");
  const auto costs = current.get(wcnf::formula_clauses_cost_weight);
  check(costs && !(*costs)[0] && ((*costs)[1] == "5"),
        "the weights of the soft clauses");
  check(current["formula"]["clauses"][1]["cost"]["weight"].bigint() == "5",
        "a soft clause of the current arm");
}

// The QAPLIB reader: a matrix keeps its shape.
void matrices() {
  const iris::Spec spec = iris::Spec::load(fixtures / "qaplib.iris");
  const iris::Data data = spec.read_text("2\n0 3\n3 0\n0 1\n1 0\n", "two.dat");
  const iris::IntMatrix flows = data.get(qaplib::a);
  check((flows.rows() == 2) && (flows.columns() == 2) &&
            (copy(flows[1]) == std::vector<std::int64_t>{3, 0}),
        "the shape of a matrix");
  check(copy(data.get(qaplib::b).cells()) ==
            std::vector<std::int64_t>{0, 1, 1, 0},
        "the cells of a matrix");
  check(copy(data["a"].int_matrix().cells()) == copy(flows.cells()),
        "a matrix through the records");
}

} // namespace

int main(int argc, char **argv) {
  if (argc != 2) {
    std::cerr << "usage: iris-release-client SPECS\n";
    return EXIT_FAILURE;
  }
  try {
    fixtures = argv[1];
    const iris::Spec spec = preparation();
    input_bounds();
    typed_and_dynamic(spec);
    retained_and_narrowed(spec);
    whole_files(spec);
    limits(spec);
    threads(spec);
    choices();
    matrices();
  } catch (const std::exception &error) {
    std::cerr << "unexpected exception: " << error.what() << '\n';
    return EXIT_FAILURE;
  }
  if (failures > 0) {
    std::cerr << failures << " checks failed\n";
    return EXIT_FAILURE;
  }
  std::cout << "The release client passed.\n";
  return EXIT_SUCCESS;
}
