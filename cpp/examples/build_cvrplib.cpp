#include "build_cvrplib.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <format>
#include <print>
#include <span>
#include <string>

namespace {

/// `row` as `[1, 2, 3]`
template <class T> std::string list(std::span<const T> row) {
  std::string text = "[";
  for (std::size_t i = 0; i < row.size(); ++i)
    text += std::format("{}{}", i == 0 ? "" : ", ", row[i]);
  return text + "]";
}

} // namespace

int main() {
  const Cvrplib problem = cvrplib();
  for (const char *example : {"explicit-four", "six-nodes"}) {
    const iris::Data data = problem.spec.read(
        std::format("formats/cvrplib/cases/{}/input.txt", example));
    std::println("{}: {} nodes, capacity {}, {}",
                 data.get(problem.name).value_or("unnamed"),
                 data.get(problem.n), data.get(problem.capacity),
                 data.get(problem.edge_weight_type));
    std::println("  depots {}, demands {}", list(data.get(problem.depot)),
                 list(data.get(problem.demand)));
    if (const auto weight = data.get(problem.weight)) {
      for (const std::span<const std::int64_t> row : *weight)
        std::println("  {}", list(row));
    }
    const auto x = data.get(problem.x);
    const auto y = data.get(problem.y);
    if (x && y)
      std::println("  x {}\n  y {}", list(*x), list(*y));
  }
}
