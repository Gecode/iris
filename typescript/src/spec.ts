import { BoundSpec } from "./backend.js";
import type { CallSites } from "./call-sites.js";
import { Data } from "./data.js";
import { IrisError, ResourceStop } from "./errors.js";
import { Catalog, Instances } from "./instances.js";
import { Library } from "./library.js";
import type { RecordSchema, Schema } from "./schema.js";
import { checkedText, toBytes, utf8 } from "./text.js";
import { decodeSchema } from "./transfer.js";

/** Caller parameters: an object of strings, or name/value pairs applied in order. */
export type Params = Readonly<Record<string, string>> | Iterable<readonly [string, string]>;

export interface ReadOptions {
  readonly params?: Params;
  /**
   * The work budget: a nonnegative integer within 64 bits. An operation
   * that spends it throws `ResourceStop` with the reason `"work"`.
   */
  readonly maxWork?: number | bigint;
  /**
   * A signal that is already aborted when the operation starts stops it
   * with `ResourceStop` and the reason `"cancelled"`. A read runs to its end
   * once it starts, since JavaScript cannot abort it while it runs.
   */
  readonly signal?: AbortSignal;
}

export interface ParseOptions {
  /** The libraries a spec's qualified names may use, registered in order. */
  readonly libraries?: Iterable<Library>;
}

/**
 * The instance a read selects: the one at an index counted from 0, or the
 * one whose key is an int, given as a `number` or `bigint`, or a string.
 */
export type Selector =
  | { readonly index: number | bigint }
  | { readonly key: number | bigint | string };

export interface SelectOptions extends ReadOptions {
  /** Without a selector, the input must hold exactly one instance. */
  readonly selector?: Selector;
}

const INT64_MIN = -(2n ** 63n);
const INT64_MAX = 2n ** 63n - 1n;
const UINT64_MAX = 2n ** 64n - 1n;

/**
 * A parsed and checked reader spec, read any number of times.
 *
 * Disposing a spec releases its WebAssembly memory early; later use throws
 * `TypeError`. A spec that is never disposed is released when it is
 * garbage-collected. A spec keeps its text and origin, so it keeps working
 * when the package replaces the WebAssembly instance.
 */
export class Spec {
  #bound: BoundSpec | undefined;
  readonly #sites: CallSites | null;
  readonly #libraries: readonly Library[];
  #schema: RecordSchema | undefined;
  #keySchema: Schema | null | undefined;

  private constructor(
    bound: BoundSpec,
    libraries: readonly Library[],
    sites: CallSites | null = null,
  ) {
    this.#bound = bound;
    this.#libraries = libraries;
    this.#sites = sites;
  }

  /**
   * Parses and checks a reader spec given as text or UTF-8 bytes. The
   * libraries of `options.libraries` are registered in order before any
   * name resolves; a missing, duplicated or reserved namespace and an
   * unknown member throw `IrisError`, and a value that is not a `Library`
   * throws `TypeError`.
   */
  static parse(
    text: string | Uint8Array,
    origin: string = "<string>",
    options: ParseOptions = {},
  ): Spec {
    // A copy, so the caller may reuse the bytes after parsing. The Uint8Array
    // constructor copies; a subclass's slice, such as Buffer's, may not.
    const source = text instanceof Uint8Array ? new Uint8Array(text) : toBytes(text, "spec text");
    const libraries = checkedLibraries(options.libraries);
    return new Spec(
      new BoundSpec(source, checkedText(origin, "origin"), libraryFrame(libraries)),
      libraries,
    );
  }

  /**
   * @internal Parses the text a spec builder printed. Its errors, and those
   * of its reads, name the call site of their statement.
   */
  static parseBuilt(
    text: string,
    origin: string,
    sites: CallSites,
    libraries?: Iterable<Library>,
  ): Spec {
    const checked = checkedLibraries(libraries);
    return located(
      sites,
      () =>
        new Spec(
          new BoundSpec(toBytes(text, "spec text"), origin, libraryFrame(checked)),
          checked,
          sites,
        ),
    );
  }

  /** The text the spec was parsed from. */
  get source(): string {
    return this.#live().source;
  }

  /** The libraries the spec was parsed with, in order. */
  get libraries(): readonly Library[] {
    return this.#libraries;
  }

  /** The schema of the root record that a read gives. */
  get schema(): RecordSchema {
    if (this.#schema === undefined) {
      const schema = decodeSchema(this.#live().schema());
      if (schema.kind !== "record") {
        throw new Error("the schema of a read is not a record");
      }
      this.#schema = schema;
    }
    return this.#schema;
  }

  /** The schema of the instance key, or `null` when the spec declares no key. */
  get keySchema(): Schema | null {
    if (this.#keySchema === undefined) {
      const bytes = this.#live().keySchema();
      this.#keySchema = bytes === undefined ? null : decodeSchema(bytes);
    }
    return this.#keySchema;
  }

  /**
   * Reads one instance from input text or bytes: the one that
   * `options.selector` selects, or else the only one. A selector that is
   * neither form throws `TypeError`, and a negative index or a value outside
   * the signed 64-bit range `RangeError`.
   */
  read(input: Uint8Array | string, origin: string = "<input>", options: SelectOptions = {}): Data {
    const selector = options.selector === undefined ? undefined : selectorJSON(options.selector);
    return this.#run(input, origin, options, (bound, bytes, at, params, maxWork) =>
      Data.fromTransfer(bound.read(bytes, at, params, selector, maxWork)),
    );
  }

  /**
   * Reads one instance with the same arguments as `read` and returns the
   * dzn text of the Specification's export, which the WebAssembly module
   * renders. A schema without a dzn form throws an `IrisError`.
   */
  dzn(input: Uint8Array | string, origin: string = "<input>", options: SelectOptions = {}): string {
    const selector = options.selector === undefined ? undefined : selectorJSON(options.selector);
    return this.#run(input, origin, options, (bound, bytes, at, params, maxWork) =>
      bound.dzn(bytes, at, params, selector, maxWork),
    );
  }

  /** Reads every instance of an input, with the same arguments as `read` but no selector. */
  readAll(
    input: Uint8Array | string,
    origin: string = "<input>",
    options: ReadOptions = {},
  ): Instances {
    return this.#run(input, origin, options, (bound, bytes, at, params, maxWork) =>
      Instances.fromFrame(bound.readAll(bytes, at, params, maxWork)),
    );
  }

  /** Lists the instances in an input, with the same arguments as `readAll`. */
  catalog(
    input: Uint8Array | string,
    origin: string = "<input>",
    options: ReadOptions = {},
  ): Catalog {
    return this.#run(input, origin, options, (bound, bytes, at, params, maxWork) =>
      Catalog.fromJSON(bound.catalog(bytes, at, params, maxWork), this.#sites),
    );
  }

  [Symbol.dispose](): void {
    this.#bound?.dispose();
    this.#bound = undefined;
  }

  #run<T>(
    input: Uint8Array | string,
    origin: string,
    options: ReadOptions,
    operation: (
      bound: BoundSpec,
      bytes: Uint8Array,
      origin: string,
      params: string[],
      maxWork: bigint | undefined,
    ) => T,
  ): T {
    const bound = this.#live();
    if (typeof options !== "object" || options === null) {
      throw new TypeError("options must be an object");
    }
    const params = flattenParams(options.params);
    const maxWork = checkedMaxWork(options.maxWork);
    const bytes = toBytes(input, "input");
    const checkedOrigin = checkedText(origin, "origin");
    checkSignal(options.signal);
    const run = (): T => operation(bound, bytes, checkedOrigin, params, maxWork);
    return this.#sites === null ? run() : located(this.#sites, run);
  }

  #live(): BoundSpec {
    if (this.#bound === undefined) {
      throw new TypeError("the spec has been disposed");
    }
    return this.#bound;
  }
}

/** The work budget of `maxWork`, a nonnegative integer within 64 bits. */
function checkedMaxWork(maxWork: unknown): bigint | undefined {
  if (maxWork === undefined) {
    return undefined;
  }
  const budget =
    typeof maxWork === "bigint"
      ? maxWork
      : typeof maxWork === "number" && Number.isSafeInteger(maxWork)
        ? BigInt(maxWork)
        : undefined;
  if (budget === undefined) {
    throw new TypeError("maxWork must be a safe integer or a bigint");
  }
  if (budget < 0n || budget > UINT64_MAX) {
    throw new RangeError("maxWork must be a nonnegative integer within 64 bits");
  }
  return budget;
}

/** Stops an operation whose signal is already aborted, before it starts. */
function checkSignal(signal: unknown): void {
  if (signal === undefined) {
    return;
  }
  if (!(signal instanceof AbortSignal)) {
    throw new TypeError("signal must be an AbortSignal");
  }
  if (signal.aborted) {
    throw ResourceStop.create("cancelled", "reading cancelled by host");
  }
}

/** Runs `operation`, giving a language error the call site of its statement. */
function located<T>(sites: CallSites, operation: () => T): T {
  try {
    return operation();
  } catch (error) {
    throw error instanceof IrisError ? error.locate(sites) : error;
  }
}

/** The selector JSON of rust/iris-js, with exact digits for every int. */
function selectorJSON(selector: Selector): string {
  if (typeof selector !== "object" || selector === null) {
    throw new TypeError("a selector is an object with an index or a key");
  }
  const hasIndex = Object.hasOwn(selector, "index");
  const hasKey = Object.hasOwn(selector, "key");
  if (hasIndex === hasKey) {
    throw new TypeError("a selector has exactly one of index and key");
  }
  const value: unknown = Reflect.get(selector, hasIndex ? "index" : "key");
  if (hasKey && typeof value === "string") {
    return JSON.stringify({ key_string: checkedText(value, "a key") });
  }
  const int =
    typeof value === "bigint"
      ? value
      : typeof value === "number" && Number.isInteger(value)
        ? BigInt(value)
        : undefined;
  if (int === undefined) {
    throw new TypeError(hasIndex ? "an index is an integer" : "a key is an integer or a string");
  }
  if (int < (hasIndex ? 0n : INT64_MIN) || int > INT64_MAX) {
    throw new RangeError(
      hasIndex
        ? "an index is between 0 and 2^63 - 1"
        : "an int key is within the signed 64-bit range",
    );
  }
  return `{"${hasIndex ? "index" : "key_int"}":${int.toString()}}`;
}

/** The libraries of `Spec.parse`, which must all be `Library` objects. */
function checkedLibraries(libraries: Iterable<Library> | undefined): readonly Library[] {
  if (libraries === undefined) {
    return Object.freeze([]);
  }
  if (typeof libraries !== "object" || libraries === null || !(Symbol.iterator in libraries)) {
    throw new TypeError("libraries must be an iterable of Library objects");
  }
  const checked = [...libraries];
  // The types promise libraries, but JavaScript callers may pass anything.
  if (!checked.every((library: unknown) => library instanceof Library)) {
    throw new TypeError(
      "each library must be a Library from Library.parse or Library.fromConstants",
    );
  }
  return Object.freeze(checked);
}

/**
 * The library frame of rust/iris-js: each library's origin and portable
 * declaration as UTF-8, after its unsigned 32-bit little-endian length. A
 * typed table is the parse of its own declaration, so the module rebuilds
 * the same library from it.
 */
function libraryFrame(libraries: readonly Library[]): Uint8Array {
  const chunks: Uint8Array[] = [];
  for (const library of libraries) {
    chunks.push(utf8.encode(library.origin), utf8.encode(library.declaration));
  }
  const frame = new Uint8Array(chunks.reduce((total, chunk) => total + 4 + chunk.length, 0));
  const view = new DataView(frame.buffer);
  let at = 0;
  for (const chunk of chunks) {
    view.setUint32(at, chunk.length, true);
    frame.set(chunk, at + 4);
    at += 4 + chunk.length;
  }
  return frame;
}

function flattenParams(params: Params | undefined): string[] {
  if (params === undefined) {
    return [];
  }
  if (typeof params !== "object" || params === null) {
    throw new TypeError("params must be an object or an iterable of name/value pairs");
  }
  const pairs: Iterable<readonly unknown[]> =
    Symbol.iterator in params ? params : Object.entries(params);
  const flattened: string[] = [];
  for (const pair of pairs) {
    if (!Array.isArray(pair) || pair.length !== 2) {
      throw new TypeError("each parameter must be a [name, value] pair");
    }
    const [name, value]: unknown[] = pair;
    flattened.push(
      checkedText(name, "a parameter name"),
      checkedText(value, `parameter '${String(name)}'`),
    );
  }
  return flattened;
}
