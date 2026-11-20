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

#include "gecode.hpp"
#include "views/sudoku.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <cstdint>
#include <string>
#include <string_view>

namespace gecode_examples {

/**
 * Reader spec for sudoku files
 *
 * The format of the scaled sudoku corpus: a line such as
 * `# size=6 box=3x2`, then the rows of the grid with `.` for blank cells
 * and the symbols `1-9`, `A-Z`, and `0` for the values 1 to 36. A file may
 * contain several puzzles, one after the other; read_puzzle() selects one.
 */
inline constexpr std::string_view instance_spec = R"(format sudoku

instances {
  line "# size={n:1..} box={box_width:1..}x{box_height:1..}"
  cells[n][n]: alphabet "123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0" blank "."

  check box_width * box_height == n "boxes must tile the grid"
  check max(cells) <= n "a value is larger than the size of the grid"
}
)";

/**
 * The sudoku givens of an instance
 *
 * Gecode copies the cells into IntArgs. Here `givens` borrows `data`, which
 * the instance keeps for it.
 */
struct SudokuInstance {
  /// Initialize from the data of `instance`, read with instance_spec
  explicit SudokuInstance(const iris::Data &instance)
      : data(instance), nn(iris::narrow<int>(instance.get(sudoku::n))),
        bw(iris::narrow<int>(instance.get(sudoku::box_width))),
        bh(iris::narrow<int>(instance.get(sudoku::box_height))),
        givens(instance.get(sudoku::cells).flat()) {}

  /// Return the given value of the field in column `i` and row `j`, or 0
  /// for a blank field, as the model reads `givens[j*nn+i]`
  [[nodiscard]] int given(int i, int j) const {
    return iris::narrow<int>(givens.at(j, i));
  }

  /// The data that `givens` borrows
  iris::Data data;
  /// Side of the grid
  int nn;
  /// Width of a box
  int bw;
  /// Height of a box
  int bh;
  /// Given values in row-major order (0 for blank)
  iris::FlatArray<std::int64_t, 2> givens;
};

/// Read puzzle `k`, counted from 1, of the sudoku file `text` from `origin`.
/// Throws iris::Error if the puzzle is rejected.
inline iris::Data read_puzzle(const iris::Spec &spec, std::string_view text,
                              std::string_view origin, std::size_t k) {
  iris::Params params;
  params.set("instance", std::to_string(k));
  return spec.read_text(text, origin, params);
}

/// Return the number of puzzles in the sudoku file `text` from `origin`
inline std::int64_t count_puzzles(const iris::Spec &spec, std::string_view text,
                                  std::string_view origin) {
  return spec.catalog_text(text, origin).integer("instances");
}

} // namespace gecode_examples
