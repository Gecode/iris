/* -*- mode: C++; c-basic-offset: 2; indent-tabs-mode: nil -*- */
/*
 *  Main author:
 *     Mikael Zayenz Lagerkvist <lagerkvist@gecode.dev>
 *
 *  Copyright:
 *     Mikael Zayenz Lagerkvist, 2026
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
// examples/tsptw.cpp at Gecode commit
// 599f977b7855dba2a1a5f67db1892722372067d3.

#pragma once

#include "gecode.hpp"
#include "views/tsptw.hpp"

#include <iris/iris.hpp>

#include <string_view>
#include <utility>

namespace gecode_examples {

/**
 * Reader spec for TSPTW files: the format library's
 *
 * The format of López-Ibáñez and Blum's collection: the number of nodes
 * (including the depot), the travel time matrix, and the ready and due time
 * of each node.
 */
inline constexpr std::string_view instance_spec = R"(comment "#"
n: 2..1000
dist: matrix[n, n] 0..
type Time = 0..
nodes: [n] line {
  ready: Time
  due: Time
  check ready <= due at due "window closes before it opens"
}
check nodes[0].ready == 0 "depot must open at zero"
)";

/**
 * TSPTW instance
 *
 * Gecode copies the travel times into an IntSharedArray and interleaves the
 * ready and due times into another. Here the matrix borrows `data`, which
 * the instance keeps for it, and the times stay in the data's records.
 */
struct Problem {
  /// Initialize from the data of `instance`, read with instance_spec
  explicit Problem(const iris::Data &instance)
      : data(instance), n(iris::narrow<int>(instance, tsptw::n)),
        d(instance.get(tsptw::dist)) {}

  /// The data that `d` borrows, with the ready and due times
  iris::Data data;
  /// Number of nodes, node 0 is the depot
  int n;
  /// Travel times
  iris::IntMatrix d;
};

/// The arguments that the TSPTW model posts its constraints with
struct ModelArgs {
  /// Travel times, row by row
  Gecode::IntArgs d;
  /// Travel time from the depot to each node
  Gecode::IntArgs from;
  /// Travel time from each node to the depot
  Gecode::IntArgs to;
  /// Ready time of each node
  Gecode::IntArgs ready;
  /// Due time of each node
  Gecode::IntArgs due;
};

/**
 * Return the arguments of the model for `p`, as the TSPTW constructor
 * computes them
 *
 * Throws iris::NarrowingError for a number that does not fit an int: with
 * its path for a time, and with its position among the cells, row after
 * row, for a travel time, since a matrix narrows without a handle.
 */
inline ModelArgs model_args(const Problem &p) {
  Gecode::IntArgs d = iris::narrow<int>(p.d.cells());
  Gecode::IntArgs from(p.n);
  Gecode::IntArgs to(p.n);
  for (int i = 0; i < p.n; i++) {
    from[i] = d[i];
    to[i] = d[i * p.n];
  }
  return {.d = std::move(d),
          .from = std::move(from),
          .to = std::move(to),
          .ready = iris::narrow<int>(p.data, tsptw::nodes_ready),
          .due = iris::narrow<int>(p.data, tsptw::nodes_due)};
}

} // namespace gecode_examples
