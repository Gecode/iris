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

// The reader spec the program embeds, as a Gecode script does.
constexpr std::string_view instance_spec = R"(format jobshop
comment "#"
line "{n_jobs:1..gecode.int_max} {n_machines:1..gecode.int_max}"
repeat n_jobs {
  repeat n_machines {
    machine: 0..<n_machines
    duration: 0..gecode.int_max
  }
}
)";

// Appends the integers of `value`, an array of any depth, row by row: the
// integers that Gecode's ints() returns for it.
void append_ints(iris::ValueRef value, std::vector<std::int64_t> &out) {
  if (value.depth() == 1) {
    const std::span<const std::int64_t> row = value.ints();
    out.insert(out.end(), row.begin(), row.end());
    return;
  }
  for (std::size_t i = 0; i < value.size(); ++i) {
    append_ints(value[i], out);
  }
}

// Reads the instance file that ends `args` as InstanceOptions does: with the
// embedded spec, or the one that `-spec FILE` names, and the parameters that
// `-param NAME=VALUE` sets. `-instance-name NAME` selects an instance by name,
// where Gecode takes `-param instance=NAME`, which also selects by number.
int run(std::span<const std::string_view> args) {
  std::optional<std::filesystem::path> spec_file;
  iris::Params params;
  try {
    for (std::size_t i = 0; i + 1 < args.size(); i += 2) {
      if (args[i] == "-spec") {
        spec_file = args[i + 1];
      } else if (args[i] == "-instance-name") {
        params.select_instance_named(args[i + 1]);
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
    const iris::Data data = spec.read(args.back(), params);

    std::println("{} jobs on {} machines", data.integer("n_jobs"),
                 data.integer("n_machines"));
    for (std::size_t j = 0; j < data.size("machine"); ++j) {
      std::println("job {}: machines {}, durations {}", j,
                   data.ints("machine", {j}), data.ints("duration", {j}));
    }
    // Gecode's d.ints("duration") flattens the rows; data.ints takes one row.
    std::vector<std::int64_t> durations;
    append_ints(data.at("duration"), durations);
    std::println(
        "horizon {}",
        std::accumulate(durations.begin(), durations.end(), std::int64_t{0}));
    std::print("{}", data.dzn());
    return 0;
  } catch (const iris::Error &error) {
    std::println("{}", iris::code_name(error.code()));
    std::println("{}", error.what());
    return 1;
  }
}

int main() {
  // A script would pass its command line; these are four examples of one.
  const std::vector<std::vector<std::string_view>> command_lines{
      {"formats/jobshop/cases/jsplib/input.txt"},
      {"-spec", "formats/jobshop/jobshop.iris", "-instance-name", "handmade-or",
       "formats/jobshop/cases/or-library/input.txt"},
      {"-spec", "formats/jobshop/jobshop.iris", "-instance-name", "missing",
       "formats/jobshop/cases/or-library/input.txt"},
      {"-param", "horizon", "formats/jobshop/cases/jsplib/input.txt"},
  };
  for (const auto &args : command_lines) {
    std::println("status {}", run(args));
  }
}
