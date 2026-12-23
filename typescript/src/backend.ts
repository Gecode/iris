// The only module that calls the WebAssembly glue's exports, once loading.ts
// has installed its instance. It turns the failure envelopes of rust/iris-js
// into JavaScript errors, replaces the instance after a trap or a call that
// leaves memory past MEMORY_THRESHOLD, and parses specs again after a
// replacement. Every glue call goes through call(), so none can skip either.
import {
  instanceMemory,
  languageVersion as languageVersionGlue,
  libraryFromConstants as libraryFromConstantsGlue,
  parseLibrary as parseLibraryGlue,
  SpecHandle,
} from "../wasm/iris_js.js";
import { IrisError, IrisInternalError, ResourceStop, type StopReason } from "./errors.js";
import { completeReplacement, instanceGeneration, isLoaded, replaceInstance } from "./loading.js";

/**
 * The size of WebAssembly memory, in bytes, past which a call replaces the
 * instance, because WebAssembly memory never shrinks.
 */
export const MEMORY_THRESHOLD: number = 64 * 1024 * 1024;

/**
 * A reader spec bound to the live instance. It keeps the spec's bytes and
 * origin, and parses them again when its handle belongs to a replaced instance.
 */
export class BoundSpec {
  readonly #source: Uint8Array;
  readonly #origin: string;
  readonly #libraries: Uint8Array;
  #handle: SpecHandle;
  #generation = 0;

  /**
   * Every handle comes from here, so no other function needs the check.
   * `libraries` is the library frame of rust/iris-js.
   */
  constructor(source: Uint8Array, origin: string, libraries: Uint8Array) {
    requireLoaded();
    this.#source = source;
    this.#origin = origin;
    this.#libraries = libraries;
    this.#handle = call(() => this.#parse());
  }

  /**
   * `params` holds name/value pairs, flattened in caller order, `selector`
   * the selector JSON of rust/iris-js, or `undefined`, and `maxWork` the
   * work budget, or `undefined` for none.
   */
  read(
    input: Uint8Array,
    origin: string,
    params: string[],
    selector: string | undefined,
    maxWork: bigint | undefined,
  ): Uint8Array {
    return call(() => this.#current().read(input, origin, params, selector, maxWork));
  }

  /** The dzn text of one instance, with the arguments of `read`. */
  dzn(
    input: Uint8Array,
    origin: string,
    params: string[],
    selector: string | undefined,
    maxWork: bigint | undefined,
  ): string {
    return call(() => this.#current().dzn(input, origin, params, selector, maxWork));
  }

  /** The instance count, the schema and one transfer per instance, framed. */
  readAll(
    input: Uint8Array,
    origin: string,
    params: string[],
    maxWork: bigint | undefined,
  ): Uint8Array {
    return call(() => this.#current().readAll(input, origin, params, maxWork));
  }

  /** The catalog document and its entries, with language envelopes as rejections. */
  catalog(
    input: Uint8Array,
    origin: string,
    params: string[],
    maxWork: bigint | undefined,
  ): string {
    return call(() => this.#current().catalog(input, origin, params, maxWork));
  }

  /** The schema of the root record of a read, in the transfer layout. */
  schema(): Uint8Array {
    return call(() => this.#current().schema());
  }

  /** The schema of the instance key in the transfer layout, or `undefined` without one. */
  keySchema(): Uint8Array | undefined {
    return call(() => this.#current().keySchema());
  }

  dispose(): void {
    call(() => {
      // A handle from a replaced instance must never be freed into the new one.
      if (this.#generation === instanceGeneration()) {
        this.#handle.free();
      }
    });
  }

  #current(): SpecHandle {
    if (this.#generation !== instanceGeneration()) {
      this.#handle = this.#parse();
    }
    return this.#handle;
  }

  #parse(): SpecHandle {
    const handle = SpecHandle.parse(this.#source, this.#origin, this.#libraries);
    this.#generation = instanceGeneration();
    return handle;
  }
}

/** The one language version this package reads. Requires initialization. */
export function languageVersion(): string {
  requireLoaded();
  return call(() => languageVersionGlue());
}

/** The description JSON of the portable library declaration `text`. Requires initialization. */
export function parseLibrary(text: string | Uint8Array, origin: string): string {
  requireLoaded();
  return call(() => parseLibraryGlue(typeof text === "string" ? utf8.encode(text) : text, origin));
}

/**
 * The description JSON of the typed table `namespace` with the constants
 * of the request JSON `constants`. Requires initialization.
 */
export function libraryFromConstants(namespace: string, constants: string): string {
  requireLoaded();
  return call(() => libraryFromConstantsGlue(namespace, constants));
}

const utf8 = new TextEncoder();

function requireLoaded(): void {
  if (!isLoaded()) {
    throw new Error("the WebAssembly module is not loaded; await initialize() first");
  }
}

/** The byte length of the live instance's memory. */
function memoryBytes(): number {
  const memory: unknown = instanceMemory();
  if (!(memory instanceof WebAssembly.Memory)) {
    throw new Error("the WebAssembly instance did not return its memory");
  }
  return memory.buffer.byteLength;
}

/** Whether memory is past the threshold, or cannot be measured. */
function exceedsThreshold(): boolean {
  try {
    return memoryBytes() > MEMORY_THRESHOLD;
  } catch {
    return true;
  }
}

/**
 * Replaces the instance after a call. It never throws, so the call's own
 * result or error always reaches the caller. A failed replacement stays
 * pending: completeReplacement retries it before the next call, and that call
 * throws the failure if the retry fails too, when nothing else is being thrown.
 */
function replaceOrDefer(): void {
  try {
    replaceInstance();
  } catch {
    // replaceInstance left the replacement pending.
  }
}

/**
 * Runs one operation on the live instance after completing a pending
 * replacement, turns its failures into errors, and then releases memory that
 * grew past the threshold, whether the operation succeeded or not.
 */
function call<T>(operation: () => T): T {
  completeReplacement();
  try {
    return operation();
  } catch (thrown) {
    // An engine's RangeError, such as exhausted stack, can unwind through
    // wasm frames that never return, so it is a trap as well.
    if (thrown instanceof WebAssembly.RuntimeError || thrown instanceof RangeError) {
      throw trapped(thrown);
    }
    // Glue errors are not strings; they propagate unchanged.
    throw typeof thrown === "string" ? failure(thrown) : thrown;
  } finally {
    if (exceedsThreshold()) {
      replaceOrDefer();
    }
  }
}

/** The instance's state is unknown after a trap, so it is replaced. */
function trapped(trap: Error): IrisInternalError {
  replaceOrDefer();
  return new IrisInternalError(
    `the WebAssembly module trapped (${trap.message}); later calls use a new instance`,
    { cause: trap },
  );
}

/** The byte offset of the statement that owns a language failure, or `null`. */
function statement(envelope: unknown): number | null {
  const value: unknown =
    typeof envelope === "object" && envelope !== null
      ? Reflect.get(envelope, "statement")
      : undefined;
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : null;
}

/** A failure that is neither the language's nor a stop: an unsupported operation, or a bug. */
function hostFailure(category: string, message: string): Error {
  return category === "unsupported"
    ? new DOMException(message, "NotSupportedError")
    : new Error(message);
}

const STOP_REASONS: ReadonlySet<string> = new Set<StopReason>([
  "work",
  "cancelled",
  "size",
  "nesting",
]);

function isStopReason(reason: string): reason is StopReason {
  return STOP_REASONS.has(reason);
}

function failure(envelope: string): Error {
  return failureOf(JSON.parse(envelope), envelope);
}

/**
 * The `IrisError` of a language envelope that a catalog entry carries as its
 * rejection.
 */
export function rejection(envelope: unknown): IrisError {
  const error = failureOf(envelope, JSON.stringify(envelope));
  if (!(error instanceof IrisError)) {
    throw new Error(`a rejection is not a language envelope: ${JSON.stringify(envelope)}`);
  }
  return error;
}

/** The error of a parsed envelope, whose text `envelope` names it in messages. */
function failureOf(parsed: unknown, envelope: string): Error {
  const field = (name: string): string => {
    const value: unknown =
      typeof parsed === "object" && parsed !== null ? Reflect.get(parsed, name) : undefined;
    if (typeof value !== "string") {
      throw new Error(`malformed failure envelope: ${envelope}`);
    }
    return value;
  };
  const origin = (name: string): string | null => {
    const value: unknown =
      typeof parsed === "object" && parsed !== null ? Reflect.get(parsed, name) : undefined;
    return typeof value === "string" ? value : null;
  };
  switch (field("kind")) {
    case "language":
      return IrisError.fromDocument(field("document"), field("diagnostic"), statement(parsed), {
        spec: origin("spec_origin"),
        input: origin("input_origin"),
      });
    case "host":
      return hostFailure(field("category"), field("message"));
    case "stop": {
      const reason = field("reason");
      if (!isStopReason(reason)) {
        throw new Error(`malformed failure envelope: ${envelope}`);
      }
      return ResourceStop.create(reason, field("message"));
    }
    default:
      throw new Error(`malformed failure envelope: ${envelope}`);
  }
}
