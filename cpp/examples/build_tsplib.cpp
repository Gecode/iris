#include "build_tsplib.hpp"
#include "print.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <format>
#include <print>
#include <string>
#include <vector>

int main() {
  iris::build::SpecBuilder b;
  const TsplibHandles tsp = tsplib(b);
  const iris::Spec spec = b.build();

  for (const char *example : {"explicit-five", "euc-2d-five"}) {
    const iris::Data data =
        spec.read(std::format("formats/tsplib/cases/{}/input.txt", example));
    std::println("{}: {} cities", shown(data.get(tsp.name)), data.get(tsp.n));
    std::println("  type {}, node coordinates {}", shown(data.get(tsp.kind)),
                 shown(data.get(tsp.coord_type)));
    std::println("  {}, packing {}", data.get(tsp.metric),
                 data.get(tsp.packing));
    // The edge weight type requires one of the sections, and the other is
    // absent.
    const auto x = data.get(tsp.x);
    const auto y = data.get(tsp.y);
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
    std::println("  weights {}", shown(data.get(tsp.weights)));
    std::println("  display type {}, display x {}",
                 shown(data.get(tsp.display_type)),
                 shown(data.get(tsp.display_x)));
  }

  try {
    (void)spec.read("formats/tsplib/cases/missing-weights/input.txt");
  } catch (const iris::Error &error) {
    print_error(error); // the call site is the arm of the edge weights
  }
}
