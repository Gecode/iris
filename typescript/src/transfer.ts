// Decodes the binary layout documented in rust/iris-js/src/transfer.rs into
// the public Schema and one column per schema node. Integer and offset arrays
// stay views of the buffer; strings are decoded once.

const FORMAT_VERSION = 5;
// Keeps a leading U+FEFF, which is part of the reader's string.
const utf8 = new TextDecoder("utf-8", { ignoreBOM: true });
// Typed arrays use the platform's byte order, and the layout is little-endian.
const littleEndian = new Uint8Array(new Uint16Array([1]).buffer)[0] === 1;

import type { RecordSchema, Schema } from "./schema.js";

/** A field of a record column: its name and the column of its values. */
export interface FieldColumn {
  readonly name: string;
  readonly column: ValueColumn;
}

/** An arm of a variant column: its tag and the record column of its values. */
export interface ArmColumn {
  readonly tag: string;
  readonly record: RecordColumn;
}

/**
 * The values of one schema node for every row, in document order, with the
 * node's schema. Row `r` of a record is row `r` of each field, and row `r`
 * of a variant is row `rows[r]` of the record of arm `tags[r]`. Array row
 * `r` holds the element rows `offsets[r]` to `offsets[r + 1]`, and matrix
 * row `r` the cells in that range of its int, float or bigint column, with
 * `shapes[2r]` rows of `shapes[2r + 1]` columns. Optional row `r` is absent
 * when that range is empty, and else element row `offsets[r]`. An int
 * column whose schema has `places` holds exact decimals in units of
 * `10 ** -places`, and a bigint column holds exact integers of any size.
 */
export type ValueColumn =
  | { readonly kind: "int"; readonly schema: Schema; readonly values: BigInt64Array }
  | { readonly kind: "float"; readonly schema: Schema; readonly values: Float64Array }
  | { readonly kind: "bool"; readonly schema: Schema; readonly values: Uint8Array }
  | { readonly kind: "string"; readonly schema: Schema; readonly values: readonly string[] }
  | { readonly kind: "bigint"; readonly schema: Schema; readonly values: readonly bigint[] }
  | {
      readonly kind: "array" | "optional";
      readonly schema: Schema;
      readonly offsets: Uint32Array;
      readonly element: ValueColumn;
    }
  | {
      readonly kind: "matrix";
      readonly schema: Schema;
      readonly offsets: Uint32Array;
      readonly shapes: Uint32Array;
      readonly cells: CellColumn;
    }
  | {
      readonly kind: "record";
      readonly schema: RecordSchema;
      readonly fields: readonly FieldColumn[];
    }
  | {
      readonly kind: "variant";
      readonly schema: Schema;
      readonly tags: Uint32Array;
      readonly rows: Uint32Array;
      readonly arms: readonly ArmColumn[];
    };

/** The cells of the matrices of a matrix column. */
export type CellColumn = Extract<ValueColumn, { readonly kind: "int" | "float" | "bigint" }>;

/** The root record of a read, or any other record column. */
export type RecordColumn = Extract<ValueColumn, { readonly kind: "record" }>;

/** A variant column. */
export type VariantColumn = Extract<ValueColumn, { readonly kind: "variant" }>;

/** A matrix column. */
export type MatrixColumn = Extract<ValueColumn, { readonly kind: "matrix" }>;

const SCHEMA_KINDS = [
  "int",
  "bool",
  "string",
  "array",
  "matrix",
  "record",
  "optional",
  "float",
  "decimal",
  "bigint",
  "variant",
] as const;

/** Decodes the transfer of a read: its root record's columns. */
export function decode(bytes: Uint8Array): RecordColumn {
  // Views need 8-byte alignment from the start of the ArrayBuffer.
  const reader = new Reader(bytes.byteOffset % 8 === 0 ? bytes : bytes.slice());
  const schema = reader.schema();
  if (schema.kind !== "record") {
    throw new Error("the transferred data has no root record");
  }
  return reader.record(schema);
}

/** Decodes a schema that rust/iris-js wrote alone, after the format version. */
export function decodeSchema(bytes: Uint8Array): Schema {
  const reader = new Reader(bytes);
  const schema = reader.schema();
  reader.end();
  return schema;
}

class Reader {
  readonly #bytes: Uint8Array;
  readonly #view: DataView;
  #position = 0;

  /** Starts after the format version, which must be this package's. */
  constructor(bytes: Uint8Array) {
    if (!littleEndian) {
      throw new Error("gecode-iris requires a little-endian platform");
    }
    this.#bytes = bytes;
    this.#view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const version = this.u32();
    if (version !== FORMAT_VERSION) {
      throw new Error(`unknown transfer format ${version}`);
    }
  }

  /** Checks that every byte was read. */
  end(): void {
    if (this.#position !== this.#bytes.byteLength) {
      throw new Error("trailing bytes in transfer buffer");
    }
  }

  u32(): number {
    const value = this.#view.getUint32(this.#position, true);
    this.#position += 4;
    return value;
  }

  /**
   * A schema node and its descendants, in pre-order. Every node, list and
   * pair is frozen as it is built, since the columns, views and JSON writer
   * share the schema that callers see.
   */
  schema(): Schema {
    const kind = SCHEMA_KINDS[this.u32()];
    if (kind === undefined) {
      throw new Error("unknown schema node in transfer buffer");
    }
    switch (kind) {
      case "int":
        return Object.freeze({ kind, places: null });
      case "float":
      case "bool":
      case "string":
      case "bigint":
        return Object.freeze({ kind });
      case "decimal":
        return Object.freeze({ kind: "int", places: this.u32() });
      case "array":
      case "matrix":
      case "optional":
        return Object.freeze({ kind, element: this.schema() });
      case "variant":
        return Object.freeze({
          kind,
          arms: Object.freeze(
            Array.from({ length: this.u32() }, () =>
              Object.freeze([
                this.#string(),
                Object.freeze({ kind: "record", fields: this.#fields() }),
              ] as const),
            ),
          ),
        });
    }
    return Object.freeze({ kind, fields: this.#fields() });
  }

  /** A field count, then each field's name and schema. */
  #fields(): RecordSchema["fields"] {
    return Object.freeze(
      Array.from({ length: this.u32() }, () =>
        Object.freeze([this.#string(), this.schema()] as const),
      ),
    );
  }

  /** The columns of `schema` and its descendants, in pre-order. */
  columns(schema: Schema): ValueColumn {
    switch (schema.kind) {
      case "int":
        return { kind: "int", schema, values: this.#ints() };
      case "float":
        return { kind: "float", schema, values: this.#floats() };
      case "bool": {
        const values = this.#take(this.u32());
        this.#align(4);
        return { kind: "bool", schema, values };
      }
      case "string":
        return { kind: "string", schema, values: this.#strings() };
      case "bigint":
        // The canonical digits of each value, which BigInt reads exactly.
        return {
          kind: "bigint",
          schema,
          values: this.#strings().map((digits) => BigInt(digits)),
        };
      case "array":
      case "optional":
        return {
          kind: schema.kind,
          schema,
          offsets: this.#offsets(),
          element: this.columns(schema.element),
        };
      case "matrix": {
        const offsets = this.#offsets();
        const shapes = this.#u32Array(2 * (offsets.length - 1));
        const cells = this.columns(schema.element);
        if (cells.kind !== "int" && cells.kind !== "float" && cells.kind !== "bigint") {
          throw new Error("a transferred matrix does not hold numbers");
        }
        return { kind: "matrix", schema, offsets, shapes, cells };
      }
      case "variant": {
        const count = this.u32();
        this.#align(8);
        const tags = this.#u32Array(count);
        const rows = this.#u32Array(count);
        const arms = schema.arms.map(([tag, record]) => ({ tag, record: this.record(record) }));
        return { kind: "variant", schema, tags, rows, arms };
      }
    }
    return this.record(schema);
  }

  /** The columns of a record, which has none of its own. */
  record(schema: RecordSchema): RecordColumn {
    return {
      kind: "record",
      schema,
      fields: schema.fields.map(([name, field]) => ({ name, column: this.columns(field) })),
    };
  }

  /** A string column: cumulative byte offsets, then the UTF-8 bytes. */
  #strings(): string[] {
    const offsets = this.#offsets();
    const count = offsets.length - 1;
    const blob = this.#take(offsets[count] ?? 0);
    this.#align(4);
    return Array.from({ length: count }, (_, index) =>
      utf8.decode(blob.subarray(offsets[index], offsets[index + 1])),
    );
  }

  #string(): string {
    const text = utf8.decode(this.#take(this.u32()));
    this.#align(4);
    return text;
  }

  /** A count, then that many integers from an 8-byte boundary. */
  #ints(): BigInt64Array {
    const count = this.u32();
    this.#align(8);
    return new BigInt64Array(this.#bytes.buffer, this.#offset(count * 8), count);
  }

  /** A count, then that many binary64 values from an 8-byte boundary. */
  #floats(): Float64Array {
    const count = this.u32();
    this.#align(8);
    return new Float64Array(this.#bytes.buffer, this.#offset(count * 8), count);
  }

  /** A count, then one more cumulative offset than it, from an 8-byte boundary. */
  #offsets(): Uint32Array {
    const count = this.u32();
    this.#align(8);
    return this.#u32Array(count + 1);
  }

  #u32Array(count: number): Uint32Array {
    return new Uint32Array(this.#bytes.buffer, this.#offset(count * 4), count);
  }

  /** Advances past `length` bytes and returns their absolute offset in the ArrayBuffer. */
  #offset(length: number): number {
    if (this.#position + length > this.#bytes.byteLength) {
      throw new RangeError("transfer buffer is truncated");
    }
    const offset = this.#bytes.byteOffset + this.#position;
    this.#position += length;
    return offset;
  }

  #take(length: number): Uint8Array {
    const start = this.#position;
    this.#offset(length);
    return this.#bytes.subarray(start, start + length);
  }

  #align(alignment: number): void {
    this.#position = Math.ceil(this.#position / alignment) * alignment;
  }
}
