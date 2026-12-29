#pragma once

#include <iris/build.hpp>

#include <cstdint>
#include <string>
#include <tuple>

/// The entries of a symmetric travelling salesman instance. The edge weight
/// type requires the node coordinates or the edge weights, so either can be
/// absent.
struct TsplibHandles {
  iris::Field<std::string, 0, iris::Presence::Maybe> name;
  iris::Field<std::string, 1> comments;
  iris::Field<std::string, 0, iris::Presence::Maybe> kind;
  iris::Field<std::int64_t> n;
  iris::Field<std::string> metric;
  iris::Field<std::string> packing;
  iris::Field<std::string, 0, iris::Presence::Maybe> coord_type;
  iris::Field<std::string, 0, iris::Presence::Maybe> display_type;
  /// The coordinates of each node, in the order of their ids
  iris::Field<double, 1, iris::Presence::Maybe> x;
  iris::Field<double, 1, iris::Presence::Maybe> y;
  /// The full matrix of edge weights, whatever its layout in the file
  iris::Field<iris::Matrix<std::int64_t>, 0, iris::Presence::Maybe> weights;
  /// The coordinates to draw each node at
  iris::Field<double, 1, iris::Presence::Maybe> display_x;
  iris::Field<double, 1, iris::Presence::Maybe> display_y;
};

/// Writes the section of `arm` that lists `n` points after its label line,
/// one per line as `id x y` with coordinates that `coordinate` reads, placed
/// by their ids from 1. Returns the handles of the x and y coordinates.
template <class Arm, class Coordinate>
auto tsplib_points(const Arm &arm, const iris::Field<std::int64_t> &n,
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

/// Writes a reader of symmetric travelling salesman instances in TSPLIB into
/// `b`: specification lines in any order, then the node coordinates or the
/// edge weights, which the edge weight type requires, in one of nine matrix
/// layouts
inline TsplibHandles tsplib(iris::build::SpecBuilder &b) {
  using namespace iris::build;
  auto metric_type = b.define_type("Metric", [](auto r) {
    return r.read(one_of({"EXPLICIT", "EUC_2D", "CEIL_2D", "ATT", "GEO"}));
  });
  auto coord = b.define_type("Coord", [](auto r) {
    return r.read(float_range({.from = -1e9, .to = 1e9}));
  });
  auto packing_type = b.define_type("Packing", [](auto r) {
    return r.read(
        layouts({{"FULL_MATRIX", Packing::Full},
                 {"LOWER_ROW", Packing::LowerByRows},
                 {"UPPER_ROW", Packing::UpperByRows},
                 {"LOWER_COL", Packing::LowerByColumns},
                 {"UPPER_COL", Packing::UpperByColumns},
                 {"LOWER_DIAG_ROW", Packing::LowerDiagonalByRows},
                 {"UPPER_DIAG_ROW", Packing::UpperDiagonalByRows},
                 {"LOWER_DIAG_COL", Packing::LowerDiagonalByColumns},
                 {"UPPER_DIAG_COL", Packing::UpperDiagonalByColumns}}));
  });
  return b.sections(until("EOF")).arms([&](auto &a) {
    auto name = a.arm("name", {"NAME :"}).optional().read(rest());
    auto comments = a.arm("comments", {"COMMENT :"}).many().read(rest());
    auto kind = a.arm("kind", {"TYPE :"}).optional().read(word());
    auto n = a.arm("n", {"DIMENSION :"}).read(range({.from = 2}));
    auto metric = a.arm("metric", {"EDGE_WEIGHT_TYPE :"})
                      .read_or(ty(metric_type).scalar(), "EXPLICIT");
    auto packing = a.arm("packing", {"EDGE_WEIGHT_FORMAT :"})
                       .read_or(ty(packing_type).scalar(), "FULL_MATRIX");
    auto coord_type =
        a.arm("coord_type", {"NODE_COORD_TYPE :"}).optional().read(word());
    auto display_type =
        a.arm("display_type", {"DISPLAY_DATA_TYPE :"}).optional().read(word());
    auto nodes = a.arm("nodes", {"NODE_COORD_SECTION"});
    auto [x, y] =
        tsplib_points(nodes.required_when(metric != "EXPLICIT"), n, ty(coord));
    auto weight_section = a.arm("weights", {"EDGE_WEIGHT_SECTION"});
    auto weights =
        weight_section.required_when(metric == "EXPLICIT").after([&](auto r) {
          return r.read(matrix(n, n, range({.from = 0})).layout(packing));
        });
    auto display = a.arm("display", {"DISPLAY_DATA_SECTION"}).optional();
    auto [display_x, display_y] = tsplib_points(display, n, float_());
    return TsplibHandles{.name = name,
                         .comments = comments,
                         .kind = kind,
                         .n = n,
                         .metric = metric,
                         .packing = packing,
                         .coord_type = coord_type,
                         .display_type = display_type,
                         .x = x,
                         .y = y,
                         .weights = weights,
                         .display_x = display_x,
                         .display_y = display_y};
  });
}
