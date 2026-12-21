#include "build_cvrplib.hpp"
#include "print.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <format>
#include <print>
#include <string>
#include <vector>

int main() {
  iris::build::SpecBuilder b;
  const CvrplibHandles vrp = cvrplib(b);
  const iris::Spec spec = b.build();

  for (const char *example : {"explicit-four", "six-nodes"}) {
    const iris::Data data =
        spec.read(std::format("formats/cvrplib/cases/{}/input.txt", example));
    std::println("{}: {} nodes, capacity {}", shown(data.get(vrp.name)),
                 data.get(vrp.n), data.get(vrp.capacity));
    std::println("  {}, packing {}", data.get(vrp.metric),
                 data.get(vrp.packing));
    std::println("  display type {}", shown(data.get(vrp.display_type)));
    std::println("  depots {}, demands {}", list(data.get(vrp.depots)),
                 list(data.get(vrp.demand)));
    // The edge weight type requires one of the sections, and the other is
    // absent.
    const auto x = data.get(vrp.x);
    const auto y = data.get(vrp.y);
    if (x && y) {
      std::vector<std::string> points;
      points.reserve(x->size());
      for (std::size_t i = 0; i < x->size(); ++i)
        points.push_back(
            std::format("({}, {})", shown((*x)[i]), shown((*y)[i])));
      std::println("  points {}", list(points));
    } else {
      std::println("  points absent");
    }
    std::println("  weights {}", shown(data.get(vrp.weights)));
  }

  try {
    (void)spec.read("formats/cvrplib/cases/depot-demand/input.txt");
  } catch (const iris::Error &error) {
    print_error(error); // the call site is the check of the depots
  }
}
