#include "build_wcnf.hpp"
#include "print.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <format>
#include <print>
#include <string>
#include <string_view>

int main() {
  iris::build::SpecBuilder b;
  const WcnfHandles maxsat = wcnf(b);
  const iris::Spec spec = b.build();

  for (const char *example :
       {"hard-and-soft", "p-line-top", "top-beyond-64-bits"}) {
    const iris::Data data =
        spec.read(std::format("formats/wcnf/cases/{}/input.txt", example));
    // The tag of the layout that matched. A big integer is its exact digits.
    const std::string_view layout = data.get(maxsat.formula).tag();
    const auto top = data.get(maxsat.legacy.top);
    std::println("{}: {} layout, top {}", example, layout, shown(top));
    if (layout == "legacy") {
      const auto weights = data.get(maxsat.legacy.weight);
      const auto hard = data.get(maxsat.legacy.hard);
      const auto clauses = data.get(maxsat.legacy.literals);
      if (weights && hard && clauses)
        for (std::size_t i = 0; i < clauses->size(); ++i)
          std::println("  {}: weight {}, literals {}",
                       (*hard)[i] == true ? "hard" : "soft",
                       shown((*weights)[i]), shown((*clauses)[i]));
    } else {
      // A hard clause has no weight.
      const auto costs = data.get(maxsat.current.cost);
      const auto weights = data.get(maxsat.current.weight);
      const auto clauses = data.get(maxsat.current.literals);
      if (costs && weights && clauses)
        for (std::size_t i = 0; i < clauses->size(); ++i) {
          const auto cost = (*costs)[i];
          std::println("  {}: weight {}, literals {}",
                       cost ? cost->tag() : "absent", shown((*weights)[i]),
                       shown((*clauses)[i]));
        }
    }
  }

  try {
    (void)spec.read("formats/wcnf/cases/weight-beyond-64-bits/input.txt");
  } catch (const iris::Error &error) {
    print_error(error); // the call site is the reader of a soft weight
  }
}
