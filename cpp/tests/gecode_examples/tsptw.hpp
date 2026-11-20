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

#include <cstdint>
#include <span>
#include <string_view>

namespace gecode_examples {

/**
 * Reader spec for TSPTW files
 *
 * The format of López-Ibáñez and Blum's collection: the number of nodes
 * (including the depot), the travel time matrix, and the ready and due time
 * of each node.
 */
inline constexpr std::string_view instance_spec = R"(format tsptw

comment "#"
n: 2..1000
dist[n][n]: 0..gecode.int_max / 2 / n

type time = 0..gecode.int_max / 2
repeat n as nodes {
  each node
  ready: time
  due: time
}

check node.ready <= node.due "the time window of a node is invalid"
check nodes[0].ready == 0 "the depot (node 0) must open at time 0"
)";

/**
 * TSPTW instance
 *
 * Gecode copies the travel times into an IntSharedArray and interleaves the
 * ready and due times into another. Here the views borrow `data`, which the
 * instance keeps for them.
 */
struct Problem {
  /// Initialize from the data of `instance`, read with instance_spec
  explicit Problem(const iris::Data &instance)
      : data(instance), n(iris::narrow<int>(instance.get(tsptw::n))),
        d(instance.get(tsptw::dist).flat()), ready(instance.get(tsptw::ready)),
        due(instance.get(tsptw::due)) {}

  /// The data that the views below borrow
  iris::Data data;
  /// Number of nodes, node 0 is the depot
  int n;
  /// Travel times, row by row
  iris::FlatArray<std::int64_t, 2> d;
  /// Ready time of each node
  std::span<const std::int64_t> ready;
  /// Due time of each node
  std::span<const std::int64_t> due;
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

/// Return the arguments of the model for `p`, as the TSPTW constructor
/// computes them
inline ModelArgs model_args(const Problem &p) {
  ModelArgs args{.d = iris::narrow<int>(p.d),
                 .from = {},
                 .to = {},
                 .ready = iris::narrow<int>(p.ready),
                 .due = iris::narrow<int>(p.due)};
  for (int i = 0; i < p.n; i++) {
    args.from << iris::narrow<int>(p.d.at(0, i));
    args.to << iris::narrow<int>(p.d.at(i, 0));
  }
  return args;
}

} // namespace gecode_examples
