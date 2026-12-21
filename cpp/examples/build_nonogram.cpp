#include "build_nonogram.hpp"
#include "print.hpp"

#include <iris/iris.hpp>

#include <format>
#include <print>

int main() {
  iris::build::SpecBuilder b;
  const NonogramHandles puzzle = nonogram(b);
  const iris::Spec spec = b.build();

  // The second file gives the width as `columns`, which also heads the column
  // clues.
  for (const char *example : {"five-by-five", "columns-alias"}) {
    const iris::Data data =
        spec.read(std::format("formats/nonogram/cases/{}/input.txt", example));
    std::println("{}: {}x{} board", example, data.get(puzzle.width),
                 data.get(puzzle.height));
    std::println("  rows: {}", list(data.get(puzzle.rows)));
    std::println("  columns: {}", list(data.get(puzzle.cols)));
  }

  try {
    (void)spec.read("formats/nonogram/cases/row-too-wide/input.txt");
  } catch (const iris::Error &error) {
    print_error(error); // the call site is the check that each row fits
  }
}
