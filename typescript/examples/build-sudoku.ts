import { readFileSync } from "node:fs";
import { charsOf, over, p, range, size, spec, ty, type SpecBuilder } from "gecode-iris/build";

/**
 * Reads Sudoku puzzles: per instance a header line with the grid size and
 * the box shape, then one line per row of the grid, where "." is an empty
 * cell, 0, and the digits and letters are the values 1 to 36.
 */
export function sudoku(b: SpecBuilder) {
  const sizeType = b.defineType("Size", (r) => r.read(range(1).to(36)));
  return b.instances((i) => {
    const n = i.capture("n", ty(sizeType).scalar());
    const width = i.capture("width", ty(sizeType).scalar());
    const height = i.capture("height", ty(sizeType).scalar());
    i.line(p`# size=${n} box=${width}x${height}`);
    i.check(width.times(height).eq(n), "wrong box area");
    const cells = i
      .field("cells")
      .each(n)
      .line()
      .read(charsOf(".123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0").asIndicesFrom(0));
    i.check(
      over(cells)
        .named("row")
        .all((row) => size(row).eq(n)),
      "wrong row width",
    );
    i.check(
      over(cells)
        .named("row")
        .all((row) =>
          over(row)
            .named("cell")
            .all((cell) => cell.le(n)),
        ),
      "digit too large",
    );
    return { n, width, height, cells };
  });
}

if (import.meta.main) {
  const [puzzle, { n, width, height, cells }] = spec(sudoku);
  const path = "formats/sudoku/cases/four-by-four/input.txt";
  const data = puzzle.read(readFileSync(path), path);
  console.log(
    `${data.get(n)}x${data.get(n)} grid with ${data.get(width)}x${data.get(height)} boxes`,
  );
  for (const row of data.get(cells)) {
    console.log(row.join(" "));
  }
}
