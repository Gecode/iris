#include "build_wcnf.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <cstdint>
#include <format>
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
  const Wcnf problem = wcnf();
  for (const auto &[example, variant] :
       {std::pair{"hard-and-soft", "2022"}, std::pair{"p-line-top", "2021"}}) {
    iris::Params params;
    params.set("variant", variant);
    const iris::Data data = problem.spec.read(
        std::format("formats/wcnf/cases/{}/input.txt", example), params);
    std::println("variant {}:", variant);
    const auto clauses = data.get(problem.clause);
    const auto hard = data.get(problem.hard);
    if (clauses && hard) {
      for (std::size_t i = 0; i < clauses->size(); ++i) {
        std::println("  {} {}", (*hard)[i] == 1 ? "hard" : "soft",
                     list((*clauses)[i]));
      }
    }
    if (const auto weight = data.get(problem.weight))
      std::println("  weights {}", list(*weight));
  }
}
