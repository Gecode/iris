// Read-only views of the data of a read. A view shares the decoded columns
// and copies nothing: records, arms, arrays and matrices are views, and
// scalars are JavaScript values, with ints and bigints as bigint.
import { gather, toTypedArray, type Column, type TypedArrayOptions } from "./column.js";
import {
  copy,
  copyRange,
  copyRows,
  type BigIntRecordValue,
  type BigIntValue,
  type Copy,
  type RecordValue,
  type Value,
  type ValueOptions,
} from "./copy.js";
import {
  checkTarget,
  copying,
  fits,
  narrowed,
  narrowingError,
  type BigIntTarget,
  type NarrowTarget,
  type TypedArrays,
} from "./narrowing.js";
import {
  armAt,
  at,
  cellAt,
  cellRange,
  checkNames,
  matrixRows,
  pathText,
  presentFields,
  rangeOf,
  recordAt,
  resolve,
  rowRange,
  select,
  shapeOf,
  TAG,
  valueAt,
  type Path,
  type PathStep,
} from "./navigate.js";
import type { RecordSchema, Schema } from "./schema.js";
import type { MatrixColumn, RecordColumn, ValueColumn } from "./transfer.js";

/**
 * The value of a view's field or element: an int or bigint as `bigint`, a
 * float as `number`, a bool or string as itself, and a record, variant,
 * array or matrix as a view.
 */
export type ViewValue = bigint | number | boolean | string | RecordView | ArrayView | MatrixView;

/** A record, array or matrix view. */
export type View = RecordView | ArrayView | MatrixView;

/** Where a view is: row `row` of `column`, which `step` reaches from `parent`. */
interface Place {
  readonly column: ValueColumn;
  readonly row: number;
  readonly parent: Place | null;
  readonly step: PathStep | null;
}

// The state of every view, out of reach of its properties, so that no field
// name can collide with a member.
const places = new WeakMap<object, Place>();

/**
 * A record, or the selected arm of a variant, as a read-only view. Each
 * field is a property: `record.jobs` is the field's value, and `undefined`
 * when an optional field is absent. The selected arm of a variant has the
 * property `$tag`, its tag, and no property for the fields of other arms, so
 * `in` tells the arms apart. `fields(record)` gives the declared field names.
 * The view has no members of its own, so any field name is a property.
 */
export class RecordView {
  readonly [field: string]: ViewValue | undefined;

  private constructor() {
    throw new TypeError("views come from a read");
  }
}

/**
 * An array as a read-only view: `length`, `at(index)`, which counts from the
 * end when negative and gives `undefined` past either end, and iteration.
 * An absent optional element is `null`.
 */
export class ArrayView implements Iterable<ViewValue | null> {
  private constructor() {
    throw new TypeError("views come from a read");
  }

  /** The number of elements. */
  get length(): number {
    const { start, end } = arrayRange(placeOf(this, "an array"));
    return end - start;
  }

  /** The element at `index`, counting from the end when negative, or `undefined`. */
  at(index: number): ViewValue | null | undefined {
    const place = placeOf(this, "an array");
    const { start, end } = arrayRange(place);
    if (!Number.isSafeInteger(index)) {
      throw new TypeError("an index is an integer");
    }
    const resolved = index < 0 ? end - start + index : index;
    return resolved < 0 || resolved >= end - start ? undefined : element(place, start, resolved);
  }

  *[Symbol.iterator](): Iterator<ViewValue | null> {
    const place = placeOf(this, "an array");
    const { start, end } = arrayRange(place);
    for (let index = 0; index < end - start; index++) {
      yield element(place, start, index);
    }
  }

  /** A copy of the elements, as `Data.get` copies them. */
  toArray(options?: { readonly bigint?: false }): Value[];
  toArray(options: { readonly bigint: true }): BigIntValue[];
  toArray(options?: ValueOptions): Value[] | BigIntValue[];
  toArray(options: ValueOptions = {}): Copy[] {
    const place = placeOf(this, "an array");
    if (place.column.kind !== "array") {
      throw new TypeError("expected an array view");
    }
    const { element: elements } = place.column;
    const { start, end } = arrayRange(place);
    return copying(pathOf(place), () => copyRange(elements, start, end, options.bigint ?? false));
  }

  /**
   * The scalar leaves that a path of field names reaches from each element,
   * through arrays, records and one-arm variants, gathered into a `Column`.
   * Without names, the elements themselves, or the leaves of nested arrays.
   */
  column(names: readonly string[] = []): Column {
    checkNames(names, "a column");
    const place = placeOf(this, "an array");
    return gather(place.column, place.row, names, pathOf(place));
  }
}

/**
 * A matrix of ints, decimals, bigints or floats as a read-only view, with
 * ints, decimals and bigints as `bigint`. `shape` is `[rows, columns]`, kept
 * when there are no rows, `strides` is `[columns, 1]` in cells, `length`
 * counts rows, `at(row)` copies a row and `cell(row, column)` gives a cell.
 * Iteration gives the rows.
 */
export class MatrixView implements Iterable<(bigint | number)[]> {
  private constructor() {
    throw new TypeError("views come from a read");
  }

  /** The rows and columns. */
  get shape(): readonly [rows: number, columns: number] {
    const { column, row } = matrixPlace(this);
    return Object.freeze(shapeOf(column, row));
  }

  /** The steps between consecutive rows and cells, in cells. */
  get strides(): readonly [rows: number, columns: number] {
    const { column, row } = matrixPlace(this);
    return Object.freeze([shapeOf(column, row)[1], 1] as const);
  }

  /** The number of rows. */
  get length(): number {
    const { column, row } = matrixPlace(this);
    return shapeOf(column, row)[0];
  }

  /** A copy of the row at `index`, counting from the end when negative, or `undefined`. */
  at(index: number): (bigint | number)[] | undefined {
    const { column, row } = matrixPlace(this);
    if (!Number.isSafeInteger(index)) {
      throw new TypeError("an index is an integer");
    }
    const height = shapeOf(column, row)[0];
    const resolved = index < 0 ? height + index : index;
    if (resolved < 0 || resolved >= height) {
      return undefined;
    }
    const { start, end } = rowRange(column, row, resolved);
    return Array.from(cellRange(column.cells, start, end));
  }

  /** The cell at `row` and `column`, each counting from the end when negative. */
  cell(row: number, column: number): bigint | number {
    const place = matrixPlace(this);
    const where = pathText(pathOf(place));
    if (!Number.isSafeInteger(row) || !Number.isSafeInteger(column)) {
      throw new TypeError(`${where}: an index is an integer`);
    }
    const [height, width] = shapeOf(place.column, place.row);
    const { start } = rowRange(place.column, place.row, resolve(row, height, `${where}[${row}]`));
    const index = resolve(column, width, `${where}[${row}][${column}]`);
    return cellAt(place.column.cells, start + index);
  }

  *[Symbol.iterator](): Iterator<(bigint | number)[]> {
    const { column, row } = matrixPlace(this);
    for (const cells of matrixRows(column, row)) {
      yield Array.from(cells);
    }
  }

  /** A copy of the rows, as `Data.get` copies them. */
  toArray(options?: { readonly bigint?: false }): number[][];
  toArray(options: { readonly bigint: true }): (bigint | number)[][];
  toArray(options?: ValueOptions): number[][] | (bigint | number)[][];
  toArray(options: ValueOptions = {}): Copy[][] {
    const place = matrixPlace(this);
    return copying(pathOf(place), () =>
      copyRows(matrixRows(place.column, place.row), options.bigint ?? false),
    );
  }

  /**
   * The cells in row-major order as one typed array, which `shape` and
   * `strides` index. Ints, decimals and bigints narrow to `target`, `int64`
   * by default, and the first cell that does not fit throws
   * `NarrowingError`; floats give a `Float64Array` and take no target.
   */
  toTypedArray(): BigInt64Array | Float64Array;
  toTypedArray<Target extends NarrowTarget>(target: Target): TypedArrays[Target];
  toTypedArray(target?: NarrowTarget): TypedArrays[NarrowTarget];
  toTypedArray(target?: NarrowTarget): TypedArrays[NarrowTarget] {
    const place = matrixPlace(this);
    const [height, width] = shapeOf(place.column, place.row);
    const start = at(place.column.offsets, place.row);
    const { cells } = place.column;
    const values: ArrayLike<bigint | number> =
      cells.kind === "bigint"
        ? cells.values.slice(start, start + height * width)
        : cells.values.subarray(start, start + height * width);
    const prefix = pathOf(place);
    const options: TypedArrayOptions = {};
    return toTypedArray(cells.kind, values, null, target, options, (cell) => [
      ...prefix,
      Math.floor(cell / width),
      cell % width,
    ]);
  }
}

// Field names and the arm's tag are properties of views, so a view inherits
// only what a class instance does.
const recordPrototypes = new WeakMap<RecordSchema, RecordView>();

/**
 * The prototype of the views of records of `schema`, with a getter per field
 * and, for an arm of a variant, its `tag`.
 */
function recordPrototype(schema: RecordSchema, armTag: string | null): RecordView {
  let prototype = recordPrototypes.get(schema);
  if (prototype === undefined) {
    const shared: RecordView = Object.create(RecordView.prototype);
    prototype = shared;
    schema.fields.forEach(([name], index) => {
      // defineProperty makes even a field named __proto__ an ordinary property.
      Object.defineProperty(prototype, name, {
        get(this: RecordView): ViewValue | undefined {
          return fieldValue(this, index);
        },
        enumerable: true,
      });
    });
    if (armTag !== null) {
      Object.defineProperty(prototype, TAG, { value: armTag, enumerable: true });
    }
    recordPrototypes.set(schema, prototype);
  }
  return prototype;
}

/** @internal The view of the root record of a read. */
export function rootView(column: RecordColumn): RecordView {
  return created(recordPrototype(column.schema, null), {
    column,
    row: 0,
    parent: null,
    step: null,
  });
}

/** The view or scalar at `place`, which is not optional. */
function viewAt(place: Place): ViewValue {
  const { column, row } = place;
  switch (column.kind) {
    case "int":
    case "bigint":
      return at(column.values, row);
    case "float":
      return at(column.values, row);
    case "bool":
      return at(column.values, row) === 1;
    case "string":
      return at(column.values, row);
    case "array":
      return created(ArrayView.prototype, place);
    case "matrix":
      return created(MatrixView.prototype, place);
    case "record":
      return created(recordPrototype(column.schema, null), place);
    case "variant": {
      const arm = armAt(column, row);
      return created(recordPrototype(arm.column.schema, arm.tag), place);
    }
    default:
      throw new Error("an optional value has no view of its own");
  }
}

/** A new view at `place` that inherits from `prototype`, a view of its kind. */
function created<Kind extends object>(prototype: Kind, place: Place): Kind {
  const view: Kind = Object.create(prototype);
  places.set(view, place);
  return view;
}

/** Field `index` of a record view, or `undefined` when it is absent. */
function fieldValue(view: RecordView, index: number): ViewValue | undefined {
  const place = placeOf(view, "a record");
  const record = recordAt(place.column, place.row);
  const field = record === undefined ? undefined : record.column.fields[index];
  if (record === undefined || field === undefined) {
    throw new TypeError("the getter belongs to another record");
  }
  const selection = valueAt(field.column, record.row);
  return selection.kind === "value"
    ? viewAt({ column: selection.column, row: selection.row, parent: place, step: field.name })
    : undefined;
}

/** Element `index` of the array at `place`, whose elements start at row `start`. */
function element(place: Place, start: number, index: number): ViewValue | null {
  if (place.column.kind !== "array") {
    throw new TypeError("not an array view");
  }
  const selection = valueAt(place.column.element, start + index);
  return selection.kind === "value"
    ? viewAt({ column: selection.column, row: selection.row, parent: place, step: index })
    : null;
}

function arrayRange(place: Place): { start: number; end: number } {
  if (place.column.kind !== "array") {
    throw new TypeError("not an array view");
  }
  return rangeOf(place.column.offsets, place.row);
}

/** The place of a view, or `TypeError` naming `what` was expected. */
function placeOf(view: unknown, what: string): Place {
  const place = typeof view === "object" && view !== null ? places.get(view) : undefined;
  if (place === undefined) {
    throw new TypeError(`expected ${what} view`);
  }
  return place;
}

function matrixPlace(view: unknown): Place & { readonly column: MatrixColumn } {
  const place = placeOf(view, "a matrix");
  if (place.column.kind !== "matrix") {
    throw new TypeError("expected a matrix view");
  }
  return { ...place, column: place.column };
}

/** The path of `place` from the root record, built from its parents. */
function pathOf(place: Place): PathStep[] {
  const steps: PathStep[] = [];
  for (let level: Place | null = place; level !== null; level = level.parent) {
    if (level.step !== null) {
      steps.push(level.step);
    }
  }
  return steps.toReversed();
}

/** A copy of the value at `place`. */
function copyOf(place: Place, options: ValueOptions): Copy {
  return copying(pathOf(place), () => copy(place.column, place.row, options.bigint ?? false));
}

/** The declared field names of a record, or of the selected arm of a variant, absent ones included. */
export function fields(record: RecordView): readonly string[] {
  const place = placeOf(record, "a record");
  const row = recordAt(place.column, place.row);
  if (row === undefined) {
    throw new TypeError("expected a record view");
  }
  return Object.freeze(row.column.fields.map(({ name }) => name));
}

/** The tag of the selected arm of a variant, or `null` for a record. */
export function tag(record: RecordView): string | null {
  const place = placeOf(record, "a record");
  return place.column.kind === "variant" ? armAt(place.column, place.row).tag : null;
}

/** The schema of a view's value: a variant's for the selected arm of a variant. */
export function schemaOf(view: View): Schema {
  return placeOf(view, "a record, array or matrix").column.schema;
}

/**
 * A copy of a view's value, as `Data.get` copies it: integers as `number`,
 * or as `bigint` with `{ bigint: true }`, records as objects without their
 * absent fields, and variants with their arm's tag as `$tag` first.
 */
export function toPlain(view: RecordView, options?: { readonly bigint?: false }): RecordValue;
export function toPlain(view: RecordView, options: { readonly bigint: true }): BigIntRecordValue;
export function toPlain(view: View, options?: { readonly bigint?: false }): Value;
export function toPlain(view: View, options: { readonly bigint: true }): BigIntValue;
export function toPlain(view: View, options?: ValueOptions): Value | BigIntValue;
export function toPlain(view: View, options: ValueOptions = {}): Copy {
  return copyOf(placeOf(view, "a record, array or matrix"), options);
}

/**
 * The int or bigint at `path` from a view, checked to fit `target`: a
 * `number` for `int8` to `uint32` and `number`, a `bigint` for `int64` and
 * `uint64`. A value that does not fit throws `NarrowingError` with its path
 * from the root record; a float or any other value throws `TypeError`.
 */
export function narrow(view: View, path: Path | PathStep, target: BigIntTarget): bigint;
export function narrow(
  view: View,
  path: Path | PathStep,
  target: Exclude<NarrowTarget, BigIntTarget>,
): number;
export function narrow(view: View, path: Path | PathStep, target: NarrowTarget): number | bigint;
export function narrow(view: View, path: Path | PathStep, target: NarrowTarget): number | bigint {
  const place = placeOf(view, "a record, array or matrix");
  const checked = checkTarget(target);
  const steps: Path = typeof path === "string" || typeof path === "number" ? [path] : path;
  const { selection, path: resolved } = select(place.column, place.row, steps, pathOf(place));
  const where = pathText(resolved);
  let value: bigint | number | undefined;
  if (selection.kind === "cell") {
    value = selection.value;
  } else if (
    selection.kind === "value" &&
    (selection.column.kind === "int" || selection.column.kind === "bigint")
  ) {
    value = at(selection.column.values, selection.row);
  } else if (selection.kind === "absent") {
    throw new RangeError(`${where}: the value is absent`);
  }
  if (typeof value !== "bigint") {
    throw new TypeError(`${where}: narrow takes ints and bigints only`);
  }
  if (!fits(value, checked)) {
    throw narrowingError(resolved, value, checked);
  }
  return narrowed(value, checked);
}

// Node's util.inspect shows a view's values, which are properties of its
// prototype rather than of the view, as an object whose constructor's name
// is RecordView. Anything else that inherits the hook, such as a
// prototype, is shown as Node shows it without the hook.
const SHOWN: object = {
  RecordView: function () {
    // Only the name and the prototype of this function are used.
  },
}.RecordView.prototype;
const inspect = Symbol.for("nodejs.util.inspect.custom");
Object.defineProperty(RecordView.prototype, inspect, {
  value(this: RecordView): object {
    if (!places.has(this)) {
      return this;
    }
    const place = placeOf(this, "a record");
    const row = recordAt(place.column, place.row);
    const shown: object = Object.create(SHOWN);
    const arm = tag(this);
    if (arm !== null) {
      Object.defineProperty(shown, TAG, { value: arm, enumerable: true });
    }
    for (const { name } of row === undefined ? [] : presentFields(row.column, row.row)) {
      Object.defineProperty(shown, name, { value: this[name], enumerable: true });
    }
    return shown;
  },
});
Object.defineProperty(ArrayView.prototype, inspect, {
  value(this: ArrayView): object {
    return places.has(this) ? [...this] : this;
  },
});
Object.defineProperty(MatrixView.prototype, inspect, {
  value(this: MatrixView): object {
    return places.has(this) ? [...this] : this;
  },
});
