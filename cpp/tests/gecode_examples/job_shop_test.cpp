// The job-shop port reads every case of formats/jobshop as the conformance
// suite expects, and its accessors and bounds agree with the data.

#include "cases.hpp"
#include "job_shop.hpp"

#include <iris/iris.hpp>

#include <filesystem>
#include <iostream>
#include <optional>
#include <string_view>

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
  check(problem.jobs() == data.integer("n_jobs"), "jobs");
  check(problem.machines() == data.integer("n_machines"), "machines");
  check(data.size("machine") == to_index(problem.jobs()), "rows of machine");
  for (int i = 0; i < problem.jobs(); i++) {
    check(data.size("machine", {to_index(i)}) == to_index(problem.machines()),
          "steps of a job");
    for (int j = 0; j < problem.machines(); j++) {
      check(problem.machine(i, j) ==
                data.integer("machine", {to_index(i), to_index(j)}),
            "machine");
      check(problem.duration(i, j) ==
                data.integer("duration", {to_index(i), to_index(j)}),
            "duration");
    }
  }
  const std::optional<iris::ValueRef> name = data.find("name");
  check(problem.name() == (name ? std::optional<std::string_view>(name->text())
                                : std::nullopt),
        "name");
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
    if (expected != nullptr) {
      check(problem.lower() == expected->lower, "lower bound");
      check(problem.upper() == expected->upper, "upper bound");
    }
  }
  bounds.check_all_seen();
  std::cout << "job-shop: " << read << " cases read, " << rejected
            << " rejected\n";
}

} // namespace

int main() { return cases::run(test); }
