// The whole-file results: every instance of an input, and the catalog of
// its instances.
import { rejection } from "./backend.js";
import type { CallSites } from "./call-sites.js";
import { Data, DOCUMENT_VERSION, type RecordValue } from "./data.js";
import type { IrisError } from "./errors.js";
import { copying, safeNumber } from "./narrowing.js";
import type { Path } from "./navigate.js";
import { schemaJSON, type RecordSchema } from "./schema.js";
import { decodeSchema } from "./transfer.js";

/**
 * Every instance of an input in input order, as `Spec.readAll` returns them,
 * each a complete record with the shared prefix fields.
 */
export class Instances implements Iterable<Data> {
  /** The schema of each instance's record, even when there is none. */
  readonly schema: RecordSchema;
  readonly #items: readonly Data[];

  private constructor(schema: RecordSchema, items: readonly Data[]) {
    this.schema = schema;
    this.#items = items;
  }

  /**
   * @internal Decodes the frame of rust/iris-js: the instance count, the
   * length and bytes of the instance schema in the transfer layout, then the
   * length and transfer bytes of each instance, every number an unsigned
   * 32-bit little-endian integer.
   */
  static fromFrame(frame: Uint8Array): Instances {
    const view = new DataView(frame.buffer, frame.byteOffset, frame.byteLength);
    let at = 0;
    const take = (): Uint8Array => {
      const length = view.getUint32(at, true);
      const bytes = frame.subarray(at + 4, at + 4 + length);
      if (bytes.length !== length) {
        throw new Error("malformed instance frame");
      }
      at += 4 + length;
      return bytes;
    };
    const count = view.getUint32(0, true);
    at = 4;
    const schema = decodeSchema(take());
    if (schema.kind !== "record") {
      throw new Error("malformed instance frame");
    }
    const items: Data[] = [];
    for (let index = 0; index < count; index++) {
      items.push(Data.fromTransfer(take()));
    }
    if (at !== frame.length) {
      throw new Error("malformed instance frame");
    }
    return new Instances(schema, Object.freeze(items));
  }

  /** The number of instances. */
  get length(): number {
    return this.#items.length;
  }

  /**
   * The instance at an index, counting from the end when negative, or
   * `undefined`. An index that is not a safe integer throws `TypeError`.
   */
  at(index: number): Data | undefined {
    return this.#items.at(checkedIndex(index));
  }

  [Symbol.iterator](): Iterator<Data> {
    return this.#items[Symbol.iterator]();
  }

  /**
   * The plain JSON value of each instance, as `Data.toJSON` gives it, which
   * `JSON.stringify(instances)` writes as an array. The path of a
   * `NarrowingError` starts with the instance's index.
   */
  toJSON(): RecordValue[] {
    return this.#items.map((item, index) => item.jsonValue([index]));
  }

  /** The plain JSON text of every instance as an array, as `Data.toPlainJSON` writes each. */
  toPlainJSON(): string {
    return `[${this.#items.map((item) => item.toPlainJSON()).join(",")}]`;
  }

  /** The canonical JSON document of every instance, ending in a newline. */
  toCanonicalJSON(): string {
    const data = this.#items.map((item) => item.dataJSON()).join(",");
    return `{"iris":"${DOCUMENT_VERSION}","schema":{"array":${schemaJSON(this.schema)}},"data":[${data}]}\n`;
  }
}

/** The key of an instance, typed as its key path is: an int never equals a string. */
export type InstanceKey =
  | { readonly type: "int"; readonly value: bigint }
  | { readonly type: "string"; readonly value: string };

/** One instance of a `Catalog`. */
export interface CatalogEntry {
  /** The index of the instance in the input, counted from 0. */
  readonly index: number;
  /** The instance's key, or `null` without a key path or when the key is absent. */
  readonly key: InstanceKey | null;
  /** The instance's first failed check, or `null` when every check held. */
  readonly rejection: IrisError | null;
}

/**
 * The instances of an input in input order, with their keys and first failed
 * checks, as `Spec.catalog` lists them. It holds no instance data.
 */
export class Catalog implements Iterable<CatalogEntry> {
  readonly #document: string;
  readonly #entries: readonly CatalogEntry[];

  private constructor(document: string, entries: readonly CatalogEntry[]) {
    this.#document = document;
    this.#entries = entries;
  }

  /**
   * @internal Reads the catalog JSON of rust/iris-js, whose rejections are
   * language envelopes; `sites` locates them for a built spec.
   */
  static fromJSON(text: string, sites: CallSites | null): Catalog {
    const parsed: unknown = JSON.parse(text);
    const document: unknown = member(parsed, "document");
    const entries: unknown = member(parsed, "entries");
    if (typeof document !== "string" || !Array.isArray(entries)) {
      throw new Error("malformed catalog");
    }
    return new Catalog(
      document,
      Object.freeze(entries.map((entry: unknown) => catalogEntry(entry, sites))),
    );
  }

  /** The number of instances. */
  get length(): number {
    return this.#entries.length;
  }

  /**
   * The entry at an index, counting from the end when negative, or
   * `undefined`. An index that is not a safe integer throws `TypeError`.
   */
  at(index: number): CatalogEntry | undefined {
    return this.#entries.at(checkedIndex(index));
  }

  [Symbol.iterator](): Iterator<CatalogEntry> {
    return this.#entries[Symbol.iterator]();
  }

  /**
   * The canonical JSON catalog document as a plain object, which
   * `JSON.stringify(catalog)` writes. An int key is a `number`, as an int is
   * in `Data.toJSON`: a key beyond `Number.MAX_SAFE_INTEGER` in magnitude
   * throws `NarrowingError` with the path `["catalog", index, "key",
   * "value"]`, where `toCanonicalJSON` writes it exactly.
   */
  toJSON(): RecordValue {
    return {
      catalog: this.#entries.map((entry, index) => entryJSON(entry, ["catalog", index])),
      iris: DOCUMENT_VERSION,
    };
  }

  /** The canonical JSON catalog document, ending in a newline. */
  toCanonicalJSON(): string {
    return this.#document;
  }
}

/**
 * The plain object of a catalog entry, in the canonical document's member
 * order, with `path` before the path of a `NarrowingError`.
 */
function entryJSON(entry: CatalogEntry, path: Path): RecordValue {
  const { index, key } = entry;
  const failure = entry.rejection === null ? null : entry.rejection.toJSON();
  if (key === null) {
    return { index, rejection: failure };
  }
  const value =
    key.type === "int"
      ? copying([...path, "key", "value"], () => safeNumber(key.value))
      : key.value;
  return { index, key: { type: key.type, value }, rejection: failure };
}

function catalogEntry(entry: unknown, sites: CallSites | null): CatalogEntry {
  const index: unknown = member(entry, "index");
  const key: unknown = member(entry, "key");
  const envelope: unknown = member(entry, "rejection");
  if (typeof index !== "number" || !Number.isSafeInteger(index)) {
    throw new Error("malformed catalog entry");
  }
  if (envelope === null) {
    return Object.freeze({ index, key: instanceKey(key), rejection: null });
  }
  // An `Error` costs far more than its envelope, so it is built when the
  // caller first looks at it.
  let failed: IrisError | null = null;
  return Object.freeze({
    index,
    key: instanceKey(key),
    get rejection(): IrisError {
      if (failed === null) {
        const error = rejection(envelope);
        failed = sites === null ? error : error.locate(sites);
      }
      return failed;
    },
  });
}

/** `{"int": DIGITS}` or `{"string": TEXT}`, or `null`. */
function instanceKey(key: unknown): InstanceKey | null {
  if (key === null) {
    return null;
  }
  const digits: unknown = member(key, "int");
  if (typeof digits === "string") {
    return Object.freeze({ type: "int", value: BigInt(digits) });
  }
  const text: unknown = member(key, "string");
  if (typeof text === "string") {
    return Object.freeze({ type: "string", value: text });
  }
  throw new Error("malformed instance key");
}

function member(value: unknown, name: string): unknown {
  return typeof value === "object" && value !== null ? Reflect.get(value, name) : undefined;
}

/** `index`, which must be a safe integer, as the views' `at` requires. */
function checkedIndex(index: number): number {
  if (!Number.isSafeInteger(index)) {
    throw new TypeError("an index is an integer");
  }
  return index;
}
