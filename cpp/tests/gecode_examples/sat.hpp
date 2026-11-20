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

#include <cstdint>
#include <span>
#include <string_view>
#include <utility>
#include <vector>

namespace gecode_examples {

/**
 * Reader spec for DIMACS CNF files
 *
 * This is the format library's copy of Gecode's spec, formatted with
 * `iris fmt`, which puts one space before each comment.
 */
inline constexpr std::string_view instance_spec = R"(format dimacs-cnf

comment "c"
stop "%" # SATLIB files end with "%" and "0"
line "p cnf {vars:0..gecode.int_max} {clauses:0..}"
repeat clauses {
  list clause: -vars..vars until 0 # the terminating 0 is not stored
}
)";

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

/// Return the formula of `data`, read with instance_spec, as the Sat
/// constructor posts it. The spec's range keeps every literal within an int.
inline Formula formula(const iris::Data &data) {
  Formula f{.variables = iris::narrow<int>(data.get(dimacs_cnf::vars)),
            .clauses = {}};
  for (const std::span<const std::int64_t> literals :
       data.get(dimacs_cnf::clause)) {
    Clause c;
    for (const std::int64_t l : literals)
      if (l > 0)
        c.positives << iris::narrow<int>(l - 1);
      else
        c.negatives << iris::narrow<int>(-l - 1);
    f.clauses.push_back(std::move(c));
  }
  return f;
}

} // namespace gecode_examples
