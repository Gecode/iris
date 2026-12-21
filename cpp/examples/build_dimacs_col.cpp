#include "build_dimacs_col.hpp"
#include "print.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <format>
#include <print>
#include <string>
#include <vector>

int main() {
  iris::build::SpecBuilder b;
  const DimacsColHandles graph = dimacs_col(b);
  const iris::Spec spec = b.build();

  const iris::Data data =
      spec.read("formats/dimacs-col/cases/both-directions-weights/input.txt");
  const auto u = data.get(graph.u);
  const auto v = data.get(graph.v);
  std::vector<std::string> edges;
  edges.reserve(u.size());
  for (std::size_t i = 0; i < u.size(); ++i)
    edges.push_back(std::format("({}, {})", u[i], v[i]));
  std::println("{} nodes, {} edge lines", data.get(graph.nodes), edges.size());
  std::println("edges: {}", list(edges));
  // Node 3 has no `n` line, so it has the default weight.
  for (std::size_t node = 1; const auto weight : data.get(graph.weights))
    std::println("node {}: weight {}", node++, weight);

  try {
    (void)spec.read("formats/dimacs-col/cases/repeated-node-line/input.txt");
  } catch (const iris::Error &error) {
    print_error(error); // the call site is the reader of the weights
  }
}
