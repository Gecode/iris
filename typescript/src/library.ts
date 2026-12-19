// Host libraries (ADR 0024): typed tables and portable declarations, which
// rust/iris-js checks and describes.
import { libraryFromConstants, parseLibrary } from "./backend.js";
import { checkedText, toBytes } from "./text.js";

/**
 * The value of a library constant, tagged with its Iris type: an `int`,
 * which fits in 64 signed bits, or a `bigint` of any size, both as
 * `bigint`; a finite `float` as `number`; a `string`; or a `bool`.
 */
export type LibraryValue =
  | { readonly type: "int"; readonly value: bigint }
  | { readonly type: "bigint"; readonly value: bigint }
  | { readonly type: "float"; readonly value: number }
  | { readonly type: "string"; readonly value: string }
  | { readonly type: "bool"; readonly value: boolean };

/** Constants by name, or name/value pairs in declaration order. */
export type LibraryConstants =
  | Readonly<Record<string, LibraryValue>>
  | Iterable<readonly [string, LibraryValue]>;

const INT64_MIN = -(2n ** 63n);
const INT64_MAX = 2n ** 63n - 1n;

/**
 * A host library: a namespace of typed constants that a spec's qualified
 * names, such as `Gecode.max_int`, use. `Library.fromConstants` builds a
 * typed table and `Library.parse` reads a portable declaration, such as a
 * `--library` file; `Spec.parse` takes either in its `libraries` option.
 * Both require the WebAssembly module to be loaded. A library is immutable.
 */
export class Library {
  readonly namespace: string;
  /** Where the library comes from: the origin given to `parse`, or `<library NAMESPACE>`. */
  readonly origin: string;
  /** The portable declaration, which `Library.parse` and the command line accept. */
  readonly declaration: string;
  /** The constants in declaration order. */
  readonly constants: ReadonlyMap<string, LibraryValue>;

  private constructor(description: string) {
    if (typeof description !== "string") {
      throw new TypeError("libraries come from Library.parse and Library.fromConstants");
    }
    const parsed: unknown = JSON.parse(description);
    const field = (name: string): unknown =>
      typeof parsed === "object" && parsed !== null ? Reflect.get(parsed, name) : undefined;
    const [namespace, origin, declaration, constants] = [
      field("namespace"),
      field("origin"),
      field("declaration"),
      field("constants"),
    ];
    if (
      typeof namespace !== "string" ||
      typeof origin !== "string" ||
      typeof declaration !== "string" ||
      !Array.isArray(constants)
    ) {
      throw new Error(`malformed library description: ${description}`);
    }
    this.namespace = namespace;
    this.origin = origin;
    this.declaration = declaration;
    this.constants = new FrozenMap(
      constants.map((pair: unknown): [string, LibraryValue] =>
        describedConstant(pair, description),
      ),
    );
    Object.freeze(this);
  }

  /**
   * Reads a portable declaration given as text or UTF-8 bytes. A
   * malformed declaration throws an `IrisError` that names `origin`.
   */
  static parse(text: string | Uint8Array, origin: string = "<library>"): Library {
    if (typeof text !== "string" && !(text instanceof Uint8Array)) {
      throw new TypeError("library text must be a string or a Uint8Array");
    }
    const bytes = toBytes(text, "library text");
    return new Library(parseLibrary(bytes, checkedText(origin, "a library origin")));
  }

  /**
   * Builds the typed table `namespace` from its constants. A value that is
   * not a tagged library value throws `TypeError`, and an `int` outside 64
   * signed bits `RangeError`; an invalid namespace, name or value, such as
   * a non-finite float, throws an `IrisError`.
   */
  static fromConstants(namespace: string, constants: LibraryConstants): Library {
    checkedText(namespace, "a library namespace");
    if (typeof constants !== "object" || constants === null) {
      throw new TypeError("library constants are an object or an iterable of name/value pairs");
    }
    const pairs: Iterable<readonly unknown[]> =
      Symbol.iterator in constants ? constants : Object.entries(constants);
    const request: unknown[] = [];
    for (const pair of pairs) {
      if (!Array.isArray(pair) || pair.length !== 2 || typeof pair[0] !== "string") {
        throw new TypeError("each library constant must be a [name, value] pair");
      }
      const [name, value]: unknown[] = pair;
      const checked = checkedText(name, "a library constant name");
      request.push([checked, constantRequest(checked, value)]);
    }
    return new Library(libraryFromConstants(namespace, JSON.stringify(request)));
  }

  /**
   * Whether `other` has the same namespace, origin and declaration, which
   * determines its constants.
   */
  equals(other: Library): boolean {
    return (
      other instanceof Library &&
      other.namespace === this.namespace &&
      other.origin === this.origin &&
      other.declaration === this.declaration
    );
  }

  get [Symbol.toStringTag](): string {
    return "Library";
  }
}

/** The request form of constant `name`, whose value the caller gave. */
function constantRequest(name: string, value: unknown): unknown {
  const type: unknown =
    typeof value === "object" && value !== null ? Reflect.get(value, "type") : undefined;
  const given: unknown =
    typeof value === "object" && value !== null ? Reflect.get(value, "value") : undefined;
  const wrong = (expected: string): TypeError =>
    new TypeError(`library constant '${name}': ${expected}`);
  switch (type) {
    case "int":
      if (typeof given !== "bigint") {
        throw wrong("an int value is a bigint");
      }
      if (given < INT64_MIN || given > INT64_MAX) {
        throw new RangeError(
          `library constant '${name}': an int is within 64 signed bits; use type "bigint"`,
        );
      }
      return { type, value: given.toString() };
    case "bigint":
      if (typeof given !== "bigint") {
        throw wrong("a bigint value is a bigint");
      }
      return { type, value: given.toString() };
    case "float": {
      if (typeof given !== "number") {
        throw wrong("a float value is a number");
      }
      // The bit pattern carries every float, non-finite ones included, to the core.
      const bits = new DataView(new ArrayBuffer(8));
      bits.setFloat64(0, given, true);
      return { type, bits: bits.getBigUint64(0, true).toString() };
    }
    case "string":
      if (typeof given !== "string") {
        throw wrong("a string value is a string");
      }
      return { type, value: checkedText(given, `library constant '${name}'`) };
    case "bool":
      if (typeof given !== "boolean") {
        throw wrong("a bool value is a boolean");
      }
      return { type, value: given };
    default:
      throw wrong(
        'a value is an object whose type is "int", "bigint", "float", "string" or "bool"',
      );
  }
}

/** A constant of a library description. */
function describedConstant(pair: unknown, description: string): [string, LibraryValue] {
  const malformed = (): Error => new Error(`malformed library description: ${description}`);
  if (!Array.isArray(pair) || pair.length !== 2 || typeof pair[0] !== "string") {
    throw malformed();
  }
  const [name, described]: unknown[] = pair;
  const type: unknown =
    typeof described === "object" && described !== null
      ? Reflect.get(described, "type")
      : undefined;
  const value: unknown =
    typeof described === "object" && described !== null
      ? Reflect.get(described, "value")
      : undefined;
  let constant: LibraryValue;
  if ((type === "int" || type === "bigint") && typeof value === "string") {
    constant = { type, value: BigInt(value) };
  } else if (type === "float" && typeof value === "number") {
    constant = { type, value };
  } else if (type === "string" && typeof value === "string") {
    constant = { type, value };
  } else if (type === "bool" && typeof value === "boolean") {
    constant = { type, value };
  } else {
    throw malformed();
  }
  return [name, Object.freeze(constant)];
}

/** The maps whose entries can no longer change. */
const sealed = new WeakSet<object>();

/** A map whose entries cannot change once it is built. */
class FrozenMap<K, V> extends Map<K, V> {
  constructor(entries: Iterable<readonly [K, V]>) {
    // Map's constructor adds the entries through set, before sealing.
    super(entries);
    sealed.add(this);
  }

  override set(key: K, value: V): this {
    if (sealed.has(this)) {
      throw new TypeError("library constants cannot change");
    }
    return super.set(key, value);
  }

  override delete(): boolean {
    throw new TypeError("library constants cannot change");
  }

  override clear(): void {
    throw new TypeError("library constants cannot change");
  }
}
