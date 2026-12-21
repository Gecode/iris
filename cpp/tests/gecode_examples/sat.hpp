/* -*- mode: C++; c-basic-offset: 2; indent-tabs-mode: nil -*- */
/*
 *  Main authors:
 *     Raphael Reischuk <reischuk@cs.uni-sb.de>
 *     Guido Tack <tack@gecode.dev>
 *
 *  Contributing authors:
 *     Mikael Zayenz Lagerkvist <lagerkvist@gecode.dev>
 *
 *  Copyright:
 *     Raphael Reischuk, 2008
 *     Guido Tack, 2008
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
// examples/sat.cpp at Gecode commit
// 599f977b7855dba2a1a5f67db1892722372067d3.

#pragma once

#include "gecode.hpp"
#include "views/dimacs_cnf.hpp"

#include <iris/iris.hpp>

#include <algorithm>
#include <cstdint>
#include <ranges>
#include <string_view>
#include <vector>

namespace gecode_examples {

/// Reader spec for DIMACS CNF files: the format library's
inline constexpr std::string_view instance_spec = R"(comment "c"
stop "%"
line "p cnf {vars:0..} {n:0..}"
clauses: [n] [until 0] -vars..vars
)";

/// The literals of a clause, as the handle of the clauses gives them
using Literals = iris::Column<std::int64_t, iris::Presence::Required>;

/// The clauses of a formula, as their handle gives them
using Clauses = iris::Rows<std::int64_t, 2, iris::Presence::Required>;

/// The variables of a clause, numbered from 0, by the sign of their literal
struct Clause {
  /// Variables of positive literals
  Gecode::IntArgs positives;
  /// Variables of negative literals
  Gecode::IntArgs negatives;
};

/// A formula in conjunctive normal form
struct Formula {
  /// Number of variables
  int variables;
  /// The clauses
  std::vector<Clause> clauses;
};

/// Return whether `literal` is positive
inline bool is_positive(std::int64_t literal) { return literal > 0; }

/// Return whether `literal` is negative
inline bool is_negative(std::int64_t literal) { return literal < 0; }

/**
 * Return the variables, numbered from 0, of the literals of `literals` that
 * `sign` selects
 *
 * The spec bounds every literal by the number of variables, so once that
 * number fits an int, so does every variable.
 */
inline Gecode::IntArgs variables(const Literals &literals,
                                 bool (*sign)(std::int64_t)) {
  Gecode::IntArgs x(iris::narrow<int>(
      static_cast<std::int64_t>(std::ranges::count_if(literals, sign))));
  int next = 0;
  for (const std::int64_t l : literals | std::views::filter(sign))
    x[next++] = iris::narrow<int>((l > 0 ? l : -l) - 1);
  return x;
}

/// Return the formula of `data`, read with instance_spec, as the Sat
/// constructor posts it. Throws iris::NarrowingError, with the path `vars`,
/// for a number of variables that does not fit an int.
inline Formula formula(const iris::Data &data) {
  const Clauses clauses = data.get(dimacs_cnf::clauses);
  Formula f{.variables = iris::narrow<int>(data, dimacs_cnf::vars),
            .clauses = {}};
  f.clauses.reserve(clauses.size());
  for (const Literals literals : clauses)
    f.clauses.push_back({.positives = variables(literals, is_positive),
                         .negatives = variables(literals, is_negative)});
  return f;
}

} // namespace gecode_examples
