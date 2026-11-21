#include "build_qaplib.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <cstdint>
#include <print>
#include <span>
#include <string>
#include <utility>

namespace {

/// `row` as `[1, 2, 3]`
std::string list(std::span<const std::int64_t> row) {
  std::string text = "[";
  for (std::size_t i = 0; i < row.size(); ++i)
    text += (i == 0 ? "" : ", ") + std::to_string(row[i]);
  return text + "]";
}

} // namespace

int main() {
  const Qaplib problem = qaplib();
  const iris::Data data =
      problem.spec.read("formats/qaplib/cases/wrapped-rows/input.txt");
  std::println("size {}", data.get(problem.n));
  for (const auto &[label, matrix] :
       {std::pair{"A", problem.a}, std::pair{"B", problem.b}}) {
    std::println("{}:", label);
    for (const std::span<const std::int64_t> row : data.get(matrix))
      std::println("  {}", list(row));
  }
}
