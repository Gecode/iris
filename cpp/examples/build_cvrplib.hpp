#pragma once

#include <iris/build.hpp>

#include <cstdint>
#include <string>
#include <tuple>

/// A CVRPLIB reader for the capacitated vehicle routing problem: the vehicle
/// capacity, the demand of each node, the depots, and either an explicit
/// distance matrix or node coordinates
struct Cvrplib {
  iris::Spec spec;
  iris::Field<std::string, 0, iris::Presence::Maybe> name;
  iris::Field<std::int64_t> n;
  iris::Field<std::int64_t> capacity;
  iris::Field<std::string> edge_weight_type;
  iris::Field<std::int64_t, 2, iris::Presence::Maybe> weight;
  iris::Field<double, 1, iris::Presence::Maybe> x;
  iris::Field<double, 1, iris::Presence::Maybe> y;
  iris::Field<std::int64_t, 1> demand;
  iris::Field<std::int64_t, 1> depot;
};

inline Cvrplib cvrplib() {
  using namespace iris::build;
  SpecBuilder b("cvrplib");
  auto name = b.optional_capture("name", rest);
  auto comment = b.optional_capture("comment", rest);
  auto n = b.capture("n", Range{.from = 2, .to = 46340});
  auto capacity = b.capture("capacity", Range{.from = 1});
  auto edge_weight_type = b.capture("edge_weight_type", word);
  auto edge_weight_format = b.optional_capture("edge_weight_format", word);
  auto display_data_type = b.optional_capture("display_data_type", word);
  auto sections = b.sections({.until = "EOF"}, [&](auto &s) {
    s.optional_arm(pattern("NAME : {}", name));
    s.optional_arm(pattern("COMMENT : {}", comment));
    s.arm("TYPE : CVRP");
    s.arm(pattern("DIMENSION : {}", n));
    s.arm(pattern("CAPACITY : {}", capacity));
    s.arm(pattern("EDGE_WEIGHT_TYPE : {}", edge_weight_type));
    s.optional_arm(pattern("EDGE_WEIGHT_FORMAT : {}", edge_weight_format));
    s.optional_arm(pattern("DISPLAY_DATA_TYPE : {}", display_data_type));
    auto [x, y] = s.optional_arm("NODE_COORD_SECTION", [&](auto &a) {
      return a.repeat(n, [&](auto &node) {
        node.as_name("nodes");
        node.index(1);
        return std::tuple{node.read("x", float_), node.read("y", float_)};
      });
    });
    auto weight = s.optional_arm("EDGE_WEIGHT_SECTION", [&](auto &a) {
      a.if_(!defined(edge_weight_format),
            [&](auto &t) { t.set(edge_weight_format, "FULL_MATRIX"); });
      auto bound = host::int_max / n;
      return a.read("weight",
                    Range{.from = 0, .to = bound}.dim(n).dim(n).layout(
                        edge_weight_format));
    });
    auto [demands, demand] = s.arm("DEMAND_SECTION", [&](auto &a) {
      return a.repeat(n, [&](auto &node) {
        node.as_name("demands");
        node.index(1);
        return std::tuple{node.record(), node.read("demand", Range{.from = 0})};
      });
    });
    auto depot = s.arm("DEPOT_SECTION", [&](auto &a) {
      return a.list("depot", Range{.from = 1, .to = n}.until(-1));
    });
    return std::tuple{x, y, weight, demands, demand, depot};
  });
  auto [x, y, weight, demands, demand, depot] = sections;

  b.if_(edge_weight_type == "EXPLICIT", [&](auto &t) {
     t.check(defined(weight), "EXPLICIT needs an EDGE_WEIGHT_SECTION");
   }).else_([&](auto &e) {
    e.check(edge_weight_type == "EUC_2D",
            "EDGE_WEIGHT_TYPE must be EXPLICIT or EUC_2D");
    e.check(defined(x), "EUC_2D needs a NODE_COORD_SECTION");
    e.check(x >= -1e9 && x <= 1e9 && y >= -1e9 && y <= 1e9,
            "coordinates must be between -1e9 and 1e9");
  });
  b.check(demand <= capacity, "a demand exceeds CAPACITY");
  b.check(size(depot) >= 1, "DEPOT_SECTION lists no depot");
  b.check(distinct(depot), "DEPOT_SECTION lists a depot twice");
  b.check(all(over(depot).named("d"),
              [&](const auto &d) {
                return demands.list()[d - 1].get(demand) == 0;
              }),
          "a depot must have demand 0");
  return {b.build(), name, n, capacity, edge_weight_type,
          weight,    x,    y, demand,   depot};
}
