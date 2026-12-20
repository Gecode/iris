// Copies of values out of the decoded columns into plain JavaScript values,
// which Data, the views and the bulk columns give.
import { integer, unwound } from "./narrowing.js";
import {
  armAt,
  at,
  cellRange,
  inconsistent,
  matrixRows,
  presentFields,
  rangeOf,
  recordAt,
  fieldOf,
  TAG,
  type Cells,
  type Selection,
} from "./navigate.js";
import type { RecordColumn, ValueColumn } from "./transfer.js";

/**
 * A copy of a value with integers as `number`: floats are numbers, exact
 * decimals are integers in their stored units, bigints are integers too,
 * records become objects with their fields in declaration order, a variant
 * becomes the object of its selected arm's record with the arm's tag as
 * `$tag` before the fields, arrays become arrays, matrices become arrays of
 * rows, and an absent optional value becomes `null`, or no property of its
 * record, as in the canonical JSON document.
 */
export type Value = number | boolean | string | null | Value[] | RecordValue;

/**
 * A record as an object from field name to value. The record of a variant's
 * arm has the arm's tag as `$tag`, which is always a string.
 */
export type RecordValue = { [field: string]: Value } & { $tag?: string };

/**
 * A value with integers and bigints as `bigint`, which is always exact, and
 * floats as `number`.
 */
export type BigIntValue =
  | bigint
  | number
  | boolean
  | string
  | null
  | BigIntValue[]
  | BigIntRecordValue;

/** A record with integers as `bigint`, and a variant's arm tag as the string `$tag`. */
export type BigIntRecordValue = { [field: string]: BigIntValue } & { $tag?: string };

export interface ValueOptions {
  /** Return integers as `bigint`, which is always exact. */
  readonly bigint?: boolean;
}

/** A copy with integers as either type, as the accessors' options decide. */
export type Copy = number | bigint | boolean | string | null | Copy[] | RecordCopy;
export interface RecordCopy {
  [field: string]: Copy;
}

/**
 * Copies row `row` of `column`. The recursion is as deep as the schema. An
 * integer that does not fit `number` throws a `Misfit` with its steps.
 */
export function copy(column: ValueColumn, row: number, bigint: boolean): Copy {
  switch (column.kind) {
    case "int":
    case "bigint":
      return integer(at(column.values, row), bigint);
    case "float":
      return at(column.values, row);
    case "bool":
      return at(column.values, row) === 1;
    case "string":
      return at(column.values, row);
    case "array": {
      const { start, end } = rangeOf(column.offsets, row);
      return copyRange(column.element, start, end, bigint);
    }
    case "matrix":
      return copyRows(matrixRows(column, row), bigint);
    case "optional": {
      const { start, end } = rangeOf(column.offsets, row);
      return start === end ? null : copy(column.element, start, bigint);
    }
    case "variant": {
      const { column: record, row: armRow, tag } = armAt(column, row);
      return copyFields(record, armRow, bigint, [[TAG, tag]]);
    }
  }
  return copyRecord(column, row, bigint);
}

/** Copies rows `start` to `end` of `column` into an array. */
export function copyRange(
  column: ValueColumn,
  start: number,
  end: number,
  bigint: boolean,
): Copy[] {
  const items: Copy[] = [];
  let row = start;
  try {
    for (; row < end; row++) {
      items.push(copy(column, row, bigint));
    }
  } catch (error) {
    throw unwound(error, row - start);
  }
  return items;
}

/** Copies row `row` of a record, without its absent fields. */
export function copyRecord(column: RecordColumn, row: number, bigint: boolean): RecordCopy {
  return copyFields(column, row, bigint, []);
}

/** The object of the present fields of row `row` of a record, after `first`. */
function copyFields(
  column: RecordColumn,
  row: number,
  bigint: boolean,
  first: [string, Copy][],
): RecordCopy {
  const entries = first;
  let name = "";
  try {
    for (const field of presentFields(column, row)) {
      name = field.name;
      entries.push([name, copy(field.column, row, bigint)]);
    }
  } catch (error) {
    throw unwound(error, name);
  }
  // fromEntries defines each field, even one named __proto__, as its own property.
  return Object.fromEntries(entries);
}

/** Copies the rows of a matrix into arrays. */
export function copyRows(rows: readonly Cells[], bigint: boolean): Copy[][] {
  const copies: Copy[][] = [];
  let index = 0;
  try {
    for (; index < rows.length; index++) {
      copies.push(copyCells(at(rows, index), bigint));
    }
  } catch (error) {
    throw unwound(error, index);
  }
  return copies;
}

/** Copies the cells of a matrix row. */
export function copyCells(cells: Cells, bigint: boolean): Copy[] {
  const copies: Copy[] = [];
  let index = 0;
  try {
    for (; index < cells.length; index++) {
      copies.push(copyCell(at(cells, index), bigint));
    }
  } catch (error) {
    throw unwound(error, index);
  }
  return copies;
}

function copyCell(cell: bigint | number, bigint: boolean): bigint | number {
  return typeof cell === "bigint" ? integer(cell, bigint) : cell;
}

/** Copies what a path selected. */
export function copySelection(selection: Selection, bigint: boolean): Copy {
  switch (selection.kind) {
    case "value":
      return copy(selection.column, selection.row, bigint);
    case "absent":
      return null;
    case "matrix row":
      return copyCells(
        cellRange(selection.cells, selection.range.start, selection.range.end),
        bigint,
      );
    case "tag":
      return selection.tag;
  }
  return copyCell(selection.value, bigint);
}

/** Copies what `names` reaches from row `row` of `column`, one array per array passed. */
export function projected(
  column: ValueColumn,
  row: number,
  names: readonly string[],
  bigint: boolean,
): Copy {
  if (column.kind === "array") {
    const { start, end } = rangeOf(column.offsets, row);
    const items: Copy[] = [];
    let element = start;
    try {
      for (; element < end; element++) {
        items.push(projected(column.element, element, names, bigint));
      }
    } catch (error) {
      throw unwound(error, element - start);
    }
    return items;
  }
  const [name, ...rest] = names;
  if (name === undefined) {
    return copy(column, row, bigint);
  }
  const record = recordAt(column, row);
  const field = record === undefined ? undefined : fieldOf(record.column, name);
  if (record === undefined || field === undefined) {
    throw inconsistent();
  }
  try {
    return projected(field.column, record.row, rest, bigint);
  } catch (error) {
    throw unwound(error, name);
  }
}
