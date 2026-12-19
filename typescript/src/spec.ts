import { BoundSpec } from "./backend.js";
import type { CallSites } from "./call-sites.js";
import { Data } from "./data.js";
import { IrisError } from "./errors.js";
import { Catalog, Instances } from "./instances.js";

/** Caller parameters: an object of strings, or name/value pairs applied in order. */
export type Params = Readonly<Record<string, string>> | Iterable<readonly [string, string]>;

export interface ReadOptions {
  readonly params?: Params;
}

/**
 * A host library: its text or UTF-8 bytes, which declare one `library` and
 * its constants, and its origin.
 */
export type Library = readonly [text: string | Uint8Array, origin: string];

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

const utf8 = new TextEncoder();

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

  private constructor(bound: BoundSpec, sites: CallSites | null = null) {
    this.#bound = bound;
    this.#sites = sites;
  }

  /**
   * Parses and checks a reader spec given as text or UTF-8 bytes, after the
   * libraries of `options.libraries`, each of which may fail first.
   */
  static parse(
    text: string | Uint8Array,
    origin: string = "<string>",
    options: ParseOptions = {},
  ): Spec {
    // A copy, so the caller may reuse the bytes after parsing. The Uint8Array
    // constructor copies; a subclass's slice, such as Buffer's, may not.
    const source = text instanceof Uint8Array ? new Uint8Array(text) : toBytes(text, "spec text");
    const libraries = libraryFrame(options.libraries);
    return new Spec(new BoundSpec(source, checkedText(origin, "origin"), libraries));
  }

  /**
   * @internal Parses the text a spec builder printed. Its errors, and those
   * of its reads, name the call site of their statement.
   */
  static parseBuilt(text: string, origin: string, sites: CallSites): Spec {
    return located(
      sites,
      () => new Spec(new BoundSpec(toBytes(text, "spec text"), origin, new Uint8Array()), sites),
    );
  }

  /**
   * Reads one instance from input text or bytes: the one that
   * `options.selector` selects, or else the only one. A selector that is
   * neither form throws `TypeError`, and a negative index or a value outside
   * the signed 64-bit range `RangeError`.
   */
  read(input: Uint8Array | string, origin: string = "<input>", options: SelectOptions = {}): Data {
    const selector = options.selector === undefined ? undefined : selectorJSON(options.selector);
    return this.#run(input, origin, options, (bound, bytes, at, params) =>
      Data.fromTransfer(bound.read(bytes, at, params, selector)),
    );
  }

  /**
   * Reads one instance with the same arguments as `read` and returns the
   * dzn text of the Specification's export, which the WebAssembly module
   * renders. A schema without a dzn form throws an `IrisError`.
   */
  dzn(input: Uint8Array | string, origin: string = "<input>", options: SelectOptions = {}): string {
    const selector = options.selector === undefined ? undefined : selectorJSON(options.selector);
    return this.#run(input, origin, options, (bound, bytes, at, params) =>
      bound.dzn(bytes, at, params, selector),
    );
  }

  /** Reads every instance of an input, with the same arguments as `read` but no selector. */
  readAll(
    input: Uint8Array | string,
    origin: string = "<input>",
    options: ReadOptions = {},
  ): Instances {
    return this.#run(input, origin, options, (bound, bytes, at, params) =>
      Instances.fromFrame(bound.readAll(bytes, at, params)),
    );
  }

  /** Lists the instances in an input, with the same arguments as `readAll`. */
  catalog(
    input: Uint8Array | string,
    origin: string = "<input>",
    options: ReadOptions = {},
  ): Catalog {
    return this.#run(input, origin, options, (bound, bytes, at, params) =>
      Catalog.fromJSON(bound.catalog(bytes, at, params), this.#sites),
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
    operation: (bound: BoundSpec, bytes: Uint8Array, origin: string, params: string[]) => T,
  ): T {
    if (this.#bound === undefined) {
      throw new TypeError("the spec has been disposed");
    }
    const bound = this.#bound;
    const params = flattenParams(options.params);
    const bytes = toBytes(input, "input");
    const checkedOrigin = checkedText(origin, "origin");
    const run = (): T => operation(bound, bytes, checkedOrigin, params);
    return this.#sites === null ? run() : located(this.#sites, run);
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

function toBytes(source: string | Uint8Array, name: string): Uint8Array {
  if (source instanceof Uint8Array) {
    return source;
  }
  return utf8.encode(checkedText(source, name));
}

/** Rejects lone surrogates, which UTF-8 would otherwise replace with U+FFFD. */
function checkedText(text: unknown, name: string): string {
  if (typeof text !== "string") {
    throw new TypeError(`${name} must be a string`);
  }
  if (!text.isWellFormed()) {
    throw new TypeError(`${name} is not well-formed Unicode`);
  }
  return text;
}

/**
 * The library frame of rust/iris-js: each origin and text as UTF-8, after its
 * unsigned 32-bit little-endian length. Text bytes are copied into the frame.
 */
function libraryFrame(libraries: Iterable<Library> | undefined): Uint8Array {
  if (libraries === undefined) {
    return new Uint8Array();
  }
  if (typeof libraries !== "object" || libraries === null || !(Symbol.iterator in libraries)) {
    throw new TypeError("libraries must be an iterable of [text, origin] pairs");
  }
  const chunks: Uint8Array[] = [];
  for (const library of libraries) {
    if (!Array.isArray(library) || library.length !== 2) {
      throw new TypeError("each library must be a [text, origin] pair");
    }
    const [text, origin]: unknown[] = library;
    if (typeof text !== "string" && !(text instanceof Uint8Array)) {
      throw new TypeError("library text must be a string or a Uint8Array");
    }
    chunks.push(toBytes(checkedText(origin, "a library origin"), "a library origin"));
    chunks.push(toBytes(text, "library text"));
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
