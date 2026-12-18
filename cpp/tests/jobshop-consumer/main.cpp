// Reads the opening job shop through the public headers of an installed
// library, with Gecode's integer limits as a host library: the (machine,
// duration) pairs of each job, an empty job among them, checked narrowing
// to int, the lifetime of results, and where the errors of bad inputs are.

#include "job_shop.hpp"

#include <iris/iris.hpp>

#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <functional>
#include <iostream>
#include <limits>
#include <optional>
#include <span>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

static_assert(iris::Spec::language_version() == "1.0");

namespace {

/// A step of a job: the machine it uses and for how long
struct Step {
  std::int64_t machine;
  std::int64_t duration;

  friend bool operator==(const Step &, const Step &) = default;
};

using Steps = std::vector<std::vector<Step>>;
using Rows = std::vector<std::vector<std::int64_t>>;

/// The input of the opening case of spec/1.0/README.md: a job of two steps
/// and a job of none
constexpr std::string_view opening_input = "2\n2 0 4 1 3\n0\n";

/// Return `condition`, and report `what` on the standard error unless it
/// holds. Each check below returns whether all it expects holds.
bool expect(bool condition, std::string_view what) {
  if (!condition)
    std::cerr << "unexpected " << what << '\n';
  return condition;
}

/// Return the steps of each job of `shop`
Steps steps_of(const jobshop::JobShop &shop) {
  Steps steps(static_cast<std::size_t>(shop.jobs()));
  for (int job = 0; job < shop.jobs(); job++)
    for (int step = 0; step < shop.steps(job); step++)
      steps[static_cast<std::size_t>(job)].push_back(
          {.machine = shop.machine(job, step),
           .duration = shop.duration(job, step)});
  return steps;
}

/// Return the steps of each job of `data`, through its records
Steps steps_of(const iris::Data &data) {
  Steps steps;
  for (const iris::Value job : data["jobs"]) {
    steps.emplace_back();
    for (const iris::Value step : job["steps"])
      steps.back().push_back({.machine = step["machine"].integer(),
                              .duration = step["duration"].integer()});
  }
  return steps;
}

/// Return a copy of `rows`
Rows rows_of(const iris::IntRows &rows) {
  Rows copy;
  for (const std::span<const std::int64_t> row : rows)
    copy.emplace_back(row.begin(), row.end());
  return copy;
}

/// Return whether `error` has `code`, the path `path` and the input span
/// from `start` to before `end`
bool is_error_at(const iris::Error &error, iris::ErrorCode code,
                 const iris::Path &path, std::size_t start, std::size_t end) {
  const std::optional<iris::Span> &span = error.input_span();
  return (error.code() == code) && (error.path() == path) && span &&
         (span->start == start) && (span->end == end);
}

/// Read three jobs, the second without steps, as a JobShop and as records
bool reads_pairs(const iris::Spec &spec) {
  const iris::Data data = spec.read_text("3\n2 0 4 1 3\n0\n1 0 5\n");
  const Steps expected{{{0, 4}, {1, 3}}, {}, {{0, 5}}};
  const jobshop::JobShop shop(data);
  return expect(shop.jobs() == 3 && steps_of(shop) == expected,
                "steps of the JobShop") &&
         expect(steps_of(data) == expected, "steps of the records");
}

/// Read the opening case through a path and a projection
bool reads_opening_case(const iris::Spec &spec) {
  const iris::Data data = spec.read_text(opening_input, "jobs.txt");
  return expect(data["jobs"][0]["steps"][1]["duration"].integer() == 3,
                "jobs[0].steps[1].duration") &&
         expect(rows_of(data.project("jobs.steps.duration").int_rows()) ==
                    Rows{{4, 3}, {}},
                "projection of the durations");
}

/// Read a duration beyond int, which only the conversion to a JobShop
/// rejects
bool narrows_to_int(const iris::Spec &spec) {
  const iris::Data data =
      spec.read_text("2\n1 0 4\n2 0 2147483648 1 3\n", "long.txt");
  try {
    static_cast<void>(jobshop::JobShop(data));
    return expect(false, "JobShop of a duration beyond int");
  } catch (const iris::NarrowingError &error) {
    return expect(error.value() == 2147483648 &&
                      std::cmp_equal(error.min(),
                                     std::numeric_limits<int>::min()) &&
                      std::cmp_equal(error.max(),
                                     std::numeric_limits<int>::max()) &&
                      std::ranges::equal(error.indices(),
                                         std::array<std::size_t, 2>{1, 0}),
                  "narrowing error") &&
           expect(data["jobs"][1]["steps"][0]["duration"].integer() ==
                      2147483648,
                  "data after the narrowing error");
  }
}

/// Reject a number of jobs beyond Gecode's limit, and a preparation without
/// the library that sets it
bool bounds_jobs_by_gecode(const iris::Spec &spec) {
  const auto beyond = spec.try_read_text("2147483647\n", "many.txt");
  const auto unbound =
      iris::Spec::try_parse(jobshop::reader_spec, "jobshop.iris");
  return expect(!beyond &&
                    is_error_at(beyond.error(), iris::ErrorCode::InputBounds,
                                {std::string("n")}, 0, 10),
                "error of too many jobs") &&
         expect(!unbound &&
                    unbound.error().code() == iris::ErrorCode::SourceLibrary &&
                    !unbound.error().input_span(),
                "error of a spec without its library");
}

/// Locate the errors of the opening failure inputs of
/// docs/1.0-implementation.md
bool locates_errors(const iris::Spec &spec) {
  const auto reused = spec.try_read_text("1\n2 0 4 0 3\n", "reused.txt");
  const iris::Path second_machine{std::string("jobs"), std::size_t{0},
                                  std::string("steps"), std::size_t{1},
                                  std::string("machine")};
  const auto short_job = spec.try_read_text("2\n1 0\n0\n", "short.txt");
  const iris::Path first_duration{std::string("jobs"), std::size_t{0},
                                  std::string("steps"), std::size_t{0},
                                  std::string("duration")};
  return expect(!reused &&
                    is_error_at(reused.error(), iris::ErrorCode::CheckFailed,
                                second_machine, 8, 9),
                "error of a machine used twice") &&
         expect(!short_job && is_error_at(short_job.error(),
                                          iris::ErrorCode::InputMissing,
                                          first_duration, 5, 5),
                "error of a missing duration");
}

/// Keep views of a result after its spec, a later read, and the Data they
/// came from, while a copy of the Data lives
bool keeps_results_alive() {
  std::optional<iris::Data> original;
  std::optional<iris::Data> later;
  iris::Value second_step;
  iris::IntRows durations;
  {
    const std::array libraries{jobshop::gecode_limits()};
    const iris::Spec spec =
        iris::Spec::parse(jobshop::reader_spec, "jobshop.iris", libraries);
    original = spec.read_text(opening_input);
    second_step = (*original)["jobs"][0]["steps"][1];
    durations = original->project("jobs.steps.duration").int_rows();
    later = spec.read_text("1\n1 0 9\n");
  }
  const iris::Data copy = *original;
  original.reset();
  return expect(second_step["duration"].integer() == 3 &&
                    rows_of(durations) == Rows{{4, 3}, {}},
                "views without the spec and the original Data") &&
         expect(steps_of(copy) == Steps{{{0, 4}, {1, 3}}, {}} &&
                    steps_of(*later) == Steps{{{0, 9}}},
                "results of two reads");
}

} // namespace

int main() try {
  const std::array libraries{jobshop::gecode_limits()};
  const iris::Spec spec =
      iris::Spec::parse(jobshop::reader_spec, "jobshop.iris", libraries);
  const std::array passed{reads_pairs(spec),    reads_opening_case(spec),
                          narrows_to_int(spec), bounds_jobs_by_gecode(spec),
                          locates_errors(spec), keeps_results_alive()};
  return std::ranges::all_of(passed, std::identity()) ? EXIT_SUCCESS
                                                      : EXIT_FAILURE;
} catch (const std::exception &error) {
  std::cerr << error.what() << '\n';
  return EXIT_FAILURE;
}
