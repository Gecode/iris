/* -*- mode: C++; c-basic-offset: 2; indent-tabs-mode: nil -*- */
/*
 *  Main authors:
 *     Mikael Zayenz Lagerkvist <lagerkvist@gecode.dev>
 *     Guido Tack <tack@gecode.dev>
 *     Christian Schulte <schulte@gecode.dev>
 *
 *  Copyright:
 *     Mikael Zayenz Lagerkvist, 2005
 *     Guido Tack, 2005
 *     Christian Schulte, 2005
 *
 *  This file is part of Gecode, the generic constraint
 *  development environment:
 *     http://www.gecode.dev
 *
 *  Permission is hereby granted, free of charge, to any person obtaining
 *  a copy of this software and associated documentation files (the
 *  "Software"), to deal in the Software without restriction, including
 *  without limitation the rights to use, copy, modify, merge, publish,
 *  distribute, sublicense, and/or sell copies of the Software, and to
 *  permit persons to whom the Software is furnished to do so, subject to
 *  the following conditions:
 *
 *  The above copyright notice and this permission notice shall be
 *  included in all copies or substantial portions of the Software.
 *
 *  THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
 *  EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
 *  MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
 *  NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE
 *  LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
 *  OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION
 *  WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
 *
 */

// Reduced to its instance reading and ported to the Iris C++ API from
// examples/sudoku-instances.hh and examples/sudoku.cpp at Gecode commit
// 599f977b7855dba2a1a5f67db1892722372067d3.

#pragma once

#include "views/sudoku.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <cstdint>
#include <stdexcept>
#include <string_view>

namespace gecode_examples {

/**
 * Reader spec for sudoku files: the format library's
 *
 * The format of the scaled sudoku corpus: a line such as
 * `# size=6 box=3x2`, then the rows of the grid with `.` for blank cells
 * and the symbols `1-9`, `A-Z`, and `0` for the values 1 to 36. A file may
 * contain several puzzles, one after the other; read_puzzle() selects one.
 */
inline constexpr std::string_view instance_spec = R"(type Size = 1..36
instances {
  line "# size={n:Size} box={width:Size}x{height:Size}"
  check width * height == n "wrong box area"
  cells: [n] line chars ".123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0" as indices from 0
  check all(row in cells: size(row) == n) "wrong row width"
  check all(row in cells: all(cell in row: cell <= n)) "digit too large"
}
)";

/**
 * The sudoku givens of an instance
 *
 * Gecode copies the cells into IntArgs. Here `givens` borrows `data`, which
 * the instance keeps for it. The spec bounds every number by 36.
 */
struct SudokuInstance {
  /// Initialize from the data of `instance`, read with instance_spec
  explicit SudokuInstance(const iris::Data &instance)
      : data(instance), nn(iris::narrow<int>(instance, sudoku::n)),
        bw(iris::narrow<int>(instance, sudoku::width)),
        bh(iris::narrow<int>(instance, sudoku::height)),
        givens(instance.get(sudoku::cells)) {}

  /// Return the given value of the field in column `i` and row `j`, or 0
  /// for a blank field, as the model reads `givens[j*nn+i]`
  [[nodiscard]] int given(int i, int j) const {
    return iris::narrow<int>(
        givens[static_cast<std::size_t>(j)][static_cast<std::size_t>(i)]);
  }

  /// The data that `givens` borrows
  iris::Data data;
  /// Side of the grid
  int nn;
  /// Width of a box
  int bw;
  /// Height of a box
  int bh;
  /// Given values by row (0 for blank)
  iris::Rows<std::int64_t, 2, iris::Presence::Required> givens;
};

/// Read puzzle `k`, counted from 1 as Gecode counts instances, of the
/// sudoku file `text` from `origin`. Throws iris::Error if the puzzle is
/// rejected, and std::out_of_range for puzzle 0.
inline iris::Data read_puzzle(const iris::Spec &spec, std::string_view text,
                              std::string_view origin, std::size_t k) {
  if (k == 0)
    throw std::out_of_range("puzzles are counted from 1");
  return spec.read_text(text, iris::Selector::index(k - 1), origin);
}

/// Return the number of puzzles in the sudoku file `text` from `origin`
inline std::size_t count_puzzles(const iris::Spec &spec, std::string_view text,
                                 std::string_view origin) {
  return spec.catalog_text(text, origin).size();
}

} // namespace gecode_examples
