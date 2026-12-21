#include "build_tsptw.hpp"
#include "print.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <print>

int main() {
  iris::build::SpecBuilder b;
  const TsptwHandles tour = tsptw(b);
  const iris::Spec spec = b.build();

  const iris::Data data =
      spec.read("formats/tsptw/cases/three-nodes/input.txt");
  const auto dist = data.get(tour.dist);
  const auto ready = data.get(tour.ready);
  const auto due = data.get(tour.due);
  std::println("{} nodes", dist.rows());
  for (std::size_t node = 0; node < dist.rows(); ++node) {
    std::println("node {}: open {}..{}, distances {}", node, ready[node],
                 due[node], list(dist[node]));
  }

  try {
    (void)spec.read("formats/tsptw/cases/reversed-window/input.txt");
  } catch (const iris::Error &error) {
    print_error(error); // the call site is the check of the window
  }
}
