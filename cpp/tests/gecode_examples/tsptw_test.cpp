// The TSPTW port reads every case of formats/tsptw as the conformance suite
// expects, and its views and model arguments agree with the data.

#include "cases.hpp"
#include "gecode.hpp"
#include "tsptw.hpp"

#include <iris/iris.hpp>

#include <cstdint>
#include <filesystem>
#include <iostream>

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

/// Check the views of `p` and the arguments `args` of its model against
/// untyped access to `data`
void check_problem(const Problem &p, const ModelArgs &args,
                   const iris::Data &data) {
  check(p.n == data.integer("n"), "n");
  check(p.d.extents()[0] == to_index(p.n) && p.d.extents()[1] == to_index(p.n),
        "extents of d");
  check(args.d.size() == p.n * p.n, "size of d");
  for (int i = 0; i < p.n; i++) {
    for (int j = 0; j < p.n; j++) {
      const std::int64_t time =
          data.integer("dist", {to_index(i), to_index(j)});
      check(p.d.at(i, j) == time, "travel time");
      check(args.d[(i * p.n) + j] == time, "travel time argument");
    }
    check(args.from[i] == data.integer("dist", {0, to_index(i)}),
          "time from the depot");
    check(args.to[i] == data.integer("dist", {to_index(i), 0}),
          "time to the depot");
    check(p.ready[to_index(i)] == data.ints("ready")[to_index(i)], "ready");
    check(p.due[to_index(i)] == data.ints("due")[to_index(i)], "due");
    check(args.ready[i] == data.ints("ready")[to_index(i)], "ready argument");
    check(args.due[i] == data.ints("due")[to_index(i)], "due argument");
  }
}

void test() {
  cases::check_spec_copy(gecode_examples::instance_spec, "tsptw");
  cases::CaseTable<DepotTimes> depot_times{
      // Row 0 and column 0 of the travel times [[0,2,4],[3,0,2],[4,3,0]]
      {"three-nodes",
       {.from = Gecode::IntArgs() << 0 << 2 << 4,
        .to = Gecode::IntArgs() << 0 << 3 << 4}},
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
    if (expected != nullptr) {
      check(args.from == expected->from, "times from the depot");
      check(args.to == expected->to, "times to the depot");
    }
  }
  depot_times.check_all_seen();
  std::cout << "tsptw: " << read << " cases read, " << rejected
            << " rejected\n";
}

} // namespace

int main() { return cases::run(test); }
