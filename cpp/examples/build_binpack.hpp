#pragma once

#include <iris/build.hpp>

#include <cstdint>
#include <string>
#include <tuple>

/// An OR-Library bin packing reader. A file holds several problems, and each
/// is an instance named by its identifier, such as `u120_00`.
struct Binpack {
  iris::Spec spec;
  iris::Field<std::string> name;
  iris::Field<iris::Number> capacity;
  iris::Field<std::int64_t> n_items;
  iris::Field<std::int64_t> best_bins;
  iris::Field<iris::Number, 1> size;
};

inline Binpack binpack() {
  using namespace iris::build;
  SpecBuilder b("binpack");
  auto problems = b.capture("problems", Range{.from = 1});
  b.line(pattern("{}", problems));
  auto handles = b.instances([](auto &i) {
    auto name = i.capture("name", untyped);
    i.line(pattern("{}", name));
    // The triplet files write the capacity and the sizes with one decimal, so
    // both are num: int in the uniform files and float in the triplet files.
    auto capacity = i.capture("capacity", num);
    auto n_items = i.capture("n_items", Range{.from = 1});
    auto best_bins = i.capture("best_bins", Range{.from = 1, .to = n_items});
    i.line(pattern("{} {} {}", capacity, n_items, best_bins));
    auto sizes = i.repeat(n_items, [&](auto &item) {
      auto item_size = item.capture("size", num);
      item.line(pattern("{}", item_size));
      item.check(item_size > 0 && item_size <= capacity,
                 "an item must be larger than 0 and fit in a bin");
      return item_size;
    });
    return std::tuple{name, capacity, n_items, best_bins, sizes};
  });
  auto [name, capacity, n_items, best_bins, sizes] = handles;
  return {b.build(), name, capacity, n_items, best_bins, sizes};
}
