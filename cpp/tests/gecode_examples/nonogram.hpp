/* -*- mode: C++; c-basic-offset: 2; indent-tabs-mode: nil -*- */
/*
 *  Main authors:
 *     Mikael Zayenz Lagerkvist <lagerkvist@gecode.dev>
 *
 *  Copyright:
 *     Mikael Zayenz Lagerkvist, 2005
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
// examples/nonogram.cpp at Gecode commit
// 599f977b7855dba2a1a5f67db1892722372067d3.

#pragma once

#include "gecode.hpp"
#include "views/nonogram.hpp"

#include <iris/iris.hpp>

#include <cstdint>
#include <span>
#include <string_view>

namespace gecode_examples {

/**
 * Reader spec for nonogram files
 *
 * The `.non` format exported by webpbn.com: keyword lines such as
 * `width 20` and `height 15`, then `rows` and `columns`, each followed by
 * one line of comma-separated clues per row or column, where `0` stands for
 * an empty line. Other keywords (`title`, `by`, `copyright`, `goal`, ...)
 * are ignored.
 *
 * This is the format library's copy of Gecode's spec: formatted with
 * `iris fmt`, and counting rows and columns with named repeats, as Iris 0.1
 * rejects Gecode's `size(row)` in a check (Specification appendix C.5).
 */
inline constexpr std::string_view instance_spec = R"(format nonogram

separators ","
sections skip other {
  "width {width:1..}"
  "height {height:1..}"
  "rows" {
    repeat height as rows {
      list row: 0.. until eol
    }
  }
  "columns" {
    repeat width as cols {
      list col: 0.. until eol
    }
  }
}

check height <= 1000000 / width "the board must have at most a million fields"
check size(rows) == height && size(cols) == width
  "the numbers of rows and columns differ from the board size"
check count(row) <= 1 || min(row) > 0 "a 0 must be the only clue of its row"
check count(col) <= 1 || min(col) > 0 "a 0 must be the only clue of its column"
check sum(row) + count(row) - 1 <= width "the clues of a row do not fit into the width of the board"
check sum(col) + count(col) - 1 <= height
  "the clues of a column do not fit into the height of the board"
)";

/// Append to `spec`, for each line of clues of `lines`, its number of clues
/// and the clues, leaving out the 0 of an empty line
inline void append_lines(Gecode::IntArgs &spec,
                         iris::Array<std::int64_t, 2> lines) {
  for (const std::span<const std::int64_t> line : lines) {
    Gecode::IntArgs clues;
    for (const std::int64_t c : line)
      if (c > 0)
        clues << iris::narrow<int>(c);
    spec << clues.size() << clues;
  }
}

/**
 * Return the specification of the nonogram in `data`, read with
 * instance_spec, in the layout of Gecode's built-in specifications: width
 * and height, then for each column and each row the number of clues and the
 * clues. The checks keep the clues within an int.
 */
inline Gecode::IntArgs specification(const iris::Data &data) {
  Gecode::IntArgs s;
  s << iris::narrow<int>(data.get(nonogram::width))
    << iris::narrow<int>(data.get(nonogram::height));
  append_lines(s, data.get(nonogram::col));
  append_lines(s, data.get(nonogram::row));
  return s;
}

} // namespace gecode_examples
