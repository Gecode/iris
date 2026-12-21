#pragma once

#include <iris/build.hpp>

#include <cstdint>
#include <tuple>

/// The board size and the clues of a nonogram
struct NonogramHandles {
  iris::Field<std::int64_t> width;
  iris::Field<std::int64_t> height;
  /// The clues of each row, a single 0 for an empty row
  iris::Field<std::int64_t, 2> rows;
  /// The clues of each column, a single 0 for an empty column
  iris::Field<std::int64_t, 2> cols;
};

/// Writes a reader of nonograms into `b`: labelled sections in any order with
/// the width, also labelled `columns`, the height, also labelled `rows`, and
/// one line of comma-separated clues per row and per column
inline NonogramHandles nonogram(iris::build::SpecBuilder &b) {
  using namespace iris::build;
  b.separators(",");
  auto size_type =
      b.define_type("Size", [](auto r) { return r.read(range({.from = 1})); });
  auto board = b.sections(eof()).skip_other().arms([&](auto &a) {
    auto width = a.arm("width", {"width", "columns"}).read(ty(size_type));
    auto height = a.arm("height", {"height", "rows"}).read(ty(size_type));
    auto rows = a.arm("rows", {"rows"}).after([&](auto r) {
      return r.each(height).line().open().read(range({.from = 0}));
    });
    auto cols = a.arm("cols", {"columns"}).after([&](auto r) {
      return r.each(width).line().open().read(range({.from = 0}));
    });
    return std::tuple{width, height, rows, cols};
  });
  auto [width, height, rows, cols] = board;
  b.check(height <= lit(1000000) / width, "board too large");
  // A line's clues are a single 0, or positive.
  const auto clues_are_valid = [](const auto &clues) {
    return size(clues) == 1 || (size(clues) > 1 && min(clues) > 0);
  };
  b.check(over(rows).named("r").all(clues_are_valid), "bad row clues");
  b.check(over(cols).named("c").all(clues_are_valid), "bad column clues");
  // Clues need a gap between them.
  const auto fits_in = [](const auto &length) {
    return [length](const auto &clues) {
      return sum(clues) + size(clues) - 1 <= length;
    };
  };
  b.check(over(rows).named("r").all(fits_in(width)), "row does not fit");
  b.check(over(cols).named("c").all(fits_in(height)), "column does not fit");
  return {.width = width, .height = height, .rows = rows, .cols = cols};
}
