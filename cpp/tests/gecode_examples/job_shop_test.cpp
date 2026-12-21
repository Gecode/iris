// The job-shop port reads every case of formats/jobshop as the conformance
// suite expects, its accessors and bounds agree with the data, and numbers
// beyond int fail to narrow with their place.

#include "allocations.hpp"
#include "cases.hpp"
#include "job_shop.hpp"

#include <iris/iris.hpp>

#include <array>
#include <cstddef>
#include <filesystem>
#include <iostream>
#include <optional>
#include <string>
#include <string_view>
#include <utility>

namespace {

using cases::check;
using cases::to_index;
using gecode_examples::Problem;

/// The bounds of an instance
struct Bounds {
  int lower;
  int upper;
};

/// Check every accessor of `problem` against untyped access to `data`
void check_accessors(const Problem &problem, const iris::Data &data) {
  check(problem.jobs() == data["n_jobs"].integer(), "jobs");
  check(problem.machines() == data["n_machines"].integer(), "machines");
  const iris::Value jobs = data["jobs"];
  check(jobs.size() == to_index(problem.jobs()), "number of jobs");
  for (int i = 0; i < problem.jobs(); i++) {
    const iris::Value steps = jobs[to_index(i)]["steps"];
    check(steps.size() == to_index(problem.machines()), "steps of a job");
    for (int j = 0; j < problem.machines(); j++) {
      check(problem.machine(i, j) == steps[to_index(j)]["machine"].integer(),
            "machine");
      check(problem.duration(i, j) == steps[to_index(j)]["duration"].integer(),
            "duration");
    }
  }
  const iris::Value name = data["name"];
  check(problem.name() == (name.present()
                               ? std::optional<std::string_view>(name.text())
                               : std::nullopt),
        "name");
}

/// Check that a duration beyond int fails to narrow with its path, and a
/// total duration beyond int with no path, which Gecode's spec rejected
/// with a check. Both reads stay intact.
void check_beyond_int() {
  const iris::Spec spec = iris::Spec::parse(gecode_examples::instance_spec);
  const iris::Data long_step =
      spec.read_text("2 2\n0 1 1 2\n1 2147483648 0 3\n");
  try {
    static_cast<void>(Problem(long_step));
    check(false, "a duration beyond int fails");
  } catch (const iris::NarrowingError &error) {
    const iris::Path path{std::string("jobs"), std::size_t{1},
                          std::string("steps"), std::size_t{0},
                          std::string("duration")};
    check(error.value() == 2147483648 && error.path() == path,
          "the error names the duration and its path");
  }
  check(long_step["jobs"][1]["steps"][0]["duration"].integer() == 2147483648,
        "the read stays intact");

  const iris::Data long_total =
      spec.read_text("2 1\n0 2147483647\n0 2147483647\n");
  try {
    static_cast<void>(Problem(long_total));
    check(false, "a total duration beyond int fails");
  } catch (const iris::NarrowingError &error) {
    check(error.value() == 4294967294 && !error.path(),
          "the error names the total and no path");
  }
}

/// Check what the port allocates on the global heap for `data`: one access
/// to the library for each of its five handles, and a copy of the machines,
/// of the durations and of the sums of the machines, and nothing in its
/// accessors
void check_costs(const iris::Data &data) {
  const std::size_t access = allocations::access_cost(data, jobshop::n_jobs);
  check(access <= 1, "a handle access allocates at most once");
  const auto [problem, global] =
      allocations::counted([&] { return Problem(data); });
  check(global == (5 * access) + 3, "the allocations of the instance");
  const auto [sums, accessors] = allocations::counted([&] {
    std::pair<int, int> machines_and_durations{0, 0};
    for (int i = 0; i < problem.jobs(); i++)
      for (int j = 0; j < problem.machines(); j++) {
        machines_and_durations.first += problem.machine(i, j);
        machines_and_durations.second += problem.duration(i, j);
      }
    return machines_and_durations;
  });
  check(accessors == 0, "the accessors allocate nothing");
  check(sums.first >= 0, "the machines are not negative");
  check(sums.second == problem.upper(), "the durations add up");
}

/// Check that a step outside the instance is an error of the host
void check_out_of_range(const Problem &problem) {
  for (const auto &[i, j] : std::array<std::array<int, 2>, 4>{
           {{-1, 0}, {0, -1}, {problem.jobs(), 0}, {0, problem.machines()}}}) {
    check(cases::throws<std::out_of_range>(
              [&] { static_cast<void>(problem.machine(i, j)); }),
          "a step outside the instance fails");
  }
}

void test() {
  cases::check_spec_copy(gecode_examples::instance_spec, "jobshop");
  cases::CaseTable<Bounds> bounds{
      // The jobs take 3+2+4, 2+1+3 and 4+3+2, and machines 0, 1 and 2 take
      // 3+1+2, 4+2+3 and 2+3+4: the lower bound is 9 and the sum 24.
      {"jsplib", {.lower = 9, .upper = 24}},
      // The jobs take 2+3+1, 1+4+2 and 3+1+2, and machines 0, 1 and 2 take
      // 2+2+1, 3+1+2 and 1+4+3: the lower bound is 8 and the sum 19.
      {"or-library", {.lower = 8, .upper = 19}},
  };
  int read = 0;
  int rejected = 0;
  for (const std::filesystem::path &dir : cases::case_dirs("jobshop")) {
    const auto result = cases::read_case(gecode_examples::instance_spec, dir);
    cases::check_result(result, dir);
    const Bounds *expected = bounds.find(dir.filename().string());
    if (!result) {
      check(expected == nullptr, "a case with bounds reads");
      rejected++;
      continue;
    }
    read++;
    const Problem problem(*result);
    check_accessors(problem, *result);
    check_out_of_range(problem);
    if (allocations::library_counted())
      allocations::check_read(gecode_examples::instance_spec, dir);
    if (allocations::exact_counts())
      check_costs(*result);
    if (expected != nullptr) {
      check(problem.lower() == expected->lower, "lower bound");
      check(problem.upper() == expected->upper, "upper bound");
    }
  }
  bounds.check_all_seen();
  check_beyond_int();
  std::cout << "job-shop: " << read << " cases read, " << rejected
            << " rejected\n";
}

} // namespace

int main() { return cases::run(test); }
