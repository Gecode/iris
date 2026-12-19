// Decodes the binary layout documented in rust/iris-js/src/transfer.rs into
// one column per schema node. Integer and offset arrays stay views of the
// buffer; strings are decoded once.

const FORMAT_VERSION = 5;
// Keeps a leading U+FEFF, which is part of the reader's string.
const utf8 = new TextDecoder("utf-8", { ignoreBOM: true });
// Typed arrays use the platform's byte order, and the layout is little-endian.
const littleEndian = new Uint8Array(new Uint16Array([1]).buffer)[0] === 1;

/** A field of a record column: its name and the column of its values. */
export interface FieldColumn {
  readonly name: string;
  readonly column: Column;
}

/** An arm of a variant column: its tag and the record column of its values. */
export interface ArmColumn {
  readonly tag: string;
  readonly record: RecordColumn;
}

/**
 * The values of one schema node for every row, in document order. Row `r` of
 * a record is row `r` of each field, and row `r` of a variant is row
 * `rows[r]` of the record of arm `tags[r]`. Array row `r` holds the element rows
 * `offsets[r]` to `offsets[r + 1]`, and matrix row `r` the cells in that range
 * of its int, float or bigint column, with `shapes[2r]` rows of `shapes[2r + 1]`
 * columns. Optional row `r` is absent when that range is empty, and else
 * element row `offsets[r]`. An int column with `places` holds exact decimals
 * in units of `10 ** -places`, and a bigint column holds exact integers of
 * any size.
 */
export type Column =
  | { readonly kind: "int"; readonly values: BigInt64Array; readonly places?: number }
  | { readonly kind: "float"; readonly values: Float64Array }
  | { readonly kind: "bool"; readonly values: Uint8Array }
  | { readonly kind: "string"; readonly values: readonly string[] }
  | { readonly kind: "bigint"; readonly values: readonly bigint[] }
  | { readonly kind: "array"; readonly offsets: Uint32Array; readonly element: Column }
  | { readonly kind: "optional"; readonly offsets: Uint32Array; readonly element: Column }
  | {
      readonly kind: "matrix";
      readonly offsets: Uint32Array;
      readonly shapes: Uint32Array;
      readonly cells: CellColumn;
    }
  | { readonly kind: "record"; readonly fields: readonly FieldColumn[] }
  | {
      readonly kind: "variant";
      readonly tags: Uint32Array;
      readonly rows: Uint32Array;
      readonly arms: readonly ArmColumn[];
    };

/** The cells of the matrices of a matrix column. */
export type CellColumn = Extract<Column, { readonly kind: "int" | "float" | "bigint" }>;

/** The root record of a read. */
export type RecordColumn = Extract<Column, { readonly kind: "record" }>;

/** The fields of a record node, each with its name. */
type FieldNodes = readonly { readonly name: string; readonly schema: SchemaNode }[];

/** A schema node before its values are known; the columns follow the whole schema. */
type SchemaNode =
  | { readonly kind: "int" | "float" | "bool" | "string" | "bigint" }
  | { readonly kind: "decimal"; readonly places: number }
  | { readonly kind: "array" | "matrix" | "optional"; readonly element: SchemaNode }
  | { readonly kind: "record"; readonly fields: FieldNodes }
  | {
      readonly kind: "variant";
      readonly arms: readonly { readonly tag: string; readonly fields: FieldNodes }[];
    };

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

export function decode(bytes: Uint8Array): RecordColumn {
  if (!littleEndian) {
    throw new Error("gecode-iris requires a little-endian platform");
  }
  // Views need 8-byte alignment from the start of the ArrayBuffer.
  const buffer = bytes.byteOffset % 8 === 0 ? bytes : bytes.slice();
  const reader = new Reader(buffer);
  const version = reader.u32();
  if (version !== FORMAT_VERSION) {
    throw new Error(`unknown transfer format ${version}`);
  }
  const root = reader.columns(reader.schema());
  if (root.kind !== "record") {
    throw new Error("the transferred data has no root record");
  }
  return root;
}

class Reader {
  readonly #bytes: Uint8Array;
  readonly #view: DataView;
  #position = 0;

  constructor(bytes: Uint8Array) {
    this.#bytes = bytes;
    this.#view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  }

  u32(): number {
    const value = this.#view.getUint32(this.#position, true);
    this.#position += 4;
    return value;
  }

  /** A schema node and its descendants, in pre-order. */
  schema(): SchemaNode {
    const kind = SCHEMA_KINDS[this.u32()];
    if (kind === undefined) {
      throw new Error("unknown schema node in transfer buffer");
    }
    switch (kind) {
      case "int":
      case "float":
      case "bool":
      case "string":
      case "bigint":
        return { kind };
      case "decimal":
        return { kind, places: this.u32() };
      case "array":
      case "matrix":
      case "optional":
        return { kind, element: this.schema() };
      case "variant":
        return {
          kind,
          arms: Array.from({ length: this.u32() }, () => ({
            tag: this.#string(),
            fields: this.#fieldNodes(),
          })),
        };
    }
    return { kind, fields: this.#fieldNodes() };
  }

  /** A field count, then each field's name and schema. */
  #fieldNodes(): FieldNodes {
    return Array.from({ length: this.u32() }, () => ({
      name: this.#string(),
      schema: this.schema(),
    }));
  }

  /** The columns of `node` and its descendants, in pre-order. */
  columns(node: SchemaNode): Column {
    switch (node.kind) {
      case "int":
        return { kind: "int", values: this.#ints() };
      case "decimal":
        return { kind: "int", values: this.#ints(), places: node.places };
      case "float":
        return { kind: "float", values: this.#floats() };
      case "bool": {
        const values = this.#take(this.u32());
        this.#align(4);
        return { kind: "bool", values };
      }
      case "string":
        return { kind: "string", values: this.#strings() };
      case "bigint":
        // The canonical digits of each value, which BigInt reads exactly.
        return { kind: "bigint", values: this.#strings().map((digits) => BigInt(digits)) };
      case "array":
      case "optional":
        return { kind: node.kind, offsets: this.#offsets(), element: this.columns(node.element) };
      case "matrix": {
        const offsets = this.#offsets();
        const shapes = this.#u32Array(2 * (offsets.length - 1));
        const cells = this.columns(node.element);
        if (cells.kind !== "int" && cells.kind !== "float" && cells.kind !== "bigint") {
          throw new Error("a transferred matrix does not hold numbers");
        }
        return { kind: "matrix", offsets, shapes, cells };
      }
      case "variant": {
        const count = this.u32();
        this.#align(8);
        const tags = this.#u32Array(count);
        const rows = this.#u32Array(count);
        const arms = node.arms.map(({ tag, fields }) => ({ tag, record: this.#record(fields) }));
        return { kind: "variant", tags, rows, arms };
      }
    }
    return this.#record(node.fields);
  }

  /** The columns of a record of `fields`, which has none of its own. */
  #record(fields: FieldNodes): RecordColumn {
    return {
      kind: "record",
      fields: fields.map(({ name, schema }) => ({ name, column: this.columns(schema) })),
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
