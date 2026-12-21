#pragma once

#include <iris/build.hpp>

#include <cstdint>
#include <string>

/// The entries of a bin packing problem. Sizes and the capacity are in
/// tenths, as the format gives one decimal place.
struct BinpackHandles {
  iris::Field<std::int64_t> problems;
  iris::Field<std::string> name;
  iris::Field<std::int64_t> capacity;
  iris::Field<std::int64_t> n;
  iris::Field<std::int64_t> best_bins;
  iris::Field<std::int64_t, 1> sizes;
};

/// Writes a reader of OR-Library bin packing files into `b`: the number of
/// problems, then for each its name, a line with the bin capacity, the number
/// of items and the best known number of bins, and one item size per line.
/// The problems are keyed by name.
inline BinpackHandles binpack(iris::build::SpecBuilder &b) {
  using namespace iris::build;
  auto count =
      b.define_type("Count", [](auto r) { return r.read(range({.from = 1})); });
  auto tenths =
      b.define_type("Tenths", [](auto r) { return r.read(decimal(1).gt(0)); });
  auto problems = b.field("problems").line().read(ty(count));
  return b.instances([&](auto &i) {
    i.count(problems);
    auto name = i.field("name").line().read(word());
    auto capacity = i.capture("capacity", ty(tenths).scalar());
    auto n = i.capture("n", ty(count).scalar());
    auto best_bins = i.capture("best_bins", ty(count).scalar());
    i.line(pattern("{} {} {}", capacity, n, best_bins));
    i.check(best_bins <= n, "more bins than items");
    auto sizes = i.field("sizes").each(n).line().read(ty(tenths));
    auto fits = [&](const auto &s) { return s <= capacity; };
    i.check(over(sizes).named("s").all(fits), "item does not fit");
    i.check(sum(sizes) <= best_bins * capacity, "too much for the stated bins");
    i.key(name);
    return BinpackHandles{.problems = problems,
                          .name = name,
                          .capacity = capacity,
                          .n = n,
                          .best_bins = best_bins,
                          .sizes = sizes};
  });
}
