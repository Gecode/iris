/* -*- mode: C++; c-basic-offset: 2; indent-tabs-mode: nil -*- */
/*
 *  Main authors:
 *     Christian Schulte <schulte@gecode.dev>
 *
 *  Copyright:
 *     Christian Schulte, 2007
 *
 *  Bugfixes provided by:
 *     Geoffrey Chu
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
// examples/tsp.cpp at Gecode commit
// 599f977b7855dba2a1a5f67db1892722372067d3.

#pragma once

#include "gecode.hpp"
#include "views/tsplib.hpp"

#include <iris/iris.hpp>

#include <cmath>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

namespace gecode_examples {

/**
 * Reader spec for TSPLIB files: the format library's
 *
 * Header keys and sections may come in any order, except that `DIMENSION`,
 * which gives the length of a section, must come before the sections.
 * `COMMENT` lines are kept. Explicit edge weights may be given in any of
 * the TSPLIB matrix layouts. The weights are required for the metric
 * `EXPLICIT` and the coordinates for the others.
 */
inline constexpr std::string_view instance_spec =
    R"(type Metric = one of "EXPLICIT" | "EUC_2D" | "CEIL_2D" | "ATT" | "GEO"
type Coord = -1e9..1e9
type Packing = layouts {
  "FULL_MATRIX" => full
  "LOWER_ROW" => lower by rows
  "UPPER_ROW" => upper by rows
  "LOWER_COL" => lower by columns
  "UPPER_COL" => upper by columns
  "LOWER_DIAG_ROW" => lower diagonal by rows
  "UPPER_DIAG_ROW" => upper diagonal by rows
  "LOWER_DIAG_COL" => lower diagonal by columns
  "UPPER_DIAG_COL" => upper diagonal by columns
}
sections until "EOF" {
  optional name: "NAME :" rest
  many comments: "COMMENT :" rest
  optional kind: "TYPE :" word
  n: "DIMENSION :" 2..
  metric: "EDGE_WEIGHT_TYPE :" Metric default "EXPLICIT"
  packing: "EDGE_WEIGHT_FORMAT :" Packing default "FULL_MATRIX"
  optional coord_type: "NODE_COORD_TYPE :" word
  optional display_type: "DISPLAY_DATA_TYPE :" word
  required when metric != "EXPLICIT" nodes: after "NODE_COORD_SECTION" keyed n by id from 1 line {
    id: int,
    x: Coord,
    y: Coord
  }
  required when metric == "EXPLICIT" weights: after "EDGE_WEIGHT_SECTION"
    matrix[n, n] 0.. layout packing
  optional display: after "DISPLAY_DATA_SECTION" keyed n by id from 1 line {
    id: int,
    x: float,
    y: float
  }
}
)";

/// Nearest integer as in the TSPLIB documentation
inline long long int nint(double x) {
  // The TSPLIB documentation defines the rounding, which Gecode keeps.
  // NOLINTBEGIN(bugprone-incorrect-roundings)
  return static_cast<long long int>(x + 0.5);
  // NOLINTEND(bugprone-incorrect-roundings)
}

/**
 * Return the value of `entry`, named `name`, which the reader spec requires
 * whenever it is used here, though its handle says it may be absent: the
 * spec ties the presence of the weights and coordinates to the metric with
 * `required when` (friction F9 in docs/gecode-7-example-friction.md).
 * Throws std::logic_error if it is absent, which means that the spec and
 * this code disagree.
 */
template <class T>
T guaranteed(const std::optional<T> &entry, std::string_view name) {
  if (!entry)
    throw std::logic_error("the spec does not define " + std::string(name));
  return *entry;
}

/// Return a copy of the coordinates in `column`, named `name`, which the
/// spec requires, as Gecode copies them into an ArgArray<double>
inline std::vector<double> coordinates(
    const std::optional<iris::Column<double, iris::Presence::Maybe>> &column,
    std::string_view name) {
  const iris::Column<double, iris::Presence::Maybe> values =
      guaranteed(column, name);
  std::vector<double> copy;
  copy.reserve(values.size());
  for (const std::optional<double> value : values)
    copy.push_back(guaranteed(value, name));
  return copy;
}

/**
 * Return the distance matrix, row by row, of the TSPLIB instance in `data`,
 * read with instance_spec from `file`
 *
 * Explicit edge weights are returned as given, and `EUC_2D` distances follow
 * the rounding rule of the TSPLIB documentation. This reduced copy leaves
 * out Gecode's `CEIL_2D`, `ATT` and `GEO` distances, whose arithmetic uses
 * no more of the data, and throws std::domain_error for them. Throws
 * std::range_error, where Gecode throws Instance::Error, for a distance
 * that would let the tour cost overflow, and iris::NarrowingError for a
 * number of nodes or cells, or a weight, that does not fit an int.
 */
inline Gecode::IntArgs distances(const iris::Data &data,
                                 const std::string &file) {
  const int n = iris::narrow<int>(data, tsplib::n);
  // Gecode's arrays have int sizes; Gecode's spec bounded n by 46340.
  const int cells = iris::narrow<int>(std::int64_t{n} * n);
  // The spec gives the metric a default, so it is always defined.
  const std::string_view metric = data.get(tsplib::metric);
  if (metric == "EXPLICIT")
    return iris::narrow<int>(
        guaranteed(data.get(tsplib::weights), "weights").cells());
  if (metric != "EUC_2D")
    throw std::domain_error(std::string(metric) + " is not ported");
  const std::vector<double> x =
      coordinates(data.get(tsplib::nodes_x), "nodes.x");
  const std::vector<double> y =
      coordinates(data.get(tsplib::nodes_y), "nodes.y");
  Gecode::IntArgs dist(cells);
  int next = 0;
  for (std::size_t i = 0; i < x.size(); i++)
    for (std::size_t j = 0; j < x.size(); j++) {
      const double dx = x[i] - x[j];
      const double dy = y[i] - y[j];
      // With coordinates of at most 1e9, all distances are below 1e10
      const long long int v =
          (i == j) ? 0 : nint(std::sqrt((dx * dx) + (dy * dy)));
      // The tour cost adds n distances
      if (v > Gecode::Int::Limits::max / n)
        throw std::range_error(file + ": distance too large");
      dist[next++] = static_cast<int>(v);
    }
  return dist;
}

} // namespace gecode_examples
