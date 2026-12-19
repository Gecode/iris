import {
  isHandle,
  type BigIntViewOf,
  type Handle,
  type HandleValue,
  type ViewOf,
} from "./handle.js";
import {
  decode,
  type CellColumn,
  type Column,
  type FieldColumn,
  type RecordColumn,
} from "./transfer.js";

/** A field name, or an index into an array or the rows and cells of a matrix. */
export type PathStep = string | number;

/**
 * The steps from the root record to a value, such as
 * `["jobs", 0, "steps", 1, "duration"]`. A negative index counts from the
 * end, as for `Array.prototype.at`.
 */
export type Path = readonly PathStep[];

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

/** A record as an object from field name to value. */
export interface RecordValue {
  [field: string]: Value;
}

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

/** A record with integers as `bigint`. */
export interface BigIntRecordValue {
  [field: string]: BigIntValue;
}

/** A copy with integers as either type, as the accessors' options decide. */
type Copy = number | bigint | boolean | string | null | Copy[] | RecordCopy;
interface RecordCopy {
  [field: string]: Copy;
}

export interface ValueOptions {
  /** Return integers as `bigint`, which is always exact. */
  readonly bigint?: boolean;
}

/** The language version of the canonical documents that `toJSON` renders. */
export const DOCUMENT_VERSION = "1.0";

/**
 * The data from one read: a root record whose fields hold the values that
 * the reader spec declares.
 *
 * Every accessor returns a new copy, which shares nothing with the data, so
 * copies and the data stay valid whatever is read next. Integers and
 * bigints become `number` unless `{ bigint: true }` is given, and an integer
 * beyond `Number.MAX_SAFE_INTEGER` in magnitude then throws `RangeError`. A
 * path through an unknown field, a field of an arm that is not selected, past
 * the end of an array or past an absent value throws `RangeError`, and a step
 * that the value at that point cannot take throws `TypeError`.
 */
export class Data {
  readonly #root: RecordColumn;

  private constructor(root: RecordColumn) {
    this.#root = root;
  }

  /** @internal Wraps the transfer bytes of rust/iris-js. */
  static fromTransfer(buffer: Uint8Array): Data {
    return new Data(decode(buffer));
  }

  /** Whether the root record has a field with this name. */
  has(name: string): boolean {
    return this.#root.fields.some((field) => field.name === name);
  }

  /**
   * The value at `path` from the root record, or the root field that a typed
   * handle names.
   *
   * Indices select the elements of an array, and the rows and then the cells
   * of a matrix. A name selects a field of a record, or of the selected arm
   * of a variant, and `$tag` selects that arm's tag. A path that ends at an
   * absent optional value gives `null`. Through a handle, the result has the type that the handle
   * promises, and `undefined` for an absent field that the handle allows to
   * be absent; a field whose shape breaks the promise throws `TypeError`,
   * which means that the handle belongs to another reader spec.
   */
  get(path: Path, options?: { readonly bigint?: false }): Value;
  get(path: Path, options: { readonly bigint: true }): BigIntValue;
  get<H extends Handle>(handle: H, options?: { readonly bigint?: false }): ViewOf<H>;
  get<H extends Handle>(handle: H, options: { readonly bigint: true }): BigIntViewOf<H>;
  get(key: Path | Handle, options?: ValueOptions): unknown;
  get(key: Path | Handle, options: ValueOptions = {}): unknown {
    const bigint = options.bigint ?? false;
    if (Array.isArray(key)) {
      return copySelection(select(this.#root, key), bigint);
    }
    if (isHandle(key)) {
      return this.#getField(key, bigint);
    }
    throw new TypeError("get takes a path array or a handle");
  }

  /**
   * The values that a path of field names reaches from the root record, with
   * one array for each array on the way: `data.project(["jobs", "steps",
   * "duration"])` gives each job's durations, and `null` for each absent
   * optional value at its end. The whole path must fit the schema, even
   * beneath empty arrays, and cannot pass through an optional value or a
   * variant of more than one arm.
   */
  project(names: readonly string[], options?: { readonly bigint?: false }): Value;
  project(names: readonly string[], options: { readonly bigint: true }): BigIntValue;
  project(names: readonly string[], options?: ValueOptions): Value | BigIntValue;
  project(names: readonly string[], options: ValueOptions = {}): unknown {
    if (!Array.isArray(names) || !names.every((name) => typeof name === "string")) {
      throw new TypeError("a projection is an array of field names");
    }
    checkProjection(this.#root, names);
    return projected(this.#root, 0, names, options.bigint ?? false);
  }

  /**
   * The root record as an object from field name to value, in field order,
   * without the fields whose optional values are absent.
   */
  toObject(options?: { readonly bigint?: false }): RecordValue;
  toObject(options: { readonly bigint: true }): BigIntRecordValue;
  toObject(options?: ValueOptions): RecordValue | BigIntRecordValue;
  toObject(options: ValueOptions = {}): RecordCopy {
    return copyRecord(this.#root, 0, options.bigint ?? false);
  }

  /** The canonical JSON document of the schema and the data, ending in a newline. */
  toJSON(): string {
    const parts = [`{"iris":"${DOCUMENT_VERSION}","schema":`];
    writeSchema(this.#root, parts);
    parts.push(',"data":');
    writeValue(this.#root, 0, parts);
    parts.push("}\n");
    return parts.join("");
  }

  /** @internal The canonical JSON of the root record alone, without the document around it. */
  dataJSON(): string {
    const parts: string[] = [];
    writeValue(this.#root, 0, parts);
    return parts.join("");
  }

  /**
   * The MiniZinc data text defined in the Specification's appendix B. Throws
   * a `DOMException` named `NotSupportedError` until the reader exports
   * records (task v1-027).
   */
  toDzn(): string {
    throw new DOMException(
      "record dzn export is not implemented yet (v1-027)",
      "NotSupportedError",
    );
  }

  #getField(handle: Handle, bigint: boolean): unknown {
    const field = this.#root.fields.find(({ name }) => name === handle.name);
    if (field === undefined) {
      if (handle.presence === "maybe") {
        return undefined;
      }
      throw new RangeError(`unknown field '${handle.name}'`);
    }
    const mismatch = handleMismatch(handle, field.column);
    if (mismatch !== undefined) {
      throw new TypeError(`field '${handle.name}' does not match its handle: ${mismatch}`);
    }
    const selection = valueAt(field.column, 0);
    return selection.kind === "absent" ? undefined : copySelection(selection, bigint);
  }
}

/**
 * What a path selects: a value of the data, an absent optional value, a
 * row or cell of a matrix, an integer as `bigint` or a float as `number`, or
 * the tag of a variant's selected arm.
 */
type Selection =
  | { readonly kind: "value"; readonly column: Column; readonly row: number }
  | { readonly kind: "absent" }
  | { readonly kind: "matrix row"; readonly cells: Cells }
  | { readonly kind: "cell"; readonly value: bigint | number }
  | { readonly kind: "tag"; readonly tag: string };

/** One row of a matrix: its integer, float or bigint cells. */
type Cells = ArrayLike<bigint | number>;

/** Follows `path` from the root, naming the steps taken in each error. */
function select(root: RecordColumn, path: Path): Selection {
  let selection: Selection = { kind: "value", column: root, row: 0 };
  let where = "";
  for (const step of path) {
    if (selection.kind === "absent") {
      throw new RangeError(`${where}: the value is absent`);
    }
    where += typeof step === "number" ? `[${step}]` : where === "" ? step : `.${step}`;
    selection = take(selection, step, where);
  }
  return selection;
}

/** The selection of row `row` of `column`, through its optional layers. */
function valueAt(column: Column, row: number): Selection {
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

function copySelection(selection: Selection, bigint: boolean): Copy {
  switch (selection.kind) {
    case "value":
      return copy(selection.column, selection.row, bigint);
    case "absent":
      return null;
    case "matrix row":
      return copyCells(selection.cells, bigint);
    case "tag":
      return selection.tag;
  }
  return copyCell(selection.value, bigint);
}

/**
 * The selection one step below `selection`, which is not absent; `where`
 * names the path so far.
 */
function take(selection: Selection, step: PathStep, where: string): Selection {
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
    return valueAt(field.column, record.row);
  }
  if (!Number.isSafeInteger(step)) {
    throw new TypeError(`${where}: path steps are field names or integer indices`);
  }
  if (selection.kind === "matrix row") {
    return {
      kind: "cell",
      value: at(selection.cells, resolve(step, selection.cells.length, where)),
    };
  }
  if (selection.kind === "value" && selection.column.kind === "array") {
    const { offsets, element } = selection.column;
    const { start, end } = rangeOf(offsets, selection.row);
    return valueAt(element, start + resolve(step, end - start, where));
  }
  if (selection.kind === "value" && selection.column.kind === "matrix") {
    const rows = matrixRows(selection.column, selection.row);
    return { kind: "matrix row", cells: at(rows, resolve(step, rows.length, where)) };
  }
  throw new TypeError(`${where}: expected an array`);
}

/** Resolves an index into `length` items, counting from the end when negative. */
function resolve(index: number, length: number, where: string): number {
  const resolved = index < 0 ? length + index : index;
  if (resolved < 0 || resolved >= length) {
    throw new RangeError(`${where}: index out of bounds`);
  }
  return resolved;
}

/**
 * Checks a projection against the schema, through arrays and then records,
 * or variants of one arm, whose values all have that arm's fields.
 */
function checkProjection(root: RecordColumn, names: readonly string[]): void {
  let column: Column = root;
  for (const [taken, name] of names.entries()) {
    while (column.kind === "array") {
      column = column.element;
    }
    const where = `projection ${names.slice(0, taken + 1).join(".")}`;
    if (column.kind === "variant" && column.arms.length !== 1) {
      throw new RangeError(`${where}: a projection cannot pass through a variant of several arms`);
    }
    const record: Column | undefined = column.kind === "variant" ? column.arms[0]?.record : column;
    const field: FieldColumn | undefined =
      record?.kind === "record" ? fieldOf(record, name) : undefined;
    if (field === undefined) {
      throw new RangeError(`${where}: no such field`);
    }
    column = field.column;
  }
}

/** Copies what `names` reaches from row `row` of `column`, one array per array passed. */
function projected(column: Column, row: number, names: readonly string[], bigint: boolean): Copy {
  if (column.kind === "array") {
    return mapRange(rangeOf(column.offsets, row), (element) =>
      projected(column.element, element, names, bigint),
    );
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
  return projected(field.column, record.row, rest, bigint);
}

/** Copies row `row` of `column`. The recursion is as deep as the schema. */
function copy(column: Column, row: number, bigint: boolean): Copy {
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
    case "array":
      return mapRange(rangeOf(column.offsets, row), (element) =>
        copy(column.element, element, bigint),
      );
    case "matrix":
      return matrixRows(column, row).map((cells) => copyCells(cells, bigint));
    case "optional": {
      const { start, end } = rangeOf(column.offsets, row);
      return start === end ? null : copy(column.element, start, bigint);
    }
    case "variant": {
      const { column: record, row: armRow, tag } = armAt(column, row);
      return Object.fromEntries([[TAG, tag], ...fieldEntries(record, armRow, bigint)]);
    }
  }
  return copyRecord(column, row, bigint);
}

/** Copies row `row` of a record, without its absent fields. */
function copyRecord(column: RecordColumn, row: number, bigint: boolean): RecordCopy {
  // fromEntries defines each field, even one named __proto__, as its own property.
  return Object.fromEntries(fieldEntries(column, row, bigint));
}

/** The name and copy of each present field of row `row` of a record. */
function fieldEntries(column: RecordColumn, row: number, bigint: boolean): [string, Copy][] {
  return presentFields(column, row).map(({ name, column: field }) => [
    name,
    copy(field, row, bigint),
  ]);
}

/** The property of a variant's copy, and the path step, that hold its arm's tag. */
const TAG = "$tag";

/** A row of a record column. */
interface RecordRow {
  readonly column: RecordColumn;
  readonly row: number;
}

/** The row of a variant arm's record, with the arm's tag. */
interface ArmRow extends RecordRow {
  readonly tag: string;
}

type VariantColumn = Extract<Column, { kind: "variant" }>;

/** The row of the record of the arm that row `row` of a variant selects. */
function armAt(column: VariantColumn, row: number): ArmRow {
  const arm = at(column.arms, at(column.tags, row));
  return { column: arm.record, row: at(column.rows, row), tag: arm.tag };
}

/** The record that row `row` of a record or variant holds, else `undefined`. */
function recordAt(column: Column, row: number): RecordRow | undefined {
  if (column.kind === "variant") {
    return armAt(column, row);
  }
  return column.kind === "record" ? { column, row } : undefined;
}

/** The fields of row `row` of a record whose values are not absent. */
function presentFields(column: RecordColumn, row: number): FieldColumn[] {
  return column.fields.filter(({ column: field }) => valueAt(field, row).kind !== "absent");
}

/** Appends the canonical JSON of the schema of `column`. */
function writeSchema(column: Column, parts: string[]): void {
  switch (column.kind) {
    case "int":
    case "float":
    case "bool":
    case "string":
    case "bigint":
      parts.push(scalarSchema(column));
      return;
    case "array":
      parts.push('{"array":');
      writeSchema(column.element, parts);
      parts.push("}");
      return;
    case "matrix":
      parts.push(`{"matrix":${scalarSchema(column.cells)}}`);
      return;
    case "optional":
      parts.push('{"optional":');
      writeSchema(column.element, parts);
      parts.push("}");
      return;
    case "record":
      parts.push('{"record":[');
      column.fields.forEach(({ name, column: field }, index) => {
        parts.push(`${index === 0 ? "" : ","}[${JSON.stringify(name)},`);
        writeSchema(field, parts);
        parts.push("]");
      });
      parts.push("]}");
      return;
    case "variant":
      parts.push('{"variant":[');
      column.arms.forEach(({ tag, record }, index) => {
        parts.push(`${index === 0 ? "" : ","}[${JSON.stringify(tag)},`);
        writeSchema(record, parts);
        parts.push("]");
      });
      parts.push("]}");
      return;
  }
}

/**
 * Appends the canonical JSON of row `row` of `column`, as gecode-iris-core
 * writes it: integers exactly, bigints as strings of their digits, matrices
 * with their shape, which survives zero rows, an absent value as `null`, a
 * record without its absent fields, and a variant as its arm's record after
 * the arm's tag.
 */
function writeValue(column: Column, row: number, parts: string[]): void {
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
 * The canonical schema of a scalar column, such as a matrix's cells: an exact
 * decimal is an int with its places.
 */
function scalarSchema(
  column: Extract<Column, { kind: "int" | "float" | "bool" | "string" | "bigint" }>,
): string {
  if (column.kind !== "int") {
    return `"${column.kind}"`;
  }
  return column.places === undefined ? '"int"' : `{"type":"int","places":${column.places}}`;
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
 * Why `column` breaks the promise of `handle`, or `undefined` when it keeps
 * it. An optional field needs a handle that allows it to be absent, and only
 * a `dyn` handle, whose values include `null`, holds absent elements.
 */
function handleMismatch(handle: Handle, column: Column): string | undefined {
  let leaf = column;
  if (leaf.kind === "optional") {
    if (handle.presence === "required") {
      return "the handle requires the field, but the field is optional";
    }
    leaf = leaf.element;
  }
  let depth = 0;
  while (leaf.kind === "array" || leaf.kind === "optional") {
    if (leaf.kind === "array") {
      depth += 1;
    } else if (handle.valueType !== "dyn") {
      return `the handle holds ${handle.valueType} values, but the field holds optional values at depth ${depth}`;
    }
    leaf = leaf.element;
  }
  const leafKind = leaf.kind === "matrix" ? leaf.cells.kind : leaf.kind;
  depth += leaf.kind === "matrix" ? 2 : 0;
  if (handle.depth !== null && handle.depth !== depth) {
    return `the handle has depth ${handle.depth}, but the field has depth ${depth}`;
  }
  if (!HANDLE_LEAVES[handle.valueType].includes(leafKind)) {
    return `the handle holds ${handle.valueType} values, but the field holds ${leafKind} values`;
  }
  return undefined;
}

const HANDLE_LEAVES: Readonly<Record<HandleValue, readonly Column["kind"][]>> = {
  int: ["int"],
  float: ["float"],
  num: ["int", "float"],
  string: ["string"],
  dyn: ["int", "float", "bool", "string", "record", "bigint", "variant"],
};

function fieldOf(column: RecordColumn, name: string): FieldColumn | undefined {
  return column.fields.find((field) => field.name === name);
}

interface Range {
  readonly start: number;
  readonly end: number;
}

function rangeOf(offsets: Uint32Array, row: number): Range {
  return { start: at(offsets, row), end: at(offsets, row + 1) };
}

function mapRange<T>({ start, end }: Range, map: (row: number) => T): T[] {
  return Array.from({ length: end - start }, (_, index) => map(start + index));
}

function shapeOf(column: Extract<Column, { kind: "matrix" }>, row: number): [number, number] {
  return [at(column.shapes, 2 * row), at(column.shapes, 2 * row + 1)];
}

/** The rows of matrix `row`, as views of its cells. */
function matrixRows(column: Extract<Column, { kind: "matrix" }>, row: number): Cells[] {
  const [height, width] = shapeOf(column, row);
  const start = at(column.offsets, row);
  return Array.from({ length: height }, (_, index) =>
    cellRange(column.cells, start + index * width, start + (index + 1) * width),
  );
}

/** The cells from `start` to `end`: a view of numbers, or a copy of bigints. */
function cellRange(cells: CellColumn, start: number, end: number): Cells {
  return cells.kind === "bigint"
    ? cells.values.slice(start, end)
    : cells.values.subarray(start, end);
}

function copyCells(cells: Cells, bigint: boolean): Copy[] {
  return Array.from(cells, (cell) => copyCell(cell, bigint));
}

function copyCell(cell: bigint | number, bigint: boolean): bigint | number {
  return typeof cell === "bigint" ? integer(cell, bigint) : cell;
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

function integer(value: bigint, bigint: boolean): bigint | number {
  if (bigint) {
    return value;
  }
  if (value > BigInt(Number.MAX_SAFE_INTEGER) || value < BigInt(Number.MIN_SAFE_INTEGER)) {
    throw new RangeError(
      `integer ${value} is outside the safe range of number; use { bigint: true }`,
    );
  }
  return Number(value);
}

function at<T>(values: ArrayLike<T>, index: number): T {
  const value = values[index];
  if (value === undefined) {
    throw inconsistent();
  }
  return value;
}

/** A failed lookup that the decoded structure rules out. */
function inconsistent(): Error {
  return new Error("inconsistent data");
}
