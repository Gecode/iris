#include "build_dimacs_col.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <cstdint>
#include <format>
#include <print>
#include <span>
#include <string>
#include <vector>

int main() {
  const DimacsCol graph = dimacs_col();
  const iris::Data data = graph.spec.read(
      "formats/dimacs-col/cases/both-directions-weights/input.txt");
  const std::span<const std::int64_t> u = data.get(graph.u);
  const std::span<const std::int64_t> v = data.get(graph.v);
  std::string edges;
  for (std::size_t edge = 0; edge < u.size(); ++edge)
    edges += std::format(" {}-{}", u[edge], v[edge]);
  std::println("{} nodes, {} edge lines:{}", data.get(graph.nodes), u.size(),
               edges);

  // A node without an n line needs one color.
  const auto nodes = static_cast<std::size_t>(data.get(graph.nodes));
  std::vector<std::int64_t> weights(nodes + 1, 1);
  const std::span<const std::int64_t> node = data.get(graph.node);
  const std::span<const std::int64_t> weight = data.get(graph.weight);
  for (std::size_t line = 0; line < node.size(); ++line)
    weights[static_cast<std::size_t>(node[line])] = weight[line];
  for (std::size_t n = 1; n <= nodes; ++n)
    std::println("node {}: weight {}", n, weights[n]);
}
