// Conformance driver for the TypeScript package.
//
// Speaks the protocol in conformance/README.md, "Four driver commands",
// through the public gecode-iris API only, mirroring
// python/tests/conformance_driver.py and rust/iris-cli's iris-driver:
//
//   node test/conformance-driver.ts read SPEC INPUT --params '{"n": "3"}'
//   node test/conformance-driver.ts parse SPEC --library LIB --library LIB
//
// `respond` answers one request without writing anything, and `main` writes
// its answer. test/format-builder-driver.ts calls `respond` twice, with a
// format builder's spec and with the case's own, to compare the answers.
import { readFileSync } from "node:fs";
import {
  IrisError,
  languageVersion,
  Library,
  ResourceStop,
  Spec,
  type Selector,
} from "gecode-iris";

const SUPPORTED_VERSION = languageVersion();
const PARSE_SUCCESS = `{"iris":"${SUPPORTED_VERSION}","parsed":true}\n`;
// A request for another language version is a caller error, answered before
// any source is opened, as rust/iris-driver answers it.
const VERSION_REFUSAL = `${JSON.stringify({
  iris: SUPPORTED_VERSION,
  code: "E-CALL-VERSION",
  class: "caller",
  message: "unsupported language version",
  spec_span: null,
  input_span: null,
  path: null,
  instance: null,
  context: [],
})}\n`;
const INPUT_OPERATIONS: ReadonlySet<string> = new Set(["read", "read_all", "catalog", "dzn"]);
// The operations that take --selector.
const SELECTING_OPERATIONS: ReadonlySet<string> = new Set(["read", "dzn"]);
const INT64_MIN = -(2n ** 63n);
const INT64_MAX = 2n ** 63n - 1n;

const EXIT_SUCCESS = 0;
const EXIT_LANGUAGE_ERROR = 1;
export const EXIT_MISUSE = 2;
export const EXIT_HOST_FAILURE = 3;

/** The command line breaks the protocol. */
class Misuse extends Error {}

interface Request {
  readonly operation: string;
  readonly spec: string;
  /** The input path; `undefined` exactly for parse. */
  readonly input: string | undefined;
  readonly params: readonly (readonly [string, string])[];
  /** The library paths, in the order given. */
  readonly libraries: readonly string[];
  readonly dzn: boolean;
  /** The instance a read selects, or `undefined` for the only one. */
  readonly selector: Selector | undefined;
  /** The language version the caller asks for. */
  readonly version: string;
}

/** Loads the reader spec at a path with the host libraries. */
export type SpecLoader = (path: string, libraries: readonly Library[]) => Spec;

/** What the driver answers to one request. */
export interface Answer {
  /** The exit status. */
  readonly status: number;
  readonly stdout: string;
  readonly stderr: string;
  /** The error of a failed request, or the rejections of a catalog, in order. */
  readonly errors: readonly IrisError[];
}

/** Parses the reader spec at `path`, as `Spec.parse` reads a file. */
function parseFile(path: string, libraries: readonly Library[]): Spec {
  return Spec.parse(readFileSync(path), path, { libraries });
}

/** The answer of a driver that stops with `status` and writes `message` to stderr. */
export function failure(status: number, message: string): Answer {
  return { status, stdout: "", stderr: `conformance-driver: ${message}\n`, errors: [] };
}

/** The answer to a resource stop or an I/O failure of the host, with its stop document. */
function stop(kind: "resource" | "io", message: string): Answer {
  const document = { iris: SUPPORTED_VERSION, stop: { kind, message } };
  return { ...failure(EXIT_HOST_FAILURE, message), stdout: `${JSON.stringify(document)}\n` };
}

/** Whether `error` is a failed system call, as node:fs throws it. */
function isIoError(error: unknown): error is Error {
  return error instanceof Error && "syscall" in error;
}

/** Answers one request, reading its reader spec with `load`, and writes nothing. */
export function respond(args: readonly string[], load: SpecLoader = parseFile): Answer {
  let request: Request;
  try {
    request = parseRequest(args);
  } catch (error) {
    if (error instanceof Misuse) {
      return failure(EXIT_MISUSE, error.message);
    }
    throw error;
  }
  if (request.version !== SUPPORTED_VERSION) {
    return { status: EXIT_LANGUAGE_ERROR, stdout: VERSION_REFUSAL, stderr: "", errors: [] };
  }
  try {
    const { document, errors } = successDocument(request, load);
    return { status: EXIT_SUCCESS, stdout: document, stderr: "", errors };
  } catch (error) {
    if (error instanceof IrisError) {
      return {
        status: EXIT_LANGUAGE_ERROR,
        stdout: error.toCanonicalJSON(),
        stderr: "",
        errors: [error],
      };
    }
    if (error instanceof DOMException && error.name === "NotSupportedError") {
      // An operation that a later task implements is a transport gap.
      return failure(EXIT_MISUSE, error.message);
    }
    if (error instanceof ResourceStop) {
      return stop("resource", error.message);
    }
    if (isIoError(error)) {
      return stop("io", error.message);
    }
    return failure(
      EXIT_HOST_FAILURE,
      error instanceof Error ? `${error.name}: ${error.message}` : String(error),
    );
  }
}

/** Writes `answer` to stdout and stderr and sets the exit status. */
export function write(answer: Answer): void {
  process.stdout.write(answer.stdout);
  process.stderr.write(answer.stderr);
  process.exitCode = answer.status;
}

/** Answers one request, reading its reader spec with `load`. */
export function main(args: readonly string[], load: SpecLoader = parseFile): void {
  write(respond(args, load));
}

/** The success document, parse JSON, data JSON or dzn text, with a catalog's rejections. */
function successDocument(
  request: Request,
  load: SpecLoader,
): { document: string; errors: readonly IrisError[] } {
  if (request.operation === "catalog" && request.dzn) {
    throw new DOMException(
      "catalog data has no dzn form in Iris 1.0 (spec/1.0/data.md)",
      "NotSupportedError",
    );
  }
  const libraries = request.libraries.map((path) => Library.parse(readFileSync(path), path));
  const spec = load(request.spec, libraries);
  if (request.input === undefined) {
    return { document: PARSE_SUCCESS, errors: [] };
  }
  const input = readFileSync(request.input);
  const options = { params: request.params };
  if (request.operation === "catalog") {
    const catalog = spec.catalog(input, request.input, options);
    const errors = [...catalog].flatMap((entry) =>
      entry.rejection === null ? [] : [entry.rejection],
    );
    return { document: catalog.toCanonicalJSON(), errors };
  }
  if (request.operation === "read_all") {
    return { document: spec.readAll(input, request.input, options).toCanonicalJSON(), errors: [] };
  }
  const selected =
    request.selector === undefined ? options : { ...options, selector: request.selector };
  const document = request.dzn
    ? spec.dzn(input, request.input, selected)
    : spec.read(input, request.input, selected).toCanonicalJSON();
  return { document, errors: [] };
}

function parseRequest(args: readonly string[]): Request {
  const [operation, ...rest] = args;
  if (operation === undefined || (operation !== "parse" && !INPUT_OPERATIONS.has(operation))) {
    throw new Misuse("expected parse, read, read_all, catalog, or dzn");
  }
  const arity = operation === "parse" ? 1 : 2;
  const paths = rest.slice(0, arity);
  if (paths.length < arity || paths.some((path) => path.startsWith("--"))) {
    const expected = arity === 2 ? "a reader-spec path and an input path" : "a reader-spec path";
    throw new Misuse(`${operation} requires ${expected}`);
  }
  const allowed = new Set([
    "--params",
    "--version",
    "--library",
    ...(operation === "catalog" ? ["--format"] : []),
    ...(SELECTING_OPERATIONS.has(operation) ? ["--selector"] : []),
  ]);
  const { options, libraries } = parseOptions(rest.slice(arity), allowed);

  const params = parseParams(options.get("--params") ?? "{}");
  if (operation === "parse" && params.length > 0) {
    throw new Misuse("parse does not accept caller parameters");
  }
  const output = options.get("--format") ?? "json";
  if (output !== "json" && output !== "dzn") {
    throw new Misuse("expected catalog format json or dzn");
  }
  const [spec = "", input] = paths;
  return {
    operation,
    spec,
    input: arity === 2 ? input : undefined,
    params,
    libraries,
    dzn: operation === "dzn" || output === "dzn",
    selector: options.has("--selector")
      ? parseSelector(options.get("--selector") ?? "")
      : undefined,
    version: options.get("--version") ?? SUPPORTED_VERSION,
  };
}

/**
 * Reads `--name value` pairs, each allowed name at most once but the
 * repeatable `--library`, whose values are kept in order.
 */
function parseOptions(
  args: readonly string[],
  allowed: ReadonlySet<string>,
): { options: Map<string, string>; libraries: string[] } {
  const options = new Map<string, string>();
  const libraries: string[] = [];
  for (let index = 0; index < args.length; index += 2) {
    const name = args[index] ?? "";
    if (!allowed.has(name)) {
      throw new Misuse(`unexpected argument ${name}`);
    }
    if (options.has(name)) {
      throw new Misuse(`duplicate option ${name}`);
    }
    const value = args[index + 1];
    if (value === undefined) {
      throw new Misuse(`missing value for ${name}`);
    }
    if (name === "--library") {
      libraries.push(value);
    } else {
      options.set(name, value);
    }
  }
  return { options, libraries };
}

/**
 * Decodes a JSON object of strings with unique names, in source order.
 * JSON.parse validates the text, but its object keeps only the last of
 * duplicate names and moves integer-like keys first, so the members come
 * from the tokens of the validated text.
 */
function parseParams(text: string): [string, string][] {
  try {
    JSON.parse(text);
  } catch (error) {
    throw new Misuse(`invalid params: ${error instanceof Error ? error.message : String(error)}`);
  }
  const tokens = new JsonTokens(text);
  if (!tokens.accept("{")) {
    throw new Misuse("invalid params: expected a string-to-string parameter object");
  }
  const pairs: [string, string][] = [];
  const names = new Set<string>();
  if (!tokens.accept("}")) {
    do {
      const name = tokens.string();
      if (name === undefined || !tokens.accept(":")) {
        throw new Misuse("invalid params: expected a parameter name");
      }
      const value = tokens.string();
      if (value === undefined) {
        throw new Misuse(`invalid params: parameter '${name}' is not a string`);
      }
      if (names.has(name)) {
        throw new Misuse("invalid params: duplicate parameter");
      }
      if (!name.isWellFormed() || !value.isWellFormed()) {
        throw new Misuse("invalid params: parameters must be valid Unicode");
      }
      names.add(name);
      pairs.push([name, value]);
    } while (tokens.accept(","));
    if (!tokens.accept("}")) {
      throw new Misuse("invalid params: expected the end of the parameter object");
    }
  }
  if (!tokens.atEnd()) {
    throw new Misuse("invalid params: unexpected text after the parameter object");
  }
  return pairs;
}

/**
 * Decodes a selector object with exactly one of `index`, a nonnegative
 * signed 64-bit int, `key_int`, a signed 64-bit int, or `key_string`, a
 * string, keeping every digit of an int.
 */
function parseSelector(text: string): Selector {
  try {
    JSON.parse(text);
  } catch (error) {
    throw new Misuse(`invalid selector: ${error instanceof Error ? error.message : String(error)}`);
  }
  const tokens = new JsonTokens(text);
  const name = tokens.accept("{") ? tokens.string() : undefined;
  if (name === undefined || !tokens.accept(":")) {
    throw new Misuse("invalid selector: expected exactly one of index, key_int or key_string");
  }
  let selector: Selector | undefined;
  if (name === "key_string") {
    const key = tokens.string();
    selector = key !== undefined && key.isWellFormed() ? { key } : undefined;
  } else if (name === "index" || name === "key_int") {
    const value = tokens.integer();
    const low = name === "index" ? 0n : INT64_MIN;
    if (value !== undefined && value >= low && value <= INT64_MAX) {
      selector = name === "index" ? { index: value } : { key: value };
    }
  }
  if (selector === undefined) {
    throw new Misuse(`invalid selector: '${name}' has the wrong type or range`);
  }
  if (!tokens.accept("}") || !tokens.atEnd()) {
    throw new Misuse("invalid selector: expected exactly one of index, key_int or key_string");
  }
  return selector;
}

/** The tokens of JSON text that JSON.parse has accepted, read from the front. */
class JsonTokens {
  static readonly #WHITESPACE = /[ \t\n\r]*/y;
  static readonly #STRING = /"(?:[^"\\]|\\.)*"/y;
  static readonly #INTEGER = /-?(?:0|[1-9][0-9]*)(?![.eE0-9])/y;
  readonly #text: string;
  #position = 0;

  constructor(text: string) {
    this.#text = text;
  }

  /** Consumes `punctuation` if it is the next token. */
  accept(punctuation: string): boolean {
    this.#skipWhitespace();
    if (!this.#text.startsWith(punctuation, this.#position)) {
      return false;
    }
    this.#position += punctuation.length;
    return true;
  }

  /** Consumes and decodes the next token if it is a string. */
  string(): string | undefined {
    this.#skipWhitespace();
    const pattern = JsonTokens.#STRING;
    pattern.lastIndex = this.#position;
    const match = pattern.exec(this.#text);
    if (match === null) {
      return undefined;
    }
    this.#position = pattern.lastIndex;
    const decoded: unknown = JSON.parse(match[0]);
    return String(decoded);
  }

  /** Consumes the next token if it is an integer, without fraction or exponent. */
  integer(): bigint | undefined {
    this.#skipWhitespace();
    const pattern = JsonTokens.#INTEGER;
    pattern.lastIndex = this.#position;
    const match = pattern.exec(this.#text);
    if (match === null) {
      return undefined;
    }
    this.#position = pattern.lastIndex;
    return BigInt(match[0]);
  }

  atEnd(): boolean {
    this.#skipWhitespace();
    return this.#position === this.#text.length;
  }

  #skipWhitespace(): void {
    const pattern = JsonTokens.#WHITESPACE;
    pattern.lastIndex = this.#position;
    pattern.exec(this.#text);
    this.#position = pattern.lastIndex;
  }
}

// Runs last, once the class declarations above are initialized.
if (import.meta.main) {
  main(process.argv.slice(2));
}
