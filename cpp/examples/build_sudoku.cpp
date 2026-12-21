#include "build_sudoku.hpp"
#include "print.hpp"

#include <iris/iris.hpp>

#include <print>

int main() {
  iris::build::SpecBuilder b;
  const SudokuHandles puzzle = sudoku(b);
  const iris::Spec spec = b.build();

  const iris::Data data =
      spec.read("formats/sudoku/cases/four-by-four/input.txt");
  const auto n = data.get(puzzle.n);
  std::println("{}x{} grid with {}x{} boxes", n, n, data.get(puzzle.width),
               data.get(puzzle.height));
  for (const auto row : data.get(puzzle.cells))
    std::println("{}", list(row));

  try {
    (void)spec.read("formats/sudoku/cases/bad-box-size/input.txt");
  } catch (const iris::Error &error) {
    print_error(error); // the call site is the check of the box area
  }
}
