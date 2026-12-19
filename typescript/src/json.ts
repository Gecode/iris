// The canonical JSON text of the data of a read, as gecode-iris-core writes it.
import {
  armAt,
  at,
  matrixRows,
  presentFields,
  rangeOf,
  shapeOf,
  TAG,
  type Cells,
} from "./navigate.js";
import type { CellColumn, RecordColumn, ValueColumn } from "./transfer.js";

/** The canonical JSON of row `row` of `column`. */
export function valueJSON(column: ValueColumn, row: number): string {
  const parts: string[] = [];
  writeValue(column, row, parts);
  return parts.join("");
}

/**
 * Appends the canonical JSON of row `row` of `column`, as gecode-iris-core
 * writes it: integers exactly, bigints as strings of their digits, matrices
 * with their shape, which survives zero rows, an absent value as `null`, a
 * record without its absent fields, and a variant as its arm's record after
 * the arm's tag.
 */
function writeValue(column: ValueColumn, row: number, parts: string[]): void {
  switch (column.kind) {
    case "int":
      parts.push(at(column.values, row).toString());
      return;
    case "float":
      parts.push(floatJson(at(column.values, row)));
      return;
    case "bool":
      parts.push(at(column.values, row) === 1 ? "true" : "false");
      return;
    case "string":
      parts.push(JSON.stringify(at(column.values, row)));
      return;
    case "bigint":
      parts.push(`"${at(column.values, row)}"`);
      return;
    case "array": {
      const { start, end } = rangeOf(column.offsets, row);
      parts.push("[");
      for (let element = start; element < end; element++) {
        if (element > start) {
          parts.push(",");
        }
        writeValue(column.element, element, parts);
      }
      parts.push("]");
      return;
    }
    case "matrix": {
      const rows = matrixRows(column, row).map(
        (cells) => `[${cellsJson(cells, column.cells.kind)}]`,
      );
      const [height, width] = shapeOf(column, row);
      parts.push(`{"shape":[${height},${width}],"rows":[${rows.join(",")}]}`);
      return;
    }
    case "optional": {
      const { start, end } = rangeOf(column.offsets, row);
      if (start === end) {
        parts.push("null");
      } else {
        writeValue(column.element, start, parts);
      }
      return;
    }
    case "record":
      parts.push("{");
      writeFields(column, row, parts, true);
      parts.push("}");
      return;
    case "variant": {
      const { column: record, row: armRow, tag } = armAt(column, row);
      parts.push(`{${JSON.stringify(TAG)}:${JSON.stringify(tag)}`);
      writeFields(record, armRow, parts, false);
      parts.push("}");
      return;
    }
  }
}

/** Appends the members of the present fields of a record, after a comma unless `first`. */
function writeFields(column: RecordColumn, row: number, parts: string[], first: boolean): void {
  presentFields(column, row).forEach(({ name, column: field }, index) => {
    parts.push(`${first && index === 0 ? "" : ","}${JSON.stringify(name)}:`);
    writeValue(field, row, parts);
  });
}

/**
 * A finite binary64 value as the shortest decimal that reads back as it,
 * keeping the sign of zero and a fraction on integral values.
 */
function floatJson(value: number): string {
  if (Object.is(value, -0)) {
    return "-0.0";
  }
  const text = String(value);
  return /[.e]/.test(text) ? text : `${text}.0`;
}

/**
 * The canonical JSON of the cells of a matrix row of `kind`, separated by
 * commas: a bigint is a string of its digits.
 */
function cellsJson(cells: Cells, kind: CellColumn["kind"]): string {
  return Array.from(cells, (cell) =>
    typeof cell === "number" ? floatJson(cell) : kind === "bigint" ? `"${cell}"` : `${cell}`,
  ).join(",");
}
