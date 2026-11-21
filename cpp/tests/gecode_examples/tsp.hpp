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
#include <optional>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>

namespace gecode_examples {

/**
 * Reader spec for TSPLIB files
 *
 * Header keys and sections may come in any order, except that `DIMENSION`,
 * which gives the length of a section, must come before the sections.
 * `COMMENT` lines are skipped. Explicit edge weights may be given in any of
 * the TSPLIB matrix layouts.
 *
 * This is the format library's copy of Gecode's spec: formatted with
 * `iris fmt`, and counting the coordinates with a named repeat, as Iris 0.1
 * reads Gecode's `size(x)` in a check as the size of each coordinate, which
 * fails (Specification appendix C.5).
 */
inline constexpr std::string_view instance_spec = R"(format tsplib

comment "COMMENT"
sections until "EOF" {
  "NAME : {name:rest}" optional
  "TYPE : {type:word}" optional
  "DIMENSION : {n:2..46340}"
  "EDGE_WEIGHT_TYPE : {edge_weight_type:word}" optional
  "EDGE_WEIGHT_FORMAT : {edge_weight_format:word}" optional
  "NODE_COORD_TYPE : {node_coord_type:word}" optional
  "DISPLAY_DATA_TYPE : {display_data_type:word}" optional
  "NODE_COORD_SECTION" optional {
    repeat n as nodes {
      node: int
      x: float
      y: float
    }
  }
  "EDGE_WEIGHT_SECTION" optional {
    if !defined(edge_weight_format) {
      let edge_weight_format = "FULL_MATRIX"
    }
    weight[n][n]: 0..gecode.int_max / n layout edge_weight_format
  }
  "DISPLAY_DATA_SECTION" optional {
    repeat n {
      display_node: int
      display_x: float
      display_y: float
    }
  }
}
if !defined(edge_weight_type) {
  let edge_weight_type = "EXPLICIT"
}

if edge_weight_type == "EXPLICIT" {
  check defined(weight) "no EDGE_WEIGHT_SECTION"
  check size(weight) == n "edge weights do not match DIMENSION"
} else {
  check edge_weight_type == "EUC_2D" ||
    edge_weight_type == "CEIL_2D" ||
    edge_weight_type == "ATT" ||
    edge_weight_type == "GEO"
    "EDGE_WEIGHT_TYPE must be EXPLICIT, EUC_2D, CEIL_2D, ATT, or GEO"
  check defined(x) "no NODE_COORD_SECTION"
  check size(nodes) == n "coordinates do not match DIMENSION"
  check x >= -1e9 && x <= 1e9 && y >= -1e9 && y <= 1e9 "coordinates must be between -1e9 and 1e9"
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
 * Return the value of entry `name`, which the reader spec defines whenever
 * it is used here, though its handle may be undefined: the spec ties the
 * presence of the weights and coordinates to the edge weight type (friction
 * F9 in docs/gecode-7-example-friction.md). Throws std::logic_error if it is
 * undefined, which means that the spec and this code disagree.
 */
template <class T>
T guaranteed(const std::optional<T> &entry, std::string_view name) {
  if (!entry)
    throw std::logic_error("the spec does not define " + std::string(name));
  return *entry;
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
 * that would let the tour cost overflow.
 */
inline Gecode::IntArgs distances(const iris::Data &data,
                                 const std::string &file) {
  // The spec has checked the data.
  const int n = iris::narrow<int>(data.get(tsplib::n));
  // The spec gives the type a default, so it is always defined.
  const std::string_view type = data.get(tsplib::edge_weight_type);
  if (type == "EXPLICIT")
    // The checks require the weights for EXPLICIT, which the handle cannot
    // say.
    return iris::narrow<int>(
        guaranteed(data.get(tsplib::weight), "weight").flat());
  if (type != "EUC_2D")
    throw std::domain_error(std::string(type) + " is not ported");
  const std::span<const double> x = guaranteed(data.get(tsplib::x), "x");
  const std::span<const double> y = guaranteed(data.get(tsplib::y), "y");
  Gecode::IntArgs dist;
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
      dist << static_cast<int>(v);
    }
  return dist;
}

} // namespace gecode_examples
