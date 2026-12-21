// The SAT port reads every case of formats/dimacs-cnf as the conformance
// suite expects, its clauses agree with the data, and a number of variables
// beyond int fails to narrow with its path.

#include "allocations.hpp"
#include "cases.hpp"
#include "gecode.hpp"
#include "sat.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <cstdint>
#include <filesystem>
#include <iostream>
#include <string>
#include <vector>

namespace {

using cases::check;
using gecode_examples::Clause;
using gecode_examples::Formula;

/// Check `f` against untyped access to `data`
void check_formula(const Formula &f, const iris::Data &data) {
  check(f.variables == data["vars"].integer(), "variables");
  const iris::Value clauses = data["clauses"];
  check(f.clauses.size() == clauses.size(), "clauses");
  for (std::size_t c = 0; c < clauses.size(); c++) {
    Gecode::IntArgs positives;
    Gecode::IntArgs negatives;
    for (std::size_t l = 0; l < clauses[c].size(); l++) {
      const std::int64_t literal = clauses[c][l].integer();
      if (literal > 0)
        positives << iris::narrow<int>(literal - 1);
      else
        negatives << iris::narrow<int>(-literal - 1);
    }
    check(f.clauses[c].positives == positives, "positive variables");
    check(f.clauses[c].negatives == negatives, "negative variables");
  }
}

/// Check that a number of variables beyond int fails with its path, and
/// that the read stays intact
void check_beyond_int() {
  const iris::Data data = iris::Spec::parse(gecode_examples::instance_spec)
                              .read_text("p cnf 2147483648 0\n");
  try {
    static_cast<void>(gecode_examples::formula(data));
    check(false, "a number of variables beyond int fails");
  } catch (const iris::NarrowingError &error) {
    check(error.value() == 2147483648 &&
              error.path() == iris::Path{std::string("vars")},
          "the error names the number and its path");
  }
  check(data["vars"].integer() == 2147483648, "the read stays intact");
}

/// Check what the port allocates on the global heap for `data`: one access
/// to the library for each of its two handles, the clauses, and the
/// variables of each sign of a clause that has some
void check_costs(const iris::Data &data) {
  const std::size_t access = allocations::access_cost(data, dimacs_cnf::vars);
  check(access <= 1, "a handle access allocates at most once");
  const auto [f, global] =
      allocations::counted([&] { return gecode_examples::formula(data); });
  std::size_t variables = 0;
  for (const Clause &clause : f.clauses)
    variables += static_cast<std::size_t>(clause.positives.size() > 0) +
                 static_cast<std::size_t>(clause.negatives.size() > 0);
  check(global == (2 * access) + (f.clauses.empty() ? 0 : 1) + variables,
        "the allocations of the formula");
}

void test() {
  cases::check_spec_copy(gecode_examples::instance_spec, "dimacs-cnf");
  cases::CaseTable<std::vector<Clause>> clauses{
      // 1 -3 2 | the empty clause | 3
      {"clause-across-lines",
       {{.positives = {0, 1}, .negatives = {2}},
        {.positives = {}, .negatives = {}},
        {.positives = {2}, .negatives = {}}}},
      // 1 -2 | 2 3 -1 | -3
      {"three-variables",
       {{.positives = {0}, .negatives = {1}},
        {.positives = {1, 2}, .negatives = {0}},
        {.positives = {}, .negatives = {2}}}},
  };
  int read = 0;
  int rejected = 0;
  for (const std::filesystem::path &dir : cases::case_dirs("dimacs-cnf")) {
    const auto result = cases::read_case(gecode_examples::instance_spec, dir);
    cases::check_result(result, dir);
    const std::vector<Clause> *expected = clauses.find(dir.filename().string());
    if (!result) {
      check(expected == nullptr, "a case with clauses reads");
      rejected++;
      continue;
    }
    read++;
    const Formula f = gecode_examples::formula(*result);
    check_formula(f, *result);
    if (allocations::library_counted())
      allocations::check_read(gecode_examples::instance_spec, dir);
    if (allocations::exact_counts())
      check_costs(*result);
    if (expected != nullptr) {
      check(f.clauses.size() == expected->size(), "clauses by hand");
      for (std::size_t c = 0; c < f.clauses.size() && c < expected->size(); c++)
        check(f.clauses[c].positives == (*expected)[c].positives &&
                  f.clauses[c].negatives == (*expected)[c].negatives,
              "clause by hand");
    }
  }
  clauses.check_all_seen();
  check_beyond_int();
  std::cout << "sat: " << read << " cases read, " << rejected << " rejected\n";
}

} // namespace

int main() { return cases::run(test); }
