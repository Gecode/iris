#pragma once

#include <iris/build.hpp>

#include <cstdint>
#include <string>
#include <tuple>

/// The entries of a capacitated vehicle routing instance. The edge weight
/// type requires the node coordinates or the edge weights, so either can be
/// absent.
struct CvrplibHandles {
  iris::Field<std::string, 0, iris::Presence::Maybe> name;
  iris::Field<std::int64_t> n;
  iris::Field<std::int64_t> capacity;
  iris::Field<std::string> metric;
  iris::Field<std::string> packing;
  iris::Field<std::string, 0, iris::Presence::Maybe> display_type;
  /// The coordinates of each node, in the order of their ids
  iris::Field<double, 1, iris::Presence::Maybe> x;
  iris::Field<double, 1, iris::Presence::Maybe> y;
  /// The full matrix of edge weights, whatever its layout in the file
  iris::Field<iris::Matrix<std::int64_t>, 0, iris::Presence::Maybe> weights;
  /// The demand of each node, in the order of their ids
  iris::Field<std::int64_t, 1> demand;
  /// The depots, numbered from 1
  iris::Field<std::int64_t, 1> depots;
};

/// Writes the section of `arm` that lists `n` points after its label line,
/// one per line as `id x y` with coordinates that `coordinate` reads, placed
/// by their ids from 1. Returns the handles of the x and y coordinates.
template <class Arm, class Coordinate>
auto cvrplib_points(const Arm &arm, const iris::Field<std::int64_t> &n,
                    const Coordinate &coordinate) {
  using namespace iris::build;
  return std::get<1>(arm.after([&](auto r) {
    return r.keyed(n, "id", 1, [&](auto &point) {
      point.field("id").read(int_());
      auto x = point.field("x").read(coordinate);
      auto y = point.field("y").read(coordinate);
      return std::tuple{x, y};
    });
  }));
}

/// Writes a reader of capacitated vehicle routing instances in CVRPLIB into
/// `b`: specification lines in any order, the node coordinates or the edge
/// weights, which the edge weight type requires, the demand of each node and
/// the depots, which have no demand
inline CvrplibHandles cvrplib(iris::build::SpecBuilder &b) {
  using namespace iris::build;
  auto metric_type = b.define_type(
      "Metric", [](auto r) { return r.read(one_of({"EXPLICIT", "EUC_2D"})); });
  auto coord = b.define_type("Coord", [](auto r) {
    return r.read(float_range({.from = -1e9, .to = 1e9}));
  });
  auto packing_type = b.define_type("Packing", [](auto r) {
    return r.read(layouts(
        {{"FULL_MATRIX", Packing::Full}, {"LOWER_ROW", Packing::LowerByRows}}));
  });
  auto sections = b.sections(until("EOF")).arms([&](auto &a) {
    auto name = a.arm("name", {"NAME :"}).optional().read(rest());
    a.arm("comments", {"COMMENT :"}).many().read(rest());
    a.discard({"TYPE :"}).read(one_of({"CVRP"}));
    auto n = a.arm("n", {"DIMENSION :"}).read(range({.from = 2}));
    auto capacity = a.arm("capacity", {"CAPACITY :"}).read(range({.from = 1}));
    auto metric = a.arm("metric", {"EDGE_WEIGHT_TYPE :"}).read(ty(metric_type));
    auto packing = a.arm("packing", {"EDGE_WEIGHT_FORMAT :"})
                       .read_or(ty(packing_type).scalar(), "FULL_MATRIX");
    auto display_type =
        a.arm("display_type", {"DISPLAY_DATA_TYPE :"}).optional().read(word());
    auto nodes = a.arm("nodes", {"NODE_COORD_SECTION"});
    auto [x, y] =
        cvrplib_points(nodes.required_when(metric == "EUC_2D"), n, ty(coord));
    auto weight_section = a.arm("weights", {"EDGE_WEIGHT_SECTION"});
    auto weights =
        weight_section.required_when(metric == "EXPLICIT").after([&](auto r) {
          return r.read(matrix(n, n, range({.from = 0})).layout(packing));
        });
    auto [demands, amount] =
        a.arm("demands", {"DEMAND_SECTION"}).after([&](auto r) {
          return r.keyed(n, "id", 1, [&](auto &d) {
            d.field("id").read(int_());
            return d.field("amount").read(range({.from = 0}));
          });
        });
    auto depots = a.arm("depots", {"DEPOT_SECTION"}).after([&](auto r) {
      return r.until_number(-1).read(range({.from = 1, .to = n}));
    });
    return std::tuple{name, n, capacity, metric,  packing, display_type,
                      x,    y, weights,  demands, amount,  depots};
  });
  auto [name, n, capacity, metric, packing, display_type, x, y, weights,
        demands, amount, depots] = sections;
  auto fits = [&](const auto &d) { return get(d, amount) <= capacity; };
  b.check(over(demands).named("d").all(fits), "demand over capacity");
  b.check(size(depots) > 0 && distinct(depots), "need distinct depots");
  auto has_no_demand = [&](const auto &d) {
    return get(at(demands, d - 1), amount) == 0;
  };
  b.check(over(depots).named("d").all(has_no_demand), "depot has demand");
  return {.name = name,
          .n = n,
          .capacity = capacity,
          .metric = metric,
          .packing = packing,
          .display_type = display_type,
          .x = x,
          .y = y,
          .weights = weights,
          .demand = amount,
          .depots = depots};
}
