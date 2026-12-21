#pragma once

#include <iris/build.hpp>

#include <cstdint>

/// The size, box shape and cells of a Sudoku puzzle
struct SudokuHandles {
  iris::Field<std::int64_t> n;
  iris::Field<std::int64_t> width;
  iris::Field<std::int64_t> height;
  /// 0 for an empty cell, and otherwise its digit
  iris::Field<std::int64_t, 2> cells;
};

/// Writes a reader of Sudoku puzzles into `b`: instances of a header line
/// with the size and the box shape, then one line of characters per row, `.`
/// for an empty cell and digits and letters for values from 1 to 36
inline SudokuHandles sudoku(iris::build::SpecBuilder &b) {
  using namespace iris::build;
  auto grid_size = b.define_type(
      "Size", [](auto r) { return r.read(range({.from = 1, .to = 36})); });
  return b.instances([&](auto &i) {
    auto n = i.capture("n", ty(grid_size).scalar());
    auto width = i.capture("width", ty(grid_size).scalar());
    auto height = i.capture("height", ty(grid_size).scalar());
    i.line(pattern("# size={} box={}x{}", n, width, height));
    i.check(width * height == n, "wrong box area");
    auto cells = i.field("cells").each(n).line().read(
        chars_of(".123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0").as_indices_from(0));
    i.check(over(cells).named("row").all(
                [&](const auto &row) { return size(row) == n; }),
            "wrong row width");
    i.check(over(cells).named("row").all([&](const auto &row) {
      return over(row).named("cell").all(
          [&](const auto &cell) { return cell <= n; });
    }),
            "digit too large");
    return SudokuHandles{
        .n = n, .width = width, .height = height, .cells = cells};
  });
}
