#pragma once

#include <iris/build.hpp>

#include <cstdint>
#include <tuple>

/// A DIMACS graph coloring reader: the numbers of nodes and edges, the edges,
/// and the weights of the multicoloring node lines
struct DimacsCol {
  iris::Spec spec;
  iris::Field<std::int64_t> nodes;
  iris::Field<std::int64_t, 1> u;
  iris::Field<std::int64_t, 1> v;
  iris::Field<std::int64_t, 1> node;
  iris::Field<std::int64_t, 1> weight;
};

inline DimacsCol dimacs_col() {
  using namespace iris::build;
  SpecBuilder b("dimacs-col");
  b.comment("c"); // comment lines may come anywhere, also among the edges
  auto problem_format = b.capture("format", untyped);
  auto nodes = b.capture("nodes", Range{.from = 0});
  auto edges = b.capture("edges", Range{.from = 0});
  b.line(pattern("p {} {} {}", problem_format, nodes, edges));
  b.check(problem_format == "edge" || problem_format == "edges",
          "the problem line must be p edge or p edges");
  // One line per edge; files that list each edge in both directions count
  // both lines, and self-loops and repeated edges are kept as read.
  auto [u, v] = b.repeat(edges, [&](auto &edge) {
    auto from = edge.capture("u", Range{.from = 1, .to = nodes});
    auto to = edge.capture("v", Range{.from = 1, .to = nodes});
    edge.line(pattern("e {} {}", from, to));
    return std::tuple{from, to};
  });
  // Multicoloring files end with node lines: node needs weight colors, and a
  // node without a line needs one.
  auto [node, weight] = b.repeat_until_eof([&](auto &line) {
    auto line_node = line.capture("node", Range{.from = 1, .to = nodes});
    auto line_weight = line.capture("weight", Range{.from = 1});
    line.line(pattern("n {} {}", line_node, line_weight));
    return std::tuple{line_node, line_weight};
  });
  // A check would lift node to one record, where distinct always holds, so
  // the whole column is tested outside the check.
  b.if_(!distinct(node), [](auto &t) { t.check(0, "a node has two n lines"); });
  return {b.build(), nodes, u, v, node, weight};
}
