// The TSPTW port reads every case of formats/tsptw as the conformance suite
// expects, its matrix and model arguments agree with the data, and numbers
// beyond int fail to narrow with their place.

#include "allocations.hpp"
#include "cases.hpp"
#include "gecode.hpp"
#include "tsptw.hpp"

#include <iris/iris.hpp>

#include <array>
#include <cstddef>
#include <cstdint>
#include <filesystem>
#include <iostream>
#include <string>

namespace {

using cases::check;
using cases::to_index;
using gecode_examples::ModelArgs;
using gecode_examples::Problem;

/// The travel times from and to the depot
struct DepotTimes {
  Gecode::IntArgs from;
  Gecode::IntArgs to;
};

/// Check the matrix of `p` and the arguments `args` of its model against
/// untyped access to `data`
void check_problem(const Problem &p, const ModelArgs &args,
                   const iris::Data &data) {
  check(p.n == data["n"].integer(), "n");
  const iris::IntMatrix dist = data["dist"].int_matrix();
  check(p.d.rows() == to_index(p.n) && p.d.columns() == to_index(p.n),
        "shape of d");
  check(args.d.size() == p.n * p.n, "size of d");
  const iris::Value nodes = data["nodes"];
  for (int i = 0; i < p.n; i++) {
    for (int j = 0; j < p.n; j++) {
      const std::int64_t time = dist[to_index(i)][to_index(j)];
      check(p.d[to_index(i)][to_index(j)] == time, "travel time");
      check(args.d[(i * p.n) + j] == time, "travel time argument");
    }
    check(args.from[i] == dist[0][to_index(i)], "time from the depot");
    check(args.to[i] == dist[to_index(i)][0], "time to the depot");
    check(args.ready[i] == nodes[to_index(i)]["ready"].integer(),
          "ready argument");
    check(args.due[i] == nodes[to_index(i)]["due"].integer(), "due argument");
  }
}

/// Check that a time beyond int fails to narrow with its path, and a travel
/// time beyond int with its index among the cells and no path, since a
/// matrix narrows without a handle. Both reads stay intact.
void check_beyond_int() {
  const iris::Spec spec = iris::Spec::parse(gecode_examples::instance_spec);
  const iris::Data late = spec.read_text("2\n0 1\n1 0\n0 9\n0 2147483648\n");
  try {
    static_cast<void>(gecode_examples::model_args(Problem(late)));
    check(false, "a time beyond int fails");
  } catch (const iris::NarrowingError &error) {
    const iris::Path path{std::string("nodes"), std::size_t{1},
                          std::string("due")};
    check(error.value() == 2147483648 && error.path() == path,
          "the error names the time and its path");
  }
  check(late["nodes"][1]["due"].integer() == 2147483648,
        "the read stays intact");

  const iris::Data far = spec.read_text("2\n0 1\n2147483648 0\n0 9\n0 9\n");
  try {
    static_cast<void>(gecode_examples::model_args(Problem(far)));
    check(false, "a travel time beyond int fails");
  } catch (const iris::NarrowingError &error) {
    check(error.value() == 2147483648 && !error.path() &&
              error.indices().size() == 1 && error.indices()[0] == 2,
          "the error names the travel time among the cells, and no path");
  }
  check(far["dist"].int_matrix()[1][0] == 2147483648, "the read stays intact");
}

/// Check what the port allocates on the global heap for `data`: nothing for
/// its accesses to the library through its handles, so nothing for the
/// instance; and for the model arguments, a copy of the travel times as
/// ints, which Gecode's IntArgs copies again, the times from and to the
/// depot, and the ready and due times as ints, which IntArgs copies again
void check_costs(const iris::Data &data) {
  const std::size_t access = allocations::access_cost(data, tsptw::n);
  check(access == 0, "a handle access allocates nothing");
  const auto [p, global] = allocations::counted([&] { return Problem(data); });
  check(global == 0, "the instance allocates nothing");
  check(allocations::counted([&] {
          return gecode_examples::model_args(p);
        }).global == 8,
        "the allocations of the model arguments");
}

void test() {
  cases::check_spec_copy(gecode_examples::instance_spec, "tsptw");
  cases::CaseTable<DepotTimes> depot_times{
      // Row 0 and column 0 of the travel times [[0,2,4],[3,0,2],[4,3,0]]
      {"three-nodes", {.from = {0, 2, 4}, .to = {0, 3, 4}}},
  };
  int read = 0;
  int rejected = 0;
  for (const std::filesystem::path &dir : cases::case_dirs("tsptw")) {
    const auto result = cases::read_case(gecode_examples::instance_spec, dir);
    cases::check_result(result, dir);
    const DepotTimes *expected = depot_times.find(dir.filename().string());
    if (!result) {
      check(expected == nullptr, "a case with depot times reads");
      rejected++;
      continue;
    }
    read++;
    const Problem p(*result);
    const ModelArgs args = gecode_examples::model_args(p);
    check_problem(p, args, *result);
    if (allocations::library_counted())
      allocations::check_read(gecode_examples::instance_spec, dir);
    if (allocations::exact_counts())
      check_costs(*result);
    if (expected != nullptr) {
      check(args.from == expected->from, "times from the depot");
      check(args.to == expected->to, "times to the depot");
    }
  }
  depot_times.check_all_seen();
  check_beyond_int();
  std::cout << "tsptw: " << read << " cases read, " << rejected
            << " rejected\n";
}

} // namespace

int main() { return cases::run(test); }
