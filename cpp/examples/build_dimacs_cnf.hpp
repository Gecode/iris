#pragma once

#include <iris/build.hpp>

#include <cstdint>

/// The number of variables and the clauses of a CNF formula
struct DimacsCnfHandles {
  iris::Field<std::int64_t> vars;
  iris::Field<std::int64_t> n;
  /// Each clause's literals, without the 0 that ends it
  iris::Field<std::int64_t, 2> clauses;
};

/// Writes a reader of DIMACS CNF files into `b`: a `p cnf` line with the
/// numbers of variables and clauses, then the clauses, each a list of
/// literals that ends with 0 and may span lines. A `%` line ends the input.
inline DimacsCnfHandles dimacs_cnf(iris::build::SpecBuilder &b) {
  using namespace iris::build;
  b.comment({"c"});
  b.stop("%");
  auto vars = b.capture("vars", range({.from = 0}));
  auto n = b.capture("n", range({.from = 0}));
  b.line(pattern("p cnf {} {}", vars, n));
  auto literal = range({.from = -vars, .to = vars});
  auto clauses = b.field("clauses").each(n).until_number(0).read(literal);
  return {.vars = vars, .n = n, .clauses = clauses};
}
