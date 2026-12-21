#pragma once

#include <iris/build.hpp>

#include <cstdint>
#include <tuple>

/// The distances and time windows of a travelling salesman problem with time
/// windows
struct TsptwHandles {
  iris::Field<std::int64_t> n;
  iris::Field<iris::Matrix<std::int64_t>> dist;
  iris::Field<std::int64_t, 1> ready;
  iris::Field<std::int64_t, 1> due;
};

/// Writes a reader of TSPTW files into `b`: the number of nodes, their
/// distance matrix, and one line per node with the time its window opens and
/// the time it closes. The depot, node 0, opens at time 0.
inline TsptwHandles tsptw(iris::build::SpecBuilder &b) {
  using namespace iris::build;
  b.comment({"#"});
  auto n = b.field("n").read(range({.from = 2, .to = 1000}));
  auto dist = b.field("dist").read(matrix(n, n, range({.from = 0})));
  auto time =
      b.define_type("Time", [](auto r) { return r.read(range({.from = 0})); });
  auto [nodes, window] = b.field("nodes").each(n).line().block([&](auto &s) {
    auto ready = s.field("ready").read(ty(time));
    auto due = s.field("due").read(ty(time));
    s.check_at(ready <= due, due, "window closes before it opens");
    return std::tuple{ready, due};
  });
  auto [ready, due] = window;
  b.check(get(at(nodes, 0), ready) == 0, "depot must open at zero");
  return {.n = n, .dist = dist, .ready = ready, .due = due};
}
