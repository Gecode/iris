import { gather, type Column } from "./column.js";
import {
  copyRecord,
  copySelection,
  projected,
  type BigIntRecordValue,
  type BigIntValue,
  type RecordCopy,
  type RecordValue,
  type Value,
  type ValueOptions,
} from "./copy.js";
import {
  isHandle,
  type BigIntViewOf,
  type Handle,
  type HandleValue,
  type ViewOf,
} from "./handle.js";
import { valueJSON } from "./json.js";
import { copying } from "./narrowing.js";
import { checkNames, checkProjection, select, valueAt, type Path } from "./navigate.js";
import { schemaJSON, type RecordSchema } from "./schema.js";
import { decode, type RecordColumn, type ValueColumn } from "./transfer.js";
import { rootView, type RecordView } from "./view.js";

export type { BigIntRecordValue, BigIntValue, RecordValue, Value, ValueOptions } from "./copy.js";
export type { Path, PathStep } from "./navigate.js";

/** The language version of the canonical documents that `toJSON` renders. */
export const DOCUMENT_VERSION = "1.0";

/**
 * The data from one read: a root record whose fields hold the values that
 * the reader spec declares.
 *
 * `root` is a read-only view of the record that shares the data and copies
 * nothing, with ints and bigints as `bigint`. The accessors `get`,
 * `project` and `toObject` return new copies, which share nothing with the
 * data, with ints and bigints as `number` unless `{ bigint: true }` is
 * given; an integer beyond `Number.MAX_SAFE_INTEGER` in magnitude then
 * throws `NarrowingError`, a `RangeError` with the value's path. `column`
 * gathers the leaves of a field across arrays. Views, copies and columns
 * stay valid whatever is read next. A path through an unknown field, a
 * field of an arm that is not selected, past the end of an array or past an
 * absent value throws `RangeError`, and a step that the value at that point
 * cannot take throws `TypeError`.
 */
export class Data {
  readonly #root: RecordColumn;
  #view: RecordView | undefined;

  private constructor(root: RecordColumn) {
    this.#root = root;
  }

  /** @internal Wraps the transfer bytes of rust/iris-js. */
  static fromTransfer(buffer: Uint8Array): Data {
    return new Data(decode(buffer));
  }

  /** The root record as a read-only view. */
  get root(): RecordView {
    this.#view ??= rootView(this.#root);
    return this.#view;
  }

  /** The schema of the root record. */
  get schema(): RecordSchema {
    return this.#root.schema;
  }

  /** Whether the root record has a field with this name. */
  has(name: string): boolean {
    return this.#root.fields.some((field) => field.name === name);
  }

  /**
   * A copy of the value at `path` from the root record, or of the root field
   * that a typed handle names.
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
      const { selection, path } = select(this.#root, 0, key, []);
      return copying(path, () => copySelection(selection, bigint));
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
    checkNames(names, "a projection");
    checkProjection(this.#root, names);
    return copying([], () => projected(this.#root, 0, names, options.bigint ?? false));
  }

  /**
   * The root record as an object from field name to value, in field order,
   * without the fields whose optional values are absent.
   */
  toObject(options?: { readonly bigint?: false }): RecordValue;
  toObject(options: { readonly bigint: true }): BigIntRecordValue;
  toObject(options?: ValueOptions): RecordValue | BigIntRecordValue;
  toObject(options: ValueOptions = {}): RecordCopy {
    return copying([], () => copyRecord(this.#root, 0, options.bigint ?? false));
  }

  /**
   * The scalar leaves that a path of field names reaches through the arrays,
   * records and one-arm variants beneath the root record, gathered at once
   * into a `Column`.
   */
  column(names: readonly string[]): Column {
    checkNames(names, "a column");
    return gather(this.#root, 0, names, []);
  }

  /** The canonical JSON document of the schema and the data, ending in a newline. */
  toJSON(): string {
    return `{"iris":"${DOCUMENT_VERSION}","schema":${schemaJSON(this.#root.schema)},"data":${valueJSON(this.#root, 0)}}\n`;
  }

  /** @internal The canonical JSON of the root record alone, without the document around it. */
  dataJSON(): string {
    return valueJSON(this.#root, 0);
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
    return selection.kind === "absent"
      ? undefined
      : copying([handle.name], () => copySelection(selection, bigint));
  }
}

/**
 * Why `column` breaks the promise of `handle`, or `undefined` when it keeps
 * it. An optional field needs a handle that allows it to be absent, and only
 * a `dyn` handle, whose values include `null`, holds absent elements.
 */
function handleMismatch(handle: Handle, column: ValueColumn): string | undefined {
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

const HANDLE_LEAVES: Readonly<Record<HandleValue, readonly ValueColumn["kind"][]>> = {
  int: ["int"],
  float: ["float"],
  num: ["int", "float"],
  string: ["string"],
  dyn: ["int", "float", "bool", "string", "record", "bigint", "variant"],
};
