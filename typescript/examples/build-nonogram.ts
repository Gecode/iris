import { readFileSync } from "node:fs";
import {
  eof,
  lit,
  min,
  over,
  range,
  size,
  spec,
  sum,
  ty,
  type Field,
  type SpecBuilder,
} from "gecode-iris/build";

/** The clue lines of a board: one line of comma-separated clues per row or column. */
type Clues = Field<"int", 2, "required">;

/** Each line of `clues` is a single clue, which may be 0, or several positive ones. */
function wellFormed(clues: Clues, binder: string) {
  return over(clues)
    .named(binder)
    .all((line) =>
      size(line)
        .eq(1)
        .or(size(line).gt(1).and(min(line).gt(0))),
    );
}

/** Each line of `clues`, with one blank between its blocks, fits in `length` cells. */
function fits(clues: Clues, binder: string, length: Field<"int", 0, "required">) {
  return over(clues)
    .named(binder)
    .all((line) => sum(line).plus(size(line)).minus(1).le(length));
}

/**
 * Reads a nonogram in the format of Simon Tatham's puzzles and the Web
 * Paint-by-Number archive: sections for the width and height, then the clues
 * of the rows and of the columns, one line of comma-separated clues each.
 * Other sections, such as a title, are skipped.
 */
export function nonogram(b: SpecBuilder) {
  b.separators(",");
  const sizeType = b.defineType("Size", (r) => r.read(range(1)));
  const board = b.sections(eof(), { skipOther: true }, (s) => {
    const width = s.arm("width", ["width", "columns"]).read(ty(sizeType));
    const height = s.arm("height", ["height", "rows"]).read(ty(sizeType));
    const rows = s.arm("rows", ["rows"]).after((r) => r.each(height).line().open().read(range(0)));
    const cols = s
      .arm("cols", ["columns"])
      .after((r) => r.each(width).line().open().read(range(0)));
    return { width, height, rows, cols };
  });
  const { width, height, rows, cols } = board;
  b.check(height.le(lit(1000000).div(width)), "board too large");
  b.check(wellFormed(rows, "r"), "bad row clues");
  b.check(wellFormed(cols, "c"), "bad column clues");
  b.check(fits(rows, "r", width), "row does not fit");
  b.check(fits(cols, "c", height), "column does not fit");
  return board;
}

if (import.meta.main) {
  const [puzzle, { width, height, rows, cols }] = spec(nonogram);
  for (const example of ["five-by-five", "columns-alias"]) {
    const path = `formats/nonogram/cases/${example}/input.txt`;
    const data = puzzle.read(readFileSync(path), path);
    console.log(`${example}: ${data.get(width)}x${data.get(height)} board`);
    console.log(
      `  rows ${data
        .get(rows)
        .map((line) => line.join(","))
        .join(" ")}`,
    );
    console.log(
      `  columns ${data
        .get(cols)
        .map((line) => line.join(","))
        .join(" ")}`,
    );
  }
}
