// The sudoku port reads every case of formats/sudoku as the conformance
// suite expects, its givens agree with the data, and it selects and counts
// the puzzles of a file that holds several.

#include "cases.hpp"
#include "sudoku.hpp"

#include <iris/iris.hpp>

#include <filesystem>
#include <iostream>
#include <string>

namespace {

using cases::check;
using cases::to_index;
using gecode_examples::SudokuInstance;

/// Check the fields of `si` against untyped access to `data`
void check_instance(const SudokuInstance &si, const iris::Data &data) {
  check(si.nn == data.integer("n"), "side");
  check(si.bw == data.integer("box_width"), "box width");
  check(si.bh == data.integer("box_height"), "box height");
  check(data.size("cells") == to_index(si.nn), "rows");
  for (int j = 0; j < si.nn; j++) {
    check(data.size("cells", {to_index(j)}) == to_index(si.nn), "columns");
    // Field (i, j) of the model is column i of row j.
    for (int i = 0; i < si.nn; i++)
      check(si.given(i, j) == data.integer("cells", {to_index(j), to_index(i)}),
            "given");
  }
}

/// Check that read_puzzle() and count_puzzles() select and count the
/// puzzles of a file that holds the input of `four-by-four` and then that of
/// `bad-box-size`. No case holds several puzzles, and adding one would
/// change the case counts that the repository checks.
void check_puzzles() {
  const std::filesystem::path cases_dir = "formats/sudoku/cases";
  const std::filesystem::path valid = cases_dir / "four-by-four";
  const std::filesystem::path invalid = cases_dir / "bad-box-size";
  const std::string text = cases::read_file(valid / "input.txt") +
                           cases::read_file(invalid / "input.txt");
  const std::string_view origin = "puzzles.txt";
  const iris::Spec spec = iris::Spec::parse(gecode_examples::instance_spec);

  // Puzzle 1 reads as the valid case does.
  cases::check_data(gecode_examples::read_puzzle(spec, text, origin, 1), valid);

  // Puzzle 2 fails as the invalid case does, at its place in the file.
  const auto alone = cases::read_case(gecode_examples::instance_spec, invalid);
  check(!alone.has_value(), "the invalid case fails");
  try {
    (void)gecode_examples::read_puzzle(spec, text, origin, 2);
    check(false, "puzzle 2 fails");
  } catch (const iris::Error &error) {
    check(!alone && (error.code() == alone.error().code()) &&
              (error.message() == alone.error().message()),
          "puzzle 2 fails as the invalid case");
    check(error.context() == "instance [2]", "the context names puzzle 2");
  }

  // Without a selector, the reader cannot choose.
  const auto unselected = spec.try_read_text(text, origin);
  check(!unselected &&
            unselected.error().code() == iris::ErrorCode::InstanceSelection,
        "a file of several puzzles needs a selector");

  // The catalog counts both puzzles and names the failure of the second,
  // which is the message of the check without its "check failed: ".
  check(gecode_examples::count_puzzles(spec, text, origin) == 2, "count");
  const iris::Data catalog = spec.catalog_text(text, origin);
  const auto failed = catalog.get(iris::catalog::failed);
  check(failed && failed->size() == 2 && (*failed)[0].empty() &&
            (*failed)[1] == "boxes must tile the grid",
        "failures");
}

void test() {
  cases::check_spec_copy(gecode_examples::instance_spec, "sudoku");
  int read = 0;
  int rejected = 0;
  for (const std::filesystem::path &dir : cases::case_dirs("sudoku")) {
    const auto result = cases::read_case(gecode_examples::instance_spec, dir);
    cases::check_result(result, dir);
    if (!result) {
      rejected++;
      continue;
    }
    read++;
    check_instance(SudokuInstance(*result), *result);
  }
  check_puzzles();
  std::cout << "sudoku: " << read << " cases read, " << rejected
            << " rejected, and a file of two puzzles\n";
}

} // namespace

int main() { return cases::run(test); }
