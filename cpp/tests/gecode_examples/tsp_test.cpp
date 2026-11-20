// The tsp port reads every case of formats/tsplib as the conformance suite
// expects, and its distances agree with the data.

#include "cases.hpp"
#include "gecode.hpp"
#include "tsp.hpp"

#include <iris/iris.hpp>

#include <filesystem>
#include <iostream>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>

namespace {

using cases::check;
using cases::to_index;
using gecode_examples::to_int;

/// Check `dist` against the explicit weights of `data`, through untyped
/// access
void check_explicit(const Gecode::IntArgs &dist, const iris::Data &data) {
  const int n = to_int(data.integer("n"));
  check(dist.size() == n * n, "size of the distances");
  for (int i = 0; i < n; i++)
    for (int j = 0; j < n; j++)
      check(dist[(i * n) + j] ==
                data.integer("weight", {to_index(i), to_index(j)}),
            "distance");
}

/// Check that a distance whose sum over a tour may overflow is an error of
/// the host, which has no place in the input
void check_too_large() {
  // The distance 1e9 is above Gecode's largest integer divided by 3.
  const std::string_view text = "DIMENSION : 3\nEDGE_WEIGHT_TYPE : EUC_2D\n"
                                "NODE_COORD_SECTION\n1 0 0\n2 1e9 0\n3 0 0\n"
                                "EOF\n";
  const iris::Data data = iris::Spec::parse(gecode_examples::instance_spec)
                              .read_text(text, "far.tsp");
  try {
    (void)gecode_examples::distances(data, "far.tsp");
    check(false, "a distance too large fails");
  } catch (const std::range_error &e) {
    check(std::string_view(e.what()) == "far.tsp: distance too large",
          "the error names the file");
  }
}

/// Check that an entry the spec fails to define is an error of the host
/// that names the entry, since no case of the format can reach it
void check_guaranteed() {
  check(gecode_examples::guaranteed(std::optional<int>(7), "x") == 7,
        "a defined entry");
  try {
    (void)gecode_examples::guaranteed(std::optional<int>(), "x");
    check(false, "an undefined entry fails");
  } catch (const std::logic_error &e) {
    check(std::string_view(e.what()) == "the spec does not define x",
          "the error names the entry");
  }
}

void test() {
  cases::check_spec_copy(gecode_examples::instance_spec, "tsplib");
  cases::CaseTable<Gecode::IntArgs> euclidean{
      // The cities (0,0), (3,0), (3,4), (0,4) and (1.5,2): the sides of the
      // rectangle are 3 and 4, its diagonals 5, and each city is 2.5 from
      // the centre, which nint rounds to 3.
      {"euc-2d-five", Gecode::IntArgs() << 0 << 3 << 5 << 4 << 3 // city 1
                                        << 3 << 0 << 4 << 5 << 3 // city 2
                                        << 5 << 4 << 0 << 3 << 3 // city 3
                                        << 4 << 5 << 3 << 0 << 3 // city 4
                                        << 3 << 3 << 3 << 3 << 0},
  };
  int read = 0;
  int rejected = 0;
  for (const std::filesystem::path &dir : cases::case_dirs("tsplib")) {
    const auto result = cases::read_case(gecode_examples::instance_spec, dir);
    cases::check_result(result, dir);
    const Gecode::IntArgs *expected = euclidean.find(dir.filename().string());
    if (!result) {
      check(expected == nullptr, "a case with distances reads");
      rejected++;
      continue;
    }
    read++;
    const Gecode::IntArgs dist = gecode_examples::distances(
        *result, (dir / "input.txt").generic_string());
    if (result->text("edge_weight_type") == "EXPLICIT")
      check_explicit(dist, *result);
    if (expected != nullptr)
      check(dist == *expected, "distances by hand");
  }
  euclidean.check_all_seen();
  check_too_large();
  check_guaranteed();
  std::cout << "tsp: " << read << " cases read, " << rejected << " rejected\n";
}

} // namespace

int main() { return cases::run(test); }
