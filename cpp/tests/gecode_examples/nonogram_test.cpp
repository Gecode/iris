// The nonogram port reads every case of formats/nonogram as the conformance
// suite expects, and its specification agrees with the data. The spec
// bounds every number of a board, so none can exceed an int.

#include "allocations.hpp"
#include "cases.hpp"
#include "gecode.hpp"
#include "nonogram.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <filesystem>
#include <iostream>

namespace {

using cases::check;

/// Append the clues of `lines`, from untyped access, to `s` in the layout
/// of a specification
void append_lines(Gecode::IntArgs &s, const iris::Value &lines) {
  for (const iris::Value line : lines) {
    Gecode::IntArgs clues;
    for (const iris::Value clue : line)
      if (const std::int64_t value = clue.integer(); value > 0)
        clues << iris::narrow<int>(value);
    s << clues.size() << clues;
  }
}

/// Return the specification of `data` from untyped access
Gecode::IntArgs untyped_specification(const iris::Data &data) {
  Gecode::IntArgs s;
  s << iris::narrow<int>(data["width"].integer())
    << iris::narrow<int>(data["height"].integer());
  append_lines(s, data["cols"]);
  append_lines(s, data["rows"]);
  return s;
}

/// Check what the port allocates on the global heap for `data`: one access
/// to the library for each of its four handles, and the specification
void check_costs(const iris::Data &data) {
  const std::size_t access = allocations::access_cost(data, nonogram::width);
  check(access <= 1, "a handle access allocates at most once");
  check(allocations::counted([&] {
          return gecode_examples::specification(data);
        }).global == (4 * access) + 1,
        "the allocations of the specification");
}

/// Check a board that is wider than high, with other clues in its rows than
/// in its columns, so that a port that swaps width and height, or rows and
/// columns, fails
void check_not_square() {
  // ###
  // #..
  const iris::Data board = iris::Spec::parse(gecode_examples::instance_spec)
                               .read_text("width 3\nheight 2\nrows\n3\n1\n"
                                          "columns\n2\n1\n1\n");
  const Gecode::IntArgs s = gecode_examples::specification(board);
  check(s == untyped_specification(board), "specification of a wide board");
  // Width 3 and height 2; columns of 2, 1 and 1; rows of 3 and 1.
  check(s == Gecode::IntArgs{3, 2, 1, 2, 1, 1, 1, 1, 1, 3, 1, 1},
        "specification of a wide board by hand");
}

void test() {
  cases::check_spec_copy(gecode_examples::instance_spec, "nonogram");
  // Each line of the X is two clues of 1 but the middle one, one clue of 1.
  const Gecode::IntArgs x_lines{2, 1, 1, 2, 1, 1, 1, 1, 2, 1, 1, 2, 1, 1};
  Gecode::IntArgs x;
  x << 5 << 5 << x_lines << x_lines;
  cases::CaseTable<Gecode::IntArgs> specifications{
      {"columns-alias", x},
      {"five-by-five", x},
  };
  int read = 0;
  int rejected = 0;
  for (const std::filesystem::path &dir : cases::case_dirs("nonogram")) {
    const auto result = cases::read_case(gecode_examples::instance_spec, dir);
    cases::check_result(result, dir);
    const Gecode::IntArgs *expected =
        specifications.find(dir.filename().string());
    if (!result) {
      check(expected == nullptr, "a case with a specification reads");
      rejected++;
      continue;
    }
    read++;
    const Gecode::IntArgs s = gecode_examples::specification(*result);
    check(s == untyped_specification(*result), "specification");
    if (allocations::library_counted())
      allocations::check_read(gecode_examples::instance_spec, dir);
    if (allocations::exact_counts())
      check_costs(*result);
    if (expected != nullptr)
      check(s == *expected, "specification by hand");
  }
  specifications.check_all_seen();
  // A line of 0 has no clues.
  const iris::Data empty = iris::Spec::parse(gecode_examples::instance_spec)
                               .read_text("width 1\nheight 1\nrows\n0\n"
                                          "columns\n1\n");
  check(gecode_examples::specification(empty) == Gecode::IntArgs{1, 1, 1, 1, 0},
        "an empty row");
  check_not_square();
  std::cout << "nonogram: " << read << " cases read, " << rejected
            << " rejected\n";
}

} // namespace

int main() { return cases::run(test); }
