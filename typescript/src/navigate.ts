// Navigation through the decoded columns of a read, which Data, the views and
// the bulk columns share: rows of records, arms, arrays and matrices, paths
// of field names and indices, and projections.
import type {
  CellColumn,
  FieldColumn,
  MatrixColumn,
  RecordColumn,
  ValueColumn,
  VariantColumn,
} from "./transfer.js";

/** A field name, or an index into an array or the rows and cells of a matrix. */
export type PathStep = string | number;

/**
 * The steps from the root record to a value, such as
 * `["jobs", 0, "steps", 1, "duration"]`. A negative index counts from the
 * end, as for `Array.prototype.at`.
 */
export type Path = readonly PathStep[];

/** The property of a variant's copy and view, and the path step, that hold its arm's tag. */
export const TAG = "$tag";

/**
 * What a path selects: a value of the data, an absent optional value, a
 * row or cell of a matrix, an integer as `bigint` or a float as `number`, or
 * the tag of a variant's selected arm.
 */
export type Selection =
  | { readonly kind: "value"; readonly column: ValueColumn; readonly row: number }
  | { readonly kind: "absent" }
  | { readonly kind: "matrix row"; readonly cells: CellColumn; readonly range: Range }
  | { readonly kind: "cell"; readonly value: bigint | number }
  | { readonly kind: "tag"; readonly tag: string };

/** One row of a matrix: its integer, float or bigint cells. */
export type Cells = ArrayLike<bigint | number>;

/** A selection and the path that reached it, with every index counted from the start. */
export interface Selected {
  readonly selection: Selection;
  readonly path: PathStep[];
}

/**
 * Follows `path` from row `row` of `column`, which `prefix` reaches from the
 * root, naming the steps taken in each error.
 */
export function select(column: ValueColumn, row: number, path: Path, prefix: Path): Selected {
  let selection: Selection = { kind: "value", column, row };
  const resolved = [...prefix];
  let where = pathText(prefix);
  for (const step of path) {
    if (selection.kind === "absent") {
      throw new RangeError(`${where}: the value is absent`);
    }
    where += typeof step === "number" ? `[${step}]` : where === "" ? step : `.${step}`;
    selection = take(selection, step, where, resolved);
  }
  return { selection, path: resolved };
}

/**
 * The selection one step below `selection`, which is not absent; `where`
 * names the path so far, and the step is appended to `resolved`.
 */
function take(
  selection: Selection,
  step: PathStep,
  where: string,
  resolved: PathStep[],
): Selection {
  if (typeof step === "string") {
    const record =
      selection.kind === "value" ? recordAt(selection.column, selection.row) : undefined;
    if (selection.kind !== "value" || record === undefined) {
      throw new TypeError(`${where}: expected a record`);
    }
    const { column } = selection;
    if (column.kind === "variant" && step === TAG) {
      return { kind: "tag", tag: armAt(column, selection.row).tag };
    }
    const field = fieldOf(record.column, step);
    if (field === undefined) {
      const declared =
        column.kind === "variant" &&
        column.arms.some((arm) => fieldOf(arm.record, step) !== undefined);
      throw new RangeError(
        `${where}: ${declared ? "the field belongs to an arm that is not selected" : "no such field"}`,
      );
    }
    resolved.push(step);
    return valueAt(field.column, record.row);
  }
  if (!Number.isSafeInteger(step)) {
    throw new TypeError(`${where}: path steps are field names or integer indices`);
  }
  if (selection.kind === "matrix row") {
    const { start, end } = selection.range;
    const index = resolve(step, end - start, where);
    resolved.push(index);
    return { kind: "cell", value: cellAt(selection.cells, start + index) };
  }
  if (selection.kind === "value" && selection.column.kind === "array") {
    const { offsets, element } = selection.column;
    const { start, end } = rangeOf(offsets, selection.row);
    const index = resolve(step, end - start, where);
    resolved.push(index);
    return valueAt(element, start + index);
  }
  if (selection.kind === "value" && selection.column.kind === "matrix") {
    const index = resolve(step, shapeOf(selection.column, selection.row)[0], where);
    resolved.push(index);
    return {
      kind: "matrix row",
      cells: selection.column.cells,
      range: rowRange(selection.column, selection.row, index),
    };
  }
  throw new TypeError(`${where}: expected an array`);
}

/** Resolves an index into `length` items, counting from the end when negative. */
export function resolve(index: number, length: number, where: string): number {
  const resolved = index < 0 ? length + index : index;
  if (resolved < 0 || resolved >= length) {
    throw new RangeError(`${where}: index out of bounds`);
  }
  return resolved;
}

/** The selection of row `row` of `column`, through its optional layers. */
export function valueAt(column: ValueColumn, row: number): Selection {
  while (column.kind === "optional") {
    const { start, end } = rangeOf(column.offsets, row);
    if (start === end) {
      return { kind: "absent" };
    }
    row = start;
    column = column.element;
  }
  return { kind: "value", column, row };
}

/** The text of a path, such as `jobs[0].steps[1].duration`. */
export function pathText(path: Path): string {
  let text = "";
  for (const step of path) {
    text += typeof step === "number" ? `[${step}]` : text === "" ? step : `.${step}`;
  }
  return text;
}

/**
 * Checks a projection against the schema, through arrays and then records,
 * or variants of one arm, whose values all have that arm's fields.
 */
export function checkProjection(root: RecordColumn, names: readonly string[]): void {
  let column: ValueColumn = root;
  for (const [taken, name] of names.entries()) {
    while (column.kind === "array") {
      column = column.element;
    }
    const where = `projection ${names.slice(0, taken + 1).join(".")}`;
    if (column.kind === "variant" && column.arms.length !== 1) {
      throw new RangeError(`${where}: a projection cannot pass through a variant of several arms`);
    }
    const record: ValueColumn | undefined =
      column.kind === "variant" ? column.arms[0]?.record : column;
    const field: FieldColumn | undefined =
      record?.kind === "record" ? fieldOf(record, name) : undefined;
    if (field === undefined) {
      throw new RangeError(`${where}: no such field`);
    }
    column = field.column;
  }
}

/** Checks that `names` is an array of field names, else throws `TypeError`. */
export function checkNames(names: unknown, what: string): void {
  if (!Array.isArray(names) || !names.every((name) => typeof name === "string")) {
    throw new TypeError(`${what} is an array of field names`);
  }
}

/** A row of a record column. */
export interface RecordRow {
  readonly column: RecordColumn;
  readonly row: number;
}

/** The row of a variant arm's record, with the arm's tag. */
export interface ArmRow extends RecordRow {
  readonly tag: string;
}

/** The row of the record of the arm that row `row` of a variant selects. */
export function armAt(column: VariantColumn, row: number): ArmRow {
  const arm = at(column.arms, at(column.tags, row));
  return { column: arm.record, row: at(column.rows, row), tag: arm.tag };
}

/** The record that row `row` of a record or variant holds, else `undefined`. */
export function recordAt(column: ValueColumn, row: number): RecordRow | undefined {
  if (column.kind === "variant") {
    return armAt(column, row);
  }
  return column.kind === "record" ? { column, row } : undefined;
}

/** The fields of row `row` of a record whose values are not absent. */
export function presentFields(column: RecordColumn, row: number): FieldColumn[] {
  return column.fields.filter(({ column: field }) => valueAt(field, row).kind !== "absent");
}

export function fieldOf(column: RecordColumn, name: string): FieldColumn | undefined {
  return column.fields.find((field) => field.name === name);
}

export interface Range {
  readonly start: number;
  readonly end: number;
}

export function rangeOf(offsets: Uint32Array, row: number): Range {
  return { start: at(offsets, row), end: at(offsets, row + 1) };
}

/** The rows and columns of matrix `row`. */
export function shapeOf(column: MatrixColumn, row: number): [number, number] {
  return [at(column.shapes, 2 * row), at(column.shapes, 2 * row + 1)];
}

/**
 * The range of cells of row `index` of matrix `row`, found from the matrix's
 * offset and width alone, so that one row costs the same at any size.
 */
export function rowRange(column: MatrixColumn, row: number, index: number): Range {
  const width = shapeOf(column, row)[1];
  const start = at(column.offsets, row) + index * width;
  return { start, end: start + width };
}

/** The rows of matrix `row`, as views of its cells. */
export function matrixRows(column: MatrixColumn, row: number): Cells[] {
  const [height, width] = shapeOf(column, row);
  const start = at(column.offsets, row);
  return Array.from({ length: height }, (_, index) =>
    cellRange(column.cells, start + index * width, start + (index + 1) * width),
  );
}

/** The cell at `index` of a matrix column's cells. */
export function cellAt(cells: CellColumn, index: number): bigint | number {
  const values: Cells = cells.values;
  return at(values, index);
}

/** The cells from `start` to `end`: a view of numbers, or a copy of bigints. */
export function cellRange(cells: CellColumn, start: number, end: number): Cells {
  return cells.kind === "bigint"
    ? cells.values.slice(start, end)
    : cells.values.subarray(start, end);
}

export function at<T>(values: ArrayLike<T>, index: number): T {
  const value = values[index];
  if (value === undefined) {
    throw inconsistent();
  }
  return value;
}

/** A failed lookup that the decoded structure rules out. */
export function inconsistent(): Error {
  return new Error("inconsistent data");
}
