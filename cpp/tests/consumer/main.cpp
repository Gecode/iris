// Reads the opening job shop with the installed or fetched library, with the
// count of jobs bounded by a constant of a library the host binds.

#include <iris/iris.hpp>

#include <array>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <iostream>
#include <span>
#include <vector>

static_assert(iris::Spec::language_version() == "1.0");

int main() try {
  const std::array libraries{iris::Library("Gecode").constant("max_int", 100)};
  const iris::Spec spec = iris::Spec::parse(R"(n: 1..Gecode.max_int
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
)",
                                            "jobshop.iris", libraries);
  const auto data = spec.try_read_text("2\n2 0 4 1 3\n0\n", "jobs.txt");
  if (!data) {
    std::cerr << data.error().what() << '\n';
    return EXIT_FAILURE;
  }
  std::int64_t total = 0;
  for (const iris::Value job : (*data)["jobs"])
    for (const iris::Value step : job["steps"])
      total += step["duration"].integer();
  const iris::IntRows machines = data->project("jobs.steps.machine").int_rows();
  const std::span<const std::int64_t> first = machines[0];
  if ((total != 7) || (machines.size() != 2) ||
      (std::vector<std::int64_t>(first.begin(), first.end()) !=
       std::vector<std::int64_t>{0, 1}) ||
      !machines[1].empty()) {
    std::cerr << "unexpected data\n";
    return EXIT_FAILURE;
  }
  std::cout << "jobs " << (*data)["n"].integer() << ", total duration " << total
            << '\n';
  return EXIT_SUCCESS;
} catch (const std::exception &error) {
  // An error preparing the spec, or a failed allocation
  std::cerr << error.what() << '\n';
  return EXIT_FAILURE;
}
