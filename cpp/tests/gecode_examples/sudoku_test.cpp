// The sudoku port reads every case of formats/sudoku as the conformance
// suite expects, its givens agree with the data, and it selects the puzzles
// of a file of several as Gecode's examples count them.

#include "allocations.hpp"
#include "cases.hpp"
#include "sudoku.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <filesystem>
#include <iostream>
#include <optional>
#include <stdexcept>
#include <string>
#include <vector>

namespace {

using cases::check;
using cases::to_index;
using gecode_examples::SudokuInstance;

/// The givens of a puzzle as Gecode's model reads them
struct Givens {
  int nn;
  int bw;
  int bh;
  /// Given values, row after row
  std::vector<int> cells;
};

/// Check the givens of `puzzle` against untyped access to `data`
void check_givens(const SudokuInstance &puzzle, const iris::Data &data) {
  check(puzzle.nn == data["n"].integer(), "side");
  check(puzzle.bw == data["width"].integer(), "box width");
  check(puzzle.bh == data["height"].integer(), "box height");
  const iris::Value cells = data["cells"];
  check(puzzle.givens.size() == to_index(puzzle.nn), "rows");
  for (int j = 0; j < puzzle.nn; j++)
    for (int i = 0; i < puzzle.nn; i++)
      check(puzzle.given(i, j) == cells[to_index(j)][to_index(i)].integer(),
            "given");
}

/// Check the givens of `puzzle` against the values `expected`
void check_givens(const SudokuInstance &puzzle, const Givens &expected) {
  check(puzzle.nn == expected.nn && puzzle.bw == expected.bw &&
            puzzle.bh == expected.bh,
        "sizes");
  for (int j = 0; j < puzzle.nn; j++)
    for (int i = 0; i < puzzle.nn; i++)
      check(puzzle.given(i, j) == expected.cells[to_index((j * puzzle.nn) + i)],
            "given by hand");
}

/// Check what the port allocates on the global heap for `data`: one access
/// to the library for each of its four handles, and nothing for the givens,
/// which borrow the data
void check_costs(const iris::Data &data) {
  const std::size_t access = allocations::access_cost(data, sudoku::n);
  check(access <= 1, "a handle access allocates at most once");
  const auto [puzzle, global] =
      allocations::counted([&] { return SudokuInstance(data); });
  check(global == 4 * access, "the allocations of the instance");
  const auto [sum, givens] = allocations::counted([&] {
    int values = 0;
    for (int j = 0; j < puzzle.nn; j++)
      for (int i = 0; i < puzzle.nn; i++)
        values += puzzle.given(i, j);
    return values;
  });
  check(givens == 0, "the givens allocate nothing");
  check(sum >= 0, "the givens are not negative");
}

/// Check that a file with the valid four-by-four puzzle and then the
/// rejected one is two puzzles, the first of which reads like its case and
/// the second fails like its case
void check_two_puzzles() {
  const std::filesystem::path valid = "formats/sudoku/cases/four-by-four";
  const std::filesystem::path rejected = "formats/sudoku/cases/bad-box-size";
  const std::string text = cases::read_file(valid / "input.txt") +
                           cases::read_file(rejected / "input.txt");
  const iris::Spec spec = iris::Spec::parse(gecode_examples::instance_spec);
  check(gecode_examples::count_puzzles(spec, text, "two") == 2, "two puzzles");
  const iris::Catalog catalog = spec.catalog_text(text, "two");
  check(catalog.size() == 2, "the catalog has two puzzles");
  if (catalog.size() == 2) {
    check(!catalog[0].rejection(), "the catalog accepts the first puzzle");
    const std::optional<iris::Error> &rejection = catalog[1].rejection();
    check(rejection.has_value() &&
              rejection->code() == iris::ErrorCode::CheckFailed,
          "the catalog rejects the second puzzle");
  }

  const iris::Data first = gecode_examples::read_puzzle(spec, text, "two", 1);
  cases::check_data(first, valid);
  check_givens(SudokuInstance(first), first);
  try {
    static_cast<void>(gecode_examples::read_puzzle(spec, text, "two", 2));
    check(false, "the second puzzle fails");
  } catch (const iris::Error &error) {
    check(error.code() == iris::ErrorCode::CheckFailed &&
              error.instance() == std::size_t{1} &&
              error.path() == iris::Path{std::string("n")},
          "the second puzzle fails its box check");
  }
  check(cases::throws<std::out_of_range>([&] {
          static_cast<void>(gecode_examples::read_puzzle(spec, text, "two", 0));
        }),
        "puzzle 0 fails");
  const auto unselected = spec.try_read_text(text, "two");
  check(!unselected &&
            unselected.error().code() == iris::ErrorCode::CallSelection,
        "a read of two puzzles needs a selector");
}

/// Check a puzzle whose grid is not symmetric and whose boxes are wider
/// than high, so that a port that swaps rows and columns, or the width and
/// height of a box, fails
void check_asymmetric() {
  const iris::Data data =
      iris::Spec::parse(gecode_examples::instance_spec)
          .read_text("# size=6 box=3x2\n12....\n..3...\n....4.\n5.....\n"
                     "......\n...6..\n");
  const SudokuInstance puzzle(data);
  check_givens(puzzle, data);
  check_givens(puzzle, Givens{.nn = 6,
                              .bw = 3,
                              .bh = 2,
                              .cells = {1, 2, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0,
                                        0, 0, 0, 0, 4, 0, 5, 0, 0, 0, 0, 0,
                                        0, 0, 0, 0, 0, 0, 0, 0, 0, 6, 0, 0}});
}

void test() {
  cases::check_spec_copy(gecode_examples::instance_spec, "sudoku");
  cases::CaseTable<Givens> givens{
      {"four-by-four",
       {.nn = 4,
        .bw = 2,
        .bh = 2,
        .cells = {1, 0, 0, 4, 0, 4, 1, 0, 0, 1, 4, 0, 4, 0, 0, 1}}},
  };
  int read = 0;
  int rejected = 0;
  for (const std::filesystem::path &dir : cases::case_dirs("sudoku")) {
    const auto result = cases::read_case(gecode_examples::instance_spec, dir);
    cases::check_result(result, dir);
    const Givens *expected = givens.find(dir.filename().string());
    if (!result) {
      check(expected == nullptr, "a case with givens reads");
      rejected++;
      continue;
    }
    read++;
    const SudokuInstance puzzle(*result);
    check_givens(puzzle, *result);
    if (allocations::library_counted())
      allocations::check_read(gecode_examples::instance_spec, dir);
    if (allocations::exact_counts())
      check_costs(*result);
    if (expected != nullptr)
      check_givens(puzzle, *expected);
  }
  givens.check_all_seen();
  check_two_puzzles();
  check_asymmetric();
  std::cout << "sudoku: " << read << " cases read, " << rejected
            << " rejected\n";
}

} // namespace

int main() { return cases::run(test); }
