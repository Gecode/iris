// The sat port reads every case of formats/dimacs-cnf as the conformance
// suite expects, and its clauses agree with the data.

#include "cases.hpp"
#include "gecode.hpp"
#include "sat.hpp"

#include <iris/iris.hpp>

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <filesystem>
#include <initializer_list>
#include <iostream>
#include <vector>

namespace {

using cases::check;
using gecode_examples::Clause;
using gecode_examples::Formula;

/// Whether both clauses have the same variables, in the same order
bool same(const Clause &a, const Clause &b) {
  return a.positives == b.positives && a.negatives == b.negatives;
}

/// Whether both formulas have the same variables and clauses
bool same(const Formula &a, const Formula &b) {
  return a.variables == b.variables &&
         std::ranges::equal(
             a.clauses, b.clauses,
             [](const Clause &x, const Clause &y) { return same(x, y); });
}

/// Return the formula of `data` through untyped access, as Gecode's Sat
/// constructor reads it
Formula untyped_formula(const iris::Data &data) {
  Formula f{.variables = iris::narrow<int>(data.integer("vars")),
            .clauses = {}};
  for (std::size_t c = 0; c < data.size("clause"); c++) {
    Clause clause;
    for (const std::int64_t l : data.ints("clause", {c}))
      if (l > 0)
        clause.positives << iris::narrow<int>(l - 1);
      else
        clause.negatives << iris::narrow<int>(-l - 1);
    f.clauses.push_back(clause);
  }
  return f;
}

/// Return a clause with the variables `positives` and `negatives`
Clause clause(std::initializer_list<int> positives,
              std::initializer_list<int> negatives) {
  Clause c;
  for (const int x : positives)
    c.positives << x;
  for (const int x : negatives)
    c.negatives << x;
  return c;
}

void test() {
  cases::check_spec_copy(gecode_examples::instance_spec, "dimacs-cnf");
  cases::CaseTable<Formula> formulas{
      // The clauses [1,-2], [2,3,-1] and [-3], with variables from 0
      {"three-variables",
       {.variables = 3,
        .clauses = {clause({0}, {1}), clause({1, 2}, {0}), clause({}, {2})}}},
  };
  int read = 0;
  int rejected = 0;
  for (const std::filesystem::path &dir : cases::case_dirs("dimacs-cnf")) {
    const auto result = cases::read_case(gecode_examples::instance_spec, dir);
    cases::check_result(result, dir);
    const Formula *expected = formulas.find(dir.filename().string());
    if (!result) {
      check(expected == nullptr, "a case with a formula reads");
      rejected++;
      continue;
    }
    read++;
    const Formula f = gecode_examples::formula(*result);
    check(same(f, untyped_formula(*result)), "formula");
    if (expected != nullptr)
      check(same(f, *expected), "formula by hand");
  }
  formulas.check_all_seen();
  std::cout << "sat: " << read << " cases read, " << rejected << " rejected\n";
}

} // namespace

int main() { return cases::run(test); }
