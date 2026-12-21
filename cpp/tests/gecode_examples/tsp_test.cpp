// The TSP port reads every case of formats/tsplib as the conformance suite
// expects, its distances agree with the data and with distances worked out
// by hand, and distances and weights it cannot pass to Gecode fail.

#include "allocations.hpp"
#include "cases.hpp"
#include "gecode.hpp"
#include "tsp.hpp"

#include <iris/iris.hpp>

#include <cmath>
#include <cstddef>
#include <filesystem>
#include <iostream>
#include <optional>
#include <stdexcept>
#include <string>

namespace {

using cases::check;

/// Check the distances `dist` against untyped access to `data`
void check_distances(const Gecode::IntArgs &dist, const iris::Data &data) {
  const int n = iris::narrow<int>(data["n"].integer());
  check(dist.size() == n * n, "cells");
  if (data["metric"].text() == "EXPLICIT") {
    const iris::IntMatrix weights = data["weights"].int_matrix();
    for (int i = 0; i < n; i++)
      for (int j = 0; j < n; j++)
        check(dist[(i * n) + j] ==
                  weights[cases::to_index(i)][cases::to_index(j)],
              "weight");
    return;
  }
  const iris::Value nodes = data["nodes"];
  for (int i = 0; i < n; i++)
    for (int j = 0; j < n; j++) {
      const iris::Value a = nodes[cases::to_index(i)];
      const iris::Value b = nodes[cases::to_index(j)];
      const double dx = a["x"].number() - b["x"].number();
      const double dy = a["y"].number() - b["y"].number();
      check(dist[(i * n) + j] ==
                (i == j
                     ? 0
                     : gecode_examples::nint(std::sqrt((dx * dx) + (dy * dy)))),
            "distance");
    }
}

/// Check what the port allocates on the global heap for `data`: one access
/// to the library for each handle; for explicit weights a copy as ints,
/// which Gecode's IntArgs copies again, and otherwise a copy of each
/// coordinate column and the distances
void check_costs(const iris::Data &data) {
  const std::size_t access = allocations::access_cost(data, tsplib::n);
  check(access <= 1, "a handle access allocates at most once");
  const std::size_t global = allocations::counted([&] {
                               return gecode_examples::distances(data, "costs");
                             }).global;
  if (data["metric"].text() == "EXPLICIT")
    check(global == (3 * access) + 2, "the allocations of explicit weights");
  else
    check(global == (4 * access) + 3, "the allocations of distances");
}

/// Check that a distance that could let the tour cost overflow fails, as
/// Gecode's example rejects it
void check_too_large() {
  const iris::Data data =
      iris::Spec::parse(gecode_examples::instance_spec)
          .read_text("DIMENSION : 2\nEDGE_WEIGHT_TYPE : EUC_2D\n"
                     "NODE_COORD_SECTION\n1 -1e9 0\n2 1e9 0\nEOF\n");
  try {
    static_cast<void>(gecode_examples::distances(data, "far"));
    check(false, "a distance too large fails");
  } catch (const std::range_error &error) {
    check(std::string(error.what()) == "far: distance too large",
          "the error names the file");
  }
}

/// Check that a weight beyond int fails to narrow with its index among the
/// cells and no path, since a matrix narrows without a handle, and that the
/// read stays intact
void check_beyond_int() {
  const iris::Data data = iris::Spec::parse(gecode_examples::instance_spec)
                              .read_text("DIMENSION : 2\nEDGE_WEIGHT_SECTION\n"
                                         "0 2147483648\n2147483648 0\nEOF\n");
  try {
    static_cast<void>(gecode_examples::distances(data, "heavy"));
    check(false, "a weight beyond int fails");
  } catch (const iris::NarrowingError &error) {
    check(error.value() == 2147483648 && !error.path() &&
              error.indices().size() == 1 && error.indices()[0] == 1,
          "the error names the weight among the cells, and no path");
  }
  check(data["weights"].int_matrix()[0][1] == 2147483648,
        "the read stays intact");
}

/// Check that a value the spec guarantees is returned, and that its
/// absence is an error of the port
void check_guaranteed() {
  check(gecode_examples::guaranteed(std::optional<int>(3), "three") == 3,
        "a present value");
  try {
    static_cast<void>(
        gecode_examples::guaranteed(std::optional<int>(), "nothing"));
    check(false, "an absent value fails");
  } catch (const std::logic_error &error) {
    check(std::string(error.what()) == "the spec does not define nothing",
          "the error names the value");
  }
}

void test() {
  cases::check_spec_copy(gecode_examples::instance_spec, "tsplib");
  cases::CaseTable<Gecode::IntArgs> distances{
      // The corners of a 3 by 4 rectangle and its centre, 2.5 from each
      // corner, which rounds to 3
      {"euc-2d-five", {0, 3, 5, 4, 3, 3, 0, 4, 5, 3, 5, 4, 0,
                       3, 3, 4, 5, 3, 0, 3, 3, 3, 3, 3, 0}},
      // The weights as given
      {"explicit-five", {0, 2, 4, 6, 3, 2, 0, 5, 4, 7, 4, 5, 0,
                         3, 6, 6, 4, 3, 0, 2, 3, 7, 6, 2, 0}},
  };
  int read = 0;
  int rejected = 0;
  for (const std::filesystem::path &dir : cases::case_dirs("tsplib")) {
    const auto result = cases::read_case(gecode_examples::instance_spec, dir);
    cases::check_result(result, dir);
    const Gecode::IntArgs *expected = distances.find(dir.filename().string());
    if (!result) {
      check(expected == nullptr, "a case with distances reads");
      rejected++;
      continue;
    }
    read++;
    const Gecode::IntArgs dist =
        gecode_examples::distances(*result, dir.filename().string());
    check_distances(dist, *result);
    if (allocations::library_counted())
      allocations::check_read(gecode_examples::instance_spec, dir);
    if (allocations::exact_counts())
      check_costs(*result);
    if (expected != nullptr)
      check(dist == *expected, "distances by hand");
  }
  distances.check_all_seen();
  check_too_large();
  check_beyond_int();
  check_guaranteed();
  std::cout << "tsp: " << read << " cases read, " << rejected << " rejected\n";
}

} // namespace

int main() { return cases::run(test); }
