// A Gecode script's reading of its instance, ported: the reader spec it
// embeds, `-spec FILE` for another, `-instance-name NAME` for an instance
// of a file that holds several, and `-param NAME=VALUE`. The script reads
// through handles, as `iris gen --lang cpp` prints them, and narrows the
// integers to the ints that Gecode takes.

#include "print.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <cstdint>
#include <filesystem>
#include <numeric>
#include <optional>
#include <print>
#include <span>
#include <stdexcept>
#include <string_view>
#include <vector>

namespace {

// The reader spec the program embeds, as a Gecode script does: the format
// library's job shop.
constexpr std::string_view instance_spec = R"(comment "#" "+++"
ignore blank lines
instances key name {
  sections until "{n_jobs:1..} {n_machines:1..}" skip other {
    optional name: "instance" word
  }
  jobs: [n_jobs] line {
    steps: [n_machines] {
      machine: 0..<n_machines
      duration: 0..
    }
    check distinct(steps.machine) "a job uses a machine twice"
  }
}
)";

// The handles of the entries the script reads
namespace jobshop {
inline constexpr iris::Field<std::int64_t> n_jobs{"n_jobs"};
inline constexpr iris::Field<std::int64_t> n_machines{"n_machines"};
inline constexpr iris::Field<std::int64_t, 2> jobs_steps_machine{
    "jobs.steps.machine"};
inline constexpr iris::Field<std::int64_t, 2> jobs_steps_duration{
    "jobs.steps.duration"};
} // namespace jobshop

// Reads the instance file that ends `args` as InstanceOptions does: with the
// embedded spec, or the one that `-spec FILE` names, and the parameters that
// `-param NAME=VALUE` sets. `-instance-name NAME` selects an instance by its
// key, where Gecode takes `-param instance=NAME`, which also selects by
// number.
int run(std::span<const std::string_view> args) {
  std::optional<std::filesystem::path> spec_file;
  std::optional<iris::Selector> selector;
  iris::Params params;
  try {
    for (std::size_t i = 0; i + 1 < args.size(); i += 2) {
      if (args[i] == "-spec") {
        spec_file = args[i + 1];
      } else if (args[i] == "-instance-name") {
        selector = iris::Selector::key(args[i + 1]);
      } else if (args[i] == "-param") {
        params.set_assignment(args[i + 1]);
      }
    }
  } catch (const std::invalid_argument &error) {
    // An assignment without '=' or with an empty name
    std::println("usage error: {}", error.what());
    return 2;
  }
  try {
    const iris::Spec spec = spec_file ? iris::Spec::load(*spec_file)
                                      : iris::Spec::parse(instance_spec);
    const std::filesystem::path file = args.back();
    const iris::Data data =
        selector ? spec.read(file, *selector, params) : spec.read(file, params);

    const int jobs = iris::narrow<int>(data, jobshop::n_jobs);
    const int stages = iris::narrow<int>(data, jobshop::n_machines);
    std::println("{} jobs on {} machines", jobs, stages);
    const auto machines = data.get(jobshop::jobs_steps_machine);
    const auto durations = data.get(jobshop::jobs_steps_duration);
    for (std::size_t j = 0; j < machines.size(); ++j) {
      std::println("job {}: machines {}, durations {}", j,
                   list(iris::narrow<int>(machines[j])),
                   list(iris::narrow<int>(durations[j])));
    }
    // Gecode's d.ints("duration") flattens the rows, as narrowing through
    // the handle does. The sum is of 64 bits, and the horizon must fit an
    // int too.
    const std::vector<int> all =
        iris::narrow<int>(data, jobshop::jobs_steps_duration);
    std::println("horizon {}", iris::narrow<int>(std::accumulate(
                                   all.begin(), all.end(), std::int64_t{0})));
    std::print("{}", data.dzn());
    return 0;
  } catch (const iris::Error &error) {
    std::println("{}", iris::code_name(error.code()));
    std::println("{}", error.what());
    return 1;
  } catch (const iris::AccessError &error) {
    // A spec from -spec that lacks an entry the script reads. The lines
    // after the first name the call site, by the path of this file.
    const std::string_view what = error.what();
    std::println("access error: {}", what.substr(0, what.find('\n')));
    return 3;
  }
}

} // namespace

int main() {
  // A script would pass its command line; these are five examples of one.
  // The last replaces the embedded spec with one that lacks n_jobs.
  const std::vector<std::vector<std::string_view>> command_lines{
      {"formats/jobshop/cases/jsplib/input.txt"},
      {"-instance-name", "handmade-or",
       "formats/jobshop/cases/or-library/input.txt"},
      {"-instance-name", "missing",
       "formats/jobshop/cases/or-library/input.txt"},
      {"-param", "horizon", "formats/jobshop/cases/jsplib/input.txt"},
      {"-spec",
       "conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris",
       "conformance/cases/1.0/spec-examples/README--opening-jobshop/"
       "input.bin"},
  };
  for (const auto &args : command_lines) {
    std::println("status {}", run(args));
  }
}
