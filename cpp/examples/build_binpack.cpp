#include "build_binpack.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <format>
#include <print>
#include <span>
#include <string>
#include <string_view>
#include <variant>

namespace {

/// `number` as an integer, or as a float with its shortest exact digits
std::string text(const iris::Number &number) {
  return std::visit([](auto value) { return std::format("{}", value); },
                    number);
}

/// `numbers` as `[1, 2, 3]`
std::string list(const iris::Numbers &numbers) {
  return std::visit(
      [](auto row) {
        std::string text = "[";
        for (std::size_t i = 0; i < row.size(); ++i)
          text += std::format("{}{}", i == 0 ? "" : ", ", row[i]);
        return text + "]";
      },
      numbers);
}

} // namespace

int main() {
  using namespace std::string_view_literals;
  const Binpack problem = binpack();
  // A file holds several instances; the parameter instance selects one by
  // its name, and without it the first is read.
  for (const auto &[example, instance] :
       {std::pair{"uniform-by-name"sv, "u8_01"sv},
        std::pair{"triplets"sv, ""sv}}) {
    iris::Params params;
    if (!instance.empty())
      params.set("instance", instance);
    const iris::Data data = problem.spec.read(
        std::format("formats/binpack/cases/{}/input.txt", example), params);
    std::println("{}: {} items, capacity {}, at best {} bins",
                 data.get(problem.name), data.get(problem.n_items),
                 text(data.get(problem.capacity)), data.get(problem.best_bins));
    std::println("  sizes {}", list(data.get(problem.size)));
  }
}
