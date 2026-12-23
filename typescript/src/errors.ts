import { formatCallSite, type CallSite, type CallSites } from "./call-sites.js";
import type { RecordValue } from "./copy.js";
import type { NarrowTarget } from "./narrowing.js";
import { pathText, type Path, type PathStep } from "./navigate.js";

/** Separates the call site line from the summary of an earlier rejected instance. */
const EARLIER_REJECTION = "\n  after an earlier error in the instance: ";

/**
 * The bytes an error selects in a reader spec or an input, with the line and
 * column, counted from 1, at which they start. A missing token has an empty
 * span where it should be.
 */
export interface Span {
  /** The file name or other origin given to `Spec.parse` or `Spec.read`. */
  readonly origin: string | null;
  /** The byte offset of the first selected byte. */
  readonly start: number;
  /** The byte offset after the last selected byte. */
  readonly end: number;
  readonly line: number;
  /** The byte column of `start`. */
  readonly column: number;
}

/** A value that took part in an error, such as one side of a failed comparison. */
export interface Witness {
  readonly path: Path;
  readonly inputSpan: Span | null;
}

/**
 * The class of a language error, which the Specification registers with its
 * code: a problem in the reader spec or a library (`source`), in the call
 * (`caller`), in the input's tokens (`input`) or structure (`structure`), a
 * failed check (`check`), a failed evaluation (`evaluation`), or data
 * without an export form (`export`).
 */
export type ErrorClass =
  | "source"
  | "caller"
  | "input"
  | "structure"
  | "check"
  | "evaluation"
  | "export";

const ERROR_CLASSES: ReadonlySet<string> = new Set([
  "source",
  "caller",
  "input",
  "structure",
  "check",
  "evaluation",
  "export",
]);

/**
 * An Iris language error, from parsing a reader spec or from reading an input.
 *
 * The fields come from the canonical error document, which
 * `toCanonicalJSON()` returns unchanged. An error from a spec made with `gecode-iris/build`
 * also names the call site of its statement.
 */
export class IrisError extends Error {
  override readonly name = "IrisError" as const;
  /** The stable error code, such as `E-CHECK-FAILED`. */
  readonly code: string;
  /** The class that the Specification registers for the code, such as `"check"`. */
  readonly errorClass: ErrorClass;
  /** The input bytes the error selects, for an error found while reading an input. */
  readonly inputSpan: Span | null;
  /** The reader spec bytes responsible for the error. */
  readonly specSpan: Span | null;
  /**
   * The path of the value the error is about, such as
   * `["jobs", 0, "steps", 1, "machine"]`, or `null` when none applies.
   */
  readonly path: Path | null;
  /** The index of the instance being read, counted from 0, or `null` outside an instance. */
  readonly instance: number | null;
  /** The other values that took part in the error, in order. */
  readonly context: readonly Witness[];
  /**
   * The text `iris read` prints: location, message, input excerpt and caret,
   * then a `call site:` line when there is a call site.
   */
  readonly diagnostic: string;
  /**
   * The host code that wrote the failing statement, for a spec made with
   * `gecode-iris/build`; otherwise `null`.
   */
  readonly callSite: CallSite | null;
  readonly #document: string;
  readonly #fields: ErrorFields;
  /** The byte offset of the statement that owns the error, if any. */
  readonly #statement: number | null;

  private constructor(
    fields: ErrorFields,
    document: string,
    diagnostic: string,
    statement: number | null,
    callSite: CallSite | null,
  ) {
    super(fields.message);
    this.code = fields.code;
    this.errorClass = fields.errorClass;
    this.inputSpan = fields.inputSpan;
    this.specSpan = fields.specSpan;
    this.path = fields.path;
    this.instance = fields.instance;
    this.context = fields.context;
    this.diagnostic = diagnostic;
    this.callSite = callSite;
    this.#document = document;
    this.#fields = fields;
    this.#statement = statement;
  }

  /**
   * @internal Builds the error from the canonical document, its display text
   * and the byte offset of the statement that owns it.
   */
  static fromDocument(
    document: string,
    diagnostic: string,
    statement: number | null = null,
    origins: Origins = { spec: null, input: null },
  ): IrisError {
    return new IrisError(parseDocument(document, origins), document, diagnostic, statement, null);
  }

  /**
   * @internal This error with the call site of its statement, which goes
   * before the summary of an earlier rejected instance, as in Rust.
   */
  locate(sites: CallSites): IrisError {
    const site = this.#statement === null ? null : sites.at(this.#statement);
    if (site === null) {
      return this;
    }
    const line = `\ncall site: ${formatCallSite(site)}`;
    const at = this.diagnostic.indexOf(EARLIER_REJECTION);
    const diagnostic =
      at < 0
        ? this.diagnostic + line
        : this.diagnostic.slice(0, at) + line + this.diagnostic.slice(at);
    return new IrisError(this.#fields, this.#document, diagnostic, this.#statement, site);
  }

  /**
   * The canonical JSON error document as a plain object, which
   * `JSON.stringify(error)` writes. Its numbers are byte offsets, lines,
   * columns and indices into an input, a spec or a result, which `number`
   * holds exactly.
   */
  toJSON(): RecordValue {
    const document: RecordValue = JSON.parse(this.#document);
    return document;
  }

  /** The canonical JSON error document. */
  toCanonicalJSON(): string {
    return this.#document;
  }
}

/**
 * A failure inside the WebAssembly module, such as a trap caused by a bug.
 * It is never a problem with a reader spec or an input. The package has
 * replaced the instance, so later calls, including those on existing specs,
 * work; `cause` holds the original `WebAssembly.RuntimeError`.
 */
export class IrisInternalError extends Error {
  override readonly name = "IrisInternalError" as const;
}

/** Why a resource stop ended an operation. */
export type StopReason = "work" | "cancelled" | "size" | "nesting";

/**
 * An operation stopped at a resource limit: its work budget was spent
 * (`"work"`), its signal was aborted (`"cancelled"`), a source, input or
 * result was too large to read or transfer (`"size"`), or a reader spec nests
 * deeper than the package follows (`"nesting"`). A stop is not a
 * language error: it has no code, is not an `IrisError`, and leaves no
 * partial result.
 */
export class ResourceStop extends Error {
  override readonly name = "ResourceStop" as const;
  readonly reason: StopReason;

  private constructor(reason: StopReason, message: string) {
    super(message);
    this.reason = reason;
  }

  /** @internal */
  static create(reason: StopReason, message: string): ResourceStop {
    return new ResourceStop(reason, message);
  }
}

/** Digits a message shows at each end of a long integer. */
const SHOWN_DIGITS = 20;

/**
 * An int or bigint that does not fit the type it was converted to. `value`
 * is exact; the message shows the first and last 20 digits of a value of
 * more than 80, with the digit count. The data stays valid.
 */
export class NarrowingError extends RangeError {
  override readonly name = "NarrowingError" as const;
  /** The path of the value from the root record, with indices counted from 0. */
  readonly path: Path;
  readonly value: bigint;
  readonly target: NarrowTarget;
  /** The least value of the target. */
  readonly min: bigint;
  /** The greatest value of the target. */
  readonly max: bigint;

  private constructor(path: Path, value: bigint, target: NarrowTarget, min: bigint, max: bigint) {
    super(`${pathText(path)}: ${abbreviated(value)} does not fit ${target} (${min} to ${max})`);
    this.path = Object.freeze([...path]);
    this.value = value;
    this.target = target;
    this.min = min;
    this.max = max;
  }

  /** @internal */
  static create(
    path: Path,
    value: bigint,
    target: NarrowTarget,
    min: bigint,
    max: bigint,
  ): NarrowingError {
    return new NarrowingError(path, value, target, min, max);
  }
}

/**
 * The decimal text of `value`, with the middle of more than `4 *
 * SHOWN_DIGITS` digits elided and the digit count given.
 */
function abbreviated(value: bigint): string {
  const text = value.toString();
  const sign = value < 0n ? "-" : "";
  const digits = text.slice(sign.length);
  if (digits.length <= 4 * SHOWN_DIGITS) {
    return text;
  }
  return `${sign}${digits.slice(0, SHOWN_DIGITS)}…${digits.slice(-SHOWN_DIGITS)} (${digits.length} digits)`;
}

/**
 * The origins of the spec and the input, which the canonical document leaves
 * out of its spans.
 */
export interface Origins {
  readonly spec: string | null;
  readonly input: string | null;
}

interface ErrorFields {
  readonly code: string;
  readonly errorClass: ErrorClass;
  readonly message: string;
  readonly inputSpan: Span | null;
  readonly specSpan: Span | null;
  readonly path: Path | null;
  readonly instance: number | null;
  readonly context: readonly Witness[];
}

/** Reads the fields of a canonical error document, as spec/schema/1.0/error.schema.json defines it. */
function parseDocument(document: string, origins: Origins): ErrorFields {
  const fields = requireObject(JSON.parse(document), "the document");
  const path = member(fields, "path");
  const instance = member(fields, "instance");
  return {
    code: requireString(member(fields, "code"), "code"),
    errorClass: requireClass(member(fields, "class")),
    message: requireString(member(fields, "message"), "message"),
    inputSpan: parseSpan(member(fields, "input_span"), origins.input),
    specSpan: parseSpan(member(fields, "spec_span"), origins.spec),
    path: path === null ? null : parsePath(path),
    instance: instance === null ? null : requireIndex(instance),
    context: Object.freeze(
      requireArray(member(fields, "context"), "context").map((witness) =>
        parseWitness(witness, origins.input),
      ),
    ),
  };
}

/** A span of the document, with `fallback` as its origin when it has none. */
function parseSpan(span: unknown, fallback: string | null): Span | null {
  if (span === null) {
    return null;
  }
  const fields = requireObject(span, "a span");
  const origin = member(fields, "origin");
  return Object.freeze({
    origin: origin === null ? fallback : requireString(origin, "origin"),
    start: requireIndex(member(fields, "start")),
    end: requireIndex(member(fields, "end")),
    line: requireIndex(member(fields, "line")),
    column: requireIndex(member(fields, "column")),
  });
}

function parseWitness(witness: unknown, inputOrigin: string | null): Witness {
  const fields = requireObject(witness, "a context witness");
  return Object.freeze({
    path: parsePath(member(fields, "path")),
    inputSpan: parseSpan(member(fields, "input_span"), inputOrigin),
  });
}

function parsePath(path: unknown): Path {
  return Object.freeze(
    requireArray(path, "path").map((step): PathStep =>
      typeof step === "string" ? step : requireIndex(step),
    ),
  );
}

/** A member of a document object; an absent member is malformed. */
function member(fields: object, name: string): unknown {
  if (!Object.hasOwn(fields, name)) {
    throw malformed(`${name} is missing`);
  }
  return Reflect.get(fields, name);
}

function requireObject(value: unknown, name: string): object {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    throw malformed(`${name} is not an object`);
  }
  return value;
}

function requireString(value: unknown, name: string): string {
  if (typeof value !== "string") {
    throw malformed(`${name} is not a string`);
  }
  return value;
}

function requireClass(value: unknown): ErrorClass {
  if (typeof value !== "string" || !isErrorClass(value)) {
    throw malformed("class is not a registered error class");
  }
  return value;
}

function isErrorClass(value: string): value is ErrorClass {
  return ERROR_CLASSES.has(value);
}

function requireArray(value: unknown, name: string): unknown[] {
  if (!Array.isArray(value)) {
    throw malformed(`${name} is not an array`);
  }
  return value;
}

function requireIndex(value: unknown): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 0) {
    throw malformed("an index is not a non-negative integer");
  }
  return value;
}

function malformed(problem: string): Error {
  return new Error(`malformed error document: ${problem}`);
}
