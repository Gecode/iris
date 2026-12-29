#pragma once

#include <iris/build.hpp>

#include <cstdint>
#include <tuple>

/// The nodes, edges and node weights of a graph colouring instance
struct DimacsColHandles {
  iris::Field<std::int64_t> nodes;
  iris::Field<std::int64_t> n;
  iris::Field<std::int64_t, 1> u;
  iris::Field<std::int64_t, 1> v;
  /// The weight of each node, 1 for a node without an `n` line
  iris::Field<std::int64_t, 1> weights;
};

/// Writes a reader of DIMACS graph colouring files into `b`: a `p edge` line
/// with the numbers of nodes and edges, then `e` lines with the two ends of an
/// edge and `n` lines with the weight of a node, in any order
inline DimacsColHandles dimacs_col(iris::build::SpecBuilder &b) {
  using namespace iris::build;
  b.comment({"c"});
  b.ignore_blank_lines();
  auto kind = b.define_type(
      "Kind", [](auto r) { return r.read(one_of({"edge", "edges"})); });
  auto nodes = b.capture("nodes", range({.from = 0}));
  auto n = b.capture("n", range({.from = 0}));
  b.line(pattern("p {} {} {}", discard_capture(ty(kind).scalar()), nodes, n));
  auto node = b.define_type(
      "Node", [&](auto r) { return r.read(range({.from = 1, .to = nodes})); });
  auto lines = b.sections(eof()).arms([&](auto &a) {
    auto [edges, edge] = a.arm("edges", {"e"}).many().block([&](auto &s) {
      auto u = s.field("u").read(ty(node));
      auto v = s.field("v").read(ty(node));
      return std::tuple{u, v};
    });
    auto weight = range({.from = 1});
    auto weights = a.arm("weights", {"n"}).keyed(1, nodes).read_or(weight, 1);
    return std::tuple_cat(std::tuple{edges, weights}, edge);
  });
  auto [edges, weights, u, v] = lines;
  b.check(size(edges) == n, "wrong number of edges");
  return {.nodes = nodes, .n = n, .u = u, .v = v, .weights = weights};
}
