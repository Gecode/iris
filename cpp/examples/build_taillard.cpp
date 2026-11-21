#include "build_taillard.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <cstdint>
#include <format>
#include <optional>
#include <print>
#include <span>
#include <string>
#include <string_view>
#include <utility>

namespace {

/// `row` as `[1, 2, 3]`
std::string list(std::span<const std::int64_t> row) {
  std::string text = "[";
  for (std::size_t i = 0; i < row.size(); ++i)
    text += (i == 0 ? "" : ", ") + std::to_string(row[i]);
  return text + "]";
}

/// `value`, or `?` for an entry that no arm defined
std::string text(std::optional<std::int64_t> value) {
  return value ? std::to_string(*value) : "?";
}

} // namespace

int main() {
  using namespace std::string_view_literals;
  const Taillard problem = taillard();
  // A number selects an instance by its position, so a seed is no selector.
  for (const auto &[example, instance] :
       {std::pair{"flow-shop-second"sv, "2"sv},
        std::pair{"job-shop"sv, ""sv}}) {
    iris::Params params;
    if (!instance.empty())
      params.set("instance", instance);
    const iris::Data data = problem.spec.read(
        std::format("formats/taillard/cases/{}/input.txt", example), params);
    std::println("instance {}: {} jobs on {} machines, bounds {}..{}",
                 text(data.get(problem.name)), text(data.get(problem.n_jobs)),
                 text(data.get(problem.n_machines)),
                 text(data.get(problem.lower_bound)),
                 text(data.get(problem.upper_bound)));
    if (const auto durations = data.get(problem.duration)) {
      for (const std::span<const std::int64_t> row : *durations)
        std::println("  durations {}", list(row));
    }
    if (const auto machines = data.get(problem.machine)) {
      for (const std::span<const std::int64_t> row : *machines)
        std::println("  machines {}", list(row));
    }
  }
}
