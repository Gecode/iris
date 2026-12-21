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

#include <algorithm>
#include <cstdint>
#include <initializer_list>
#include <ranges>
#include <string_view>

namespace gecode_examples {

/**
 * Reader spec for nonogram files: the format library's
 *
 * The `.non` format exported by webpbn.com: keyword lines such as
 * `width 20` and `height 15`, then `rows` and `columns`, each followed by
 * one line of comma-separated clues per row or column, where `0` stands for
 * an empty line. Other keywords (`title`, `by`, `copyright`, `goal`, ...)
 * are ignored.
 */
inline constexpr std::string_view instance_spec = R"(separators ","
type Size = 1..
sections until eof skip other {
  width: "width" | "columns" Size
  height: "height" | "rows" Size
  rows: after "rows" [height] line [] 0..
  cols: after "columns" [width] line [] 0..
}
check height <= 1000000 / width "board too large"
check all(r in rows: size(r) == 1 || (size(r) > 1 && min(r) > 0)) "bad row clues"
check all(c in cols: size(c) == 1 || (size(c) > 1 && min(c) > 0)) "bad column clues"
check all(r in rows: sum(r) + size(r) - 1 <= width) "row does not fit"
check all(c in cols: sum(c) + size(c) - 1 <= height) "column does not fit"
)";

/// The numbers of a row or column, as the handles of the rows and columns
/// give them
using Line = iris::Column<std::int64_t, iris::Presence::Required>;

/// The rows or columns of the board
using Lines = iris::Rows<std::int64_t, 2, iris::Presence::Required>;

/// Return whether `number` of a line is a clue, not the 0 of an empty line
inline bool is_clue(std::int64_t number) { return number > 0; }

/// Return the number of clues of `line`
inline int clue_count(const Line &line) {
  return static_cast<int>(std::ranges::count_if(line, is_clue));
}

/// Return the number of elements that `lines` take in a specification: for
/// each line its number of clues and the clues
inline int specification_size(const Lines &lines) {
  int size = 0;
  for (const Line line : lines)
    size += 1 + clue_count(line);
  return size;
}

/**
 * Return the specification of the nonogram in `data`, read with
 * instance_spec, in the layout of Gecode's built-in specifications: width
 * and height, then for each column and each row the number of clues and the
 * clues
 *
 * The spec bounds the board by a million fields and each line's clues by
 * its length, so every number and the size fit an int.
 */
inline Gecode::IntArgs specification(const iris::Data &data) {
  const Lines cols = data.get(nonogram::cols);
  const Lines rows = data.get(nonogram::rows);
  Gecode::IntArgs s(2 + specification_size(cols) + specification_size(rows));
  int next = 0;
  s[next++] = iris::narrow<int>(data, nonogram::width);
  s[next++] = iris::narrow<int>(data, nonogram::height);
  for (const Lines &lines : {cols, rows})
    for (const Line line : lines) {
      s[next++] = clue_count(line);
      for (const std::int64_t clue : line | std::views::filter(is_clue))
        s[next++] = iris::narrow<int>(clue);
    }
  return s;
}

} // namespace gecode_examples
