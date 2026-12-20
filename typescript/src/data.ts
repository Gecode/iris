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
  handleMismatch,
  isHandle,
  readHandle,
  type BigIntViewOf,
  type Handle,
  type ViewOf,
} from "./handle.js";
import { plainRecord, valueJSON } from "./json.js";
import { copying } from "./narrowing.js";
import { checkNames, checkProjection, select, type Path } from "./navigate.js";
import { schemaJSON, type RecordSchema } from "./schema.js";
import { decode, type RecordColumn } from "./transfer.js";
import { rootView, type RecordView } from "./view.js";

export type { BigIntRecordValue, BigIntValue, RecordValue, Value, ValueOptions } from "./copy.js";
export type { Path, PathStep } from "./navigate.js";

/** The language version of the canonical documents that `toCanonicalJSON` renders. */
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
 * stay valid whatever is read next. `toJSON` gives the plain JSON value that
 * `JSON.stringify(data)` writes, `toPlainJSON` the same JSON as text with
 * exact ints, and `toCanonicalJSON` the canonical document. A path through an unknown field, a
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
   * A copy of the value at `path` from the root record, or of the entry
   * that a typed handle names.
   *
   * Indices select the elements of an array, and the rows and then the cells
   * of a matrix. A name selects a field of a record, or of the selected arm
   * of a variant, and `$tag` selects that arm's tag. A path that ends at an
   * absent optional value gives `null`.
   *
   * Through a handle, the result has the type that the handle promises: one
   * array for each array its path crosses, and for a `maybe` handle
   * `undefined` when the whole entry is absent and `null` for each absent
   * position below an array. A handle that does not fit the data's schema
   * throws `TypeError`, which means that it belongs to another reader spec.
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
      return this.#getHandle(key, bigint);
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

  /**
   * The root record as its plain JSON value, which `JSON.stringify(data)`
   * writes: a copy as `toObject()` gives it, except that a value of the Iris
   * type `bigint` is a string of its digits. An int beyond
   * `Number.MAX_SAFE_INTEGER` in magnitude throws `NarrowingError` with the
   * path of the first, where `toPlainJSON` and `toCanonicalJSON` write it
   * exactly.
   */
  toJSON(): RecordValue {
    return this.jsonValue([]);
  }

  /**
   * The plain JSON text of the root record, as `JSON.stringify(data)` would
   * write it, but with every int as its exact integer token, a float with
   * its fraction or exponent, and negative zero kept. It has no trailing
   * newline.
   */
  toPlainJSON(): string {
    return valueJSON(this.#root, 0, "plain");
  }

  /** The canonical JSON document of the schema and the data, ending in a newline. */
  toCanonicalJSON(): string {
    return `{"iris":"${DOCUMENT_VERSION}","schema":${schemaJSON(this.#root.schema)},"data":${this.dataJSON()}}\n`;
  }

  /**
   * @internal The plain JSON value of the root record, as `toJSON` gives it,
   * with `prefix` before the path of a `NarrowingError`.
   */
  jsonValue(prefix: Path): RecordValue {
    return copying(prefix, () => plainRecord(this.#root, 0));
  }

  /** @internal The canonical JSON of the root record alone, without the document around it. */
  dataJSON(): string {
    return valueJSON(this.#root, 0, "canonical");
  }

  #getHandle(handle: Handle, bigint: boolean): unknown {
    const mismatch = handleMismatch(handle, this.#root.schema);
    if (mismatch !== undefined) {
      throw new TypeError(
        `entry '${handle.path.join(".")}' does not match its handle: ${mismatch.detail}`,
      );
    }
    return readHandle(this.#root, handle, bigint);
  }
}
