// The JSON of the data of a read, as gecode-iris-core writes it: plain JSON,
// as a value and as text, and canonical JSON text.
import type { RecordValue, Value } from "./copy.js";
import { safeNumber, unwound } from "./narrowing.js";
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

/**
 * How JSON text writes a matrix: plain JSON as its rows, canonical JSON with
 * its shape too, which survives zero rows.
 */
export type Encoding = "plain" | "canonical";

/** The JSON text of row `row` of `column` in `encoding`. */
export function valueJSON(column: ValueColumn, row: number, encoding: Encoding): string {
  const parts: string[] = [];
  writeValue(column, row, encoding, parts);
  return parts.join("");
}

/**
 * The plain JSON value of row `row` of a record, which `JSON.stringify`
 * writes as `valueJSON` writes plain JSON: ints and decimals as `number`,
 * bigints as strings of their digits, matrices as arrays of rows, an absent
 * value as `null`, a record without its absent fields, and a variant as its
 * arm's record after the arm's tag. An int beyond `Number.MAX_SAFE_INTEGER`
 * in magnitude throws a `Misfit` with its steps.
 */
export function plainRecord(column: RecordColumn, row: number): RecordValue {
  return plainFields(column, row, []);
}

function plainValue(column: ValueColumn, row: number): Value {
  switch (column.kind) {
    case "int":
      return safeNumber(at(column.values, row));
    case "bigint":
      return String(at(column.values, row));
    case "float":
      return at(column.values, row);
    case "bool":
      return at(column.values, row) === 1;
    case "string":
      return at(column.values, row);
    case "array": {
      const { start, end } = rangeOf(column.offsets, row);
      return plainItems(end - start, (index) => plainValue(column.element, start + index));
    }
    case "matrix": {
      const rows = matrixRows(column, row);
      const { kind } = column.cells;
      return plainItems(rows.length, (index) => plainCells(at(rows, index), kind));
    }
    case "optional": {
      const { start, end } = rangeOf(column.offsets, row);
      return start === end ? null : plainValue(column.element, start);
    }
    case "variant": {
      const { column: record, row: armRow, tag } = armAt(column, row);
      return plainFields(record, armRow, [[TAG, tag]]);
    }
  }
  return plainRecord(column, row);
}

/** The object of the present fields of row `row` of a record, after `first`. */
function plainFields(column: RecordColumn, row: number, first: [string, Value][]): RecordValue {
  const entries = first;
  let name = "";
  try {
    for (const field of presentFields(column, row)) {
      name = field.name;
      entries.push([name, plainValue(field.column, row)]);
    }
  } catch (error) {
    throw unwound(error, name);
  }
  // fromEntries defines each field, even one named __proto__, as its own property.
  return Object.fromEntries(entries);
}

/** The plain JSON of the cells of a matrix row of `kind`. */
function plainCells(cells: Cells, kind: CellColumn["kind"]): Value[] {
  return plainItems(cells.length, (index) => {
    const cell = at(cells, index);
    if (typeof cell === "number") {
      return cell;
    }
    return kind === "bigint" ? String(cell) : safeNumber(cell);
  });
}

/** The values of `count` items, adding the index of an item that misfits to its steps. */
function plainItems(count: number, item: (index: number) => Value): Value[] {
  const items: Value[] = [];
  let index = 0;
  try {
    for (; index < count; index++) {
      items.push(item(index));
    }
  } catch (error) {
    throw unwound(error, index);
  }
  return items;
}

/**
 * Appends the JSON of row `row` of `column` in `encoding`, as gecode-iris-core
 * writes it: integers exactly, bigints as strings of their digits, matrices
 * as their rows, after their shape in canonical JSON, an absent value as
 * `null`, a record without its absent fields, and a variant as its arm's
 * record after the arm's tag.
 */
function writeValue(column: ValueColumn, row: number, encoding: Encoding, parts: string[]): void {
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
        writeValue(column.element, element, encoding, parts);
      }
      parts.push("]");
      return;
    }
    case "matrix": {
      const rows = matrixRows(column, row).map(
        (cells) => `[${cellsJson(cells, column.cells.kind)}]`,
      );
      if (encoding === "plain") {
        parts.push(`[${rows.join(",")}]`);
        return;
      }
      const [height, width] = shapeOf(column, row);
      parts.push(`{"shape":[${height},${width}],"rows":[${rows.join(",")}]}`);
      return;
    }
    case "optional": {
      const { start, end } = rangeOf(column.offsets, row);
      if (start === end) {
        parts.push("null");
      } else {
        writeValue(column.element, start, encoding, parts);
      }
      return;
    }
    case "record":
      parts.push("{");
      writeFields(column, row, encoding, parts, true);
      parts.push("}");
      return;
    case "variant": {
      const { column: record, row: armRow, tag } = armAt(column, row);
      parts.push(`{${JSON.stringify(TAG)}:${JSON.stringify(tag)}`);
      writeFields(record, armRow, encoding, parts, false);
      parts.push("}");
      return;
    }
  }
}

/** Appends the members of the present fields of a record, after a comma unless `first`. */
function writeFields(
  column: RecordColumn,
  row: number,
  encoding: Encoding,
  parts: string[],
  first: boolean,
): void {
  presentFields(column, row).forEach(({ name, column: field }, index) => {
    parts.push(`${first && index === 0 ? "" : ","}${JSON.stringify(name)}:`);
    writeValue(field, row, encoding, parts);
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
 * The JSON of the cells of a matrix row of `kind`, separated by commas: a
 * bigint is a string of its digits.
 */
function cellsJson(cells: Cells, kind: CellColumn["kind"]): string {
  return Array.from(cells, (cell) =>
    typeof cell === "number" ? floatJson(cell) : kind === "bigint" ? `"${cell}"` : `${cell}`,
  ).join(",");
}
