// Bulk access: the scalar leaves that a path of field names reaches through
// arrays, gathered in one pass into arrays that the column owns, and their
// checked conversion to typed arrays.
import { allocate, checkTarget, fits, integer, Misfit, narrowingError } from "./narrowing.js";
import type { Copy } from "./copy.js";
import type { NarrowTarget, TypedArrays } from "./narrowing.js";
import {
  armAt,
  at,
  inconsistent,
  pathText,
  rangeOf,
  type Path,
  type PathStep,
} from "./navigate.js";
import type { ValueColumn } from "./transfer.js";

/** The kind of the leaves of a column. */
export type ColumnKind = "int" | "bigint" | "float" | "bool" | "string";

/** The leaves of a column, one array per kind. */
export type ColumnValues =
  | BigInt64Array
  | readonly bigint[]
  | Float64Array
  | Uint8Array
  | readonly string[];

/** Options of `toTypedArray`. */
export interface TypedArrayOptions {
  /** The value of each absent leaf, which must fit the target. */
  readonly fill?: bigint | number;
}

/** One step from where a column starts to its leaves: a field, or every element of an array. */
type Segment = { readonly name: string } | null;

/** The leaves of `column`, or the kind it has none of. */
type Leaves = Extract<ValueColumn, { readonly kind: ColumnKind }>;

let created: (
  names: readonly string[],
  leaves: Leaves,
  rows: Uint32Array,
  present: Uint8Array | null,
  offsets: Uint32Array[],
  length: number,
  path: (leaf: number) => PathStep[],
) => Column;

/**
 * The scalar leaves that a path of field names reaches through arrays,
 * records and variants of one arm, gathered at once from `Data.column` or
 * `ArrayView.column`. The column owns its arrays and shares nothing with the
 * data.
 *
 * `values` holds the leaves in document order, with a placeholder (zero,
 * `false` or the empty string) for each absent one. `rank` counts the
 * arrays on the path and `length` the items of the outermost one. `offsets`
 * has one array per level below the outermost: the start of each array's
 * items followed by their total, so a ragged row is a range. `shape` and
 * `strides`, in leaves, are given when every array of a level has the same
 * length, and are `null` otherwise. `mask` marks the present leaves of an
 * optional field with 1, and is `null` when all are present.
 */
export class Column {
  /** The field names of the path. */
  readonly names: readonly string[];
  /** The kind of the leaves: ints and decimals are `int`. */
  readonly kind: ColumnKind;
  /** The decimal places of decimal leaves, else `null`. */
  readonly places: number | null;
  /** The number of arrays on the path. */
  readonly rank: number;
  /** The number of items of the outermost array. */
  readonly length: number;
  /** The leaves: `BigInt64Array` for ints, `bigint[]`, `Float64Array`, `Uint8Array` of 0 and 1 for bools, or `string[]`. */
  readonly values: ColumnValues;
  /** For each level below the outermost, the start of each array's items and then their total. */
  readonly offsets: readonly Uint32Array[];
  /** Whether each leaf is present, or `null` when all are. */
  readonly mask: Uint8Array | null;
  /** The leaves of ints, bigints and floats, or `null` for bools and strings. */
  readonly #numbers: ArrayLike<bigint | number> | null;
  readonly #path: (leaf: number) => PathStep[];

  static {
    created = (names, leaves, rows, present, offsets, length, path) =>
      new Column(names, leaves, rows, present, offsets, length, path);
  }

  private constructor(
    names: readonly string[],
    leaves: Leaves,
    rows: Uint32Array,
    present: Uint8Array | null,
    offsets: Uint32Array[],
    length: number,
    path: (leaf: number) => PathStep[],
  ) {
    this.names = Object.freeze([...names]);
    this.kind = leaves.kind;
    const { schema } = leaves;
    this.places = schema.kind === "int" ? schema.places : null;
    this.rank = offsets.length + 1;
    this.length = length;
    const { values, numbers } = leafValues(leaves, rows, present);
    this.values = values;
    this.#numbers = numbers;
    this.offsets = Object.freeze(offsets);
    this.mask = present;
    this.#path = path;
  }

  /** The lengths of each level, outermost first, when every array of a level has one length. */
  get shape(): readonly number[] | null {
    const shape = [this.length];
    for (const bounds of this.offsets) {
      const first = bounds.length > 1 ? at(bounds, 1) - at(bounds, 0) : 0;
      for (let array = 1; array + 1 < bounds.length; array++) {
        if (at(bounds, array + 1) - at(bounds, array) !== first) {
          return null;
        }
      }
      shape.push(first);
    }
    return Object.freeze(shape);
  }

  /** The steps between consecutive items of each level, in leaves, when `shape` is given. */
  get strides(): readonly number[] | null {
    const shape = this.shape;
    if (shape === null) {
      return null;
    }
    const strides = shape.map(() => 1);
    for (let level = shape.length - 2; level >= 0; level--) {
      strides[level] = at(strides, level + 1) * at(shape, level + 1);
    }
    return Object.freeze(strides);
  }

  /**
   * The leaves nested as `Data.project` nests them: one array per array on
   * the path, and `null` for an absent leaf. Integers are `number` unless
   * `{ bigint: true }` is given, and one that does not fit throws
   * `NarrowingError` with its path.
   */
  toArray(options: { readonly bigint?: boolean } = {}): Copy[] {
    const bigint = options.bigint ?? false;
    const { values, mask } = this;
    let items: Copy[] = [];
    for (let leaf = 0; leaf < values.length; leaf++) {
      if (mask !== null && mask[leaf] === 0) {
        items.push(null);
        continue;
      }
      const value = at<bigint | number | string>(values, leaf);
      if (typeof value === "bigint") {
        try {
          items.push(integer(value, bigint));
        } catch (error) {
          throw error instanceof Misfit ? narrowingError(this.#path(leaf), value, "number") : error;
        }
      } else {
        items.push(this.kind === "bool" ? value === 1 : value);
      }
    }
    for (const bounds of this.offsets.toReversed()) {
      const nested: Copy[] = [];
      for (let array = 0; array + 1 < bounds.length; array++) {
        nested.push(items.slice(at(bounds, array), at(bounds, array + 1)));
      }
      items = nested;
    }
    return items;
  }

  /**
   * The leaves as one typed array, which `shape` and `strides` index when
   * they are given. Ints and bigints narrow to `target`, `int64` by default,
   * and the first leaf that does not fit throws `NarrowingError` with its
   * path; floats give a `Float64Array` and take no target. An absent leaf
   * throws `RangeError` unless `fill` replaces it. Bools and strings have
   * no typed array and throw `TypeError`.
   */
  toTypedArray(target?: undefined, options?: TypedArrayOptions): BigInt64Array | Float64Array;
  toTypedArray<Target extends NarrowTarget>(
    target: Target,
    options?: TypedArrayOptions,
  ): TypedArrays[Target];
  toTypedArray(target?: NarrowTarget, options?: TypedArrayOptions): TypedArrays[NarrowTarget];
  toTypedArray(target?: NarrowTarget, options: TypedArrayOptions = {}): TypedArrays[NarrowTarget] {
    if (this.#numbers === null || this.kind === "bool" || this.kind === "string") {
      throw new TypeError(
        `toTypedArray takes int, bigint and float leaves, and the leaves are ${this.kind}s`,
      );
    }
    return toTypedArray(this.kind, this.#numbers, this.mask, target, options, this.#path);
  }
}

/**
 * Copies `values`, of leaf kind `kind`, into a typed array of `target`, or
 * `int64` for integers and `Float64Array` for floats when it is not given;
 * `path` names a leaf in errors.
 */
export function toTypedArray(
  kind: "int" | "bigint" | "float",
  values: ArrayLike<bigint | number>,
  mask: Uint8Array | null,
  target: NarrowTarget | undefined,
  options: TypedArrayOptions,
  path: (leaf: number) => Path,
): TypedArrays[NarrowTarget] {
  const { fill } = options;
  if (fill !== undefined && typeof fill !== "bigint" && typeof fill !== "number") {
    throw new TypeError("a fill is a bigint or a number");
  }
  if (mask !== null && fill === undefined) {
    const leaf = mask.indexOf(0);
    if (leaf >= 0) {
      throw new RangeError(
        `${pathText(path(leaf))}: the value is absent; pass fill to replace absent values`,
      );
    }
  }
  if (kind === "float") {
    if (target !== undefined) {
      throw new TypeError("toTypedArray narrows ints and bigints only, and the leaves are floats");
    }
    if (fill !== undefined && typeof fill !== "number") {
      throw new TypeError("the fill of float leaves is a number");
    }
    const out = new Float64Array(values.length);
    for (let leaf = 0; leaf < values.length; leaf++) {
      out[leaf] = mask !== null && mask[leaf] === 0 ? (fill ?? 0) : Number(at(values, leaf));
    }
    return out;
  }
  const checked = target === undefined ? "int64" : checkTarget(target);
  const filled = fill === undefined ? undefined : fillInteger(fill, checked);
  const { array, set } = allocate(checked, values.length);
  for (let leaf = 0; leaf < values.length; leaf++) {
    if (mask !== null && mask[leaf] === 0) {
      set(leaf, filled ?? 0n);
      continue;
    }
    const value = at(values, leaf);
    if (typeof value !== "bigint") {
      throw inconsistent();
    }
    if (!fits(value, checked)) {
      throw narrowingError(path(leaf), value, checked);
    }
    set(leaf, value);
  }
  return array;
}

/** A fill for integer leaves, which must be an integer that fits `target` too. */
function fillInteger(fill: bigint | number, target: NarrowTarget): bigint {
  if (typeof fill === "number" && !Number.isSafeInteger(fill)) {
    throw new RangeError(`fill ${fill} is not a safe integer`);
  }
  const value = BigInt(fill);
  if (!fits(value, target)) {
    throw new RangeError(`fill ${value} does not fit ${target}`);
  }
  return value;
}

/**
 * Gathers the column that `names` reach from row `row` of `start`, which
 * `prefix` reaches from the root record.
 */
export function gather(
  start: ValueColumn,
  row: number,
  names: readonly string[],
  prefix: Path,
): Column {
  const [segments, leaves] = route(start, names);
  let column = start;
  let rows = Uint32Array.of(row);
  const offsets: Uint32Array[] = [];
  let length = -1;
  for (const segment of segments) {
    if (segment === null) {
      if (column.kind !== "array") {
        throw inconsistent();
      }
      const bounds = new Uint32Array(rows.length + 1);
      let total = 0;
      for (let item = 0; item < rows.length; item++) {
        const { start: first, end } = rangeOf(column.offsets, at(rows, item));
        total += end - first;
        bounds[item + 1] = total;
      }
      const elements = new Uint32Array(total);
      for (let item = 0; item < rows.length; item++) {
        const { start: first, end } = rangeOf(column.offsets, at(rows, item));
        for (let element = first; element < end; element++) {
          elements[at(bounds, item) + element - first] = element;
        }
      }
      if (length < 0) {
        length = total;
      } else {
        offsets.push(bounds);
      }
      rows = elements;
      column = column.element;
    } else {
      if (column.kind === "variant") {
        const variant = column;
        rows = rows.map((item) => armAt(variant, item).row);
        column = at(variant.arms, 0).record;
      }
      if (column.kind !== "record") {
        throw inconsistent();
      }
      const field = column.fields.find(({ name }) => name === segment.name);
      if (field === undefined) {
        throw inconsistent();
      }
      column = field.column;
    }
  }
  let present: Uint8Array | null = null;
  if (column.kind === "optional") {
    const { offsets: ranges } = column;
    const mask = new Uint8Array(rows.length);
    rows = rows.map((item, leaf) => {
      const { start: first, end } = rangeOf(ranges, item);
      mask[leaf] = first === end ? 0 : 1;
      return first === end ? 0 : first;
    });
    present = mask.includes(0) ? mask : null;
    column = column.element;
  }
  if (column !== leaves) {
    throw inconsistent();
  }
  const path = (index: number): PathStep[] => leafPath(index, offsets, segments, prefix);
  return created(names, leaves, rows, present, offsets, length, path);
}

/**
 * The segments from `start` to the leaves that `names` reach, and the
 * leaves' column: the path's arrays and fields, and then any arrays below
 * the last name. Like a projection, the path passes through arrays, records
 * and variants of one arm; it ends at scalars, which may be optional,
 * beneath at least one array.
 */
function route(start: ValueColumn, names: readonly string[]): [Segment[], Leaves] {
  const shown = `column(${JSON.stringify(names)})`;
  const segments: Segment[] = [];
  let column = start;
  let taken = 0;
  for (;;) {
    switch (column.kind) {
      case "array":
        segments.push(null);
        column = column.element;
        continue;
      case "record":
      case "variant": {
        const name = names[taken];
        if (name === undefined) {
          throw new TypeError(`${shown}: the path ends at a record; name a scalar field`);
        }
        taken += 1;
        if (column.kind === "variant" && column.arms.length !== 1) {
          throw new RangeError(`${shown}: '${name}' cannot pass through a variant of several arms`);
        }
        const record = column.kind === "variant" ? at(column.arms, 0).record : column;
        const field = record.fields.find((candidate) => candidate.name === name);
        if (field === undefined) {
          throw new RangeError(`${shown}: no such field '${name}'`);
        }
        segments.push({ name });
        column = field.column;
        continue;
      }
      case "optional":
      case "matrix":
        if (taken < names.length || !isScalar(column)) {
          throw new TypeError(
            `${shown}: an optional value or a matrix on the path has no column; use project`,
          );
        }
        if (column.kind === "optional") {
          column = column.element;
        }
        break;
      default:
        break;
    }
    const name = names[taken];
    if (name !== undefined) {
      throw new RangeError(`${shown}: no such field '${name}'`);
    }
    if (!segments.includes(null)) {
      throw new TypeError(`${shown}: the path passes no array; read the value instead`);
    }
    if (!isLeaves(column)) {
      throw inconsistent();
    }
    return [segments, column];
  }
}

/** Whether `column` holds scalars or optional scalars. */
function isScalar(column: ValueColumn): boolean {
  return isLeaves(column.kind === "optional" ? column.element : column);
}

function isLeaves(column: ValueColumn): column is Leaves {
  return LEAF_KINDS.has(column.kind);
}

const LEAF_KINDS: ReadonlySet<ValueColumn["kind"]> = new Set([
  "int",
  "bigint",
  "float",
  "bool",
  "string",
]);

/** The leaves of a column, and the same array when they are numbers. */
interface LeafValues {
  readonly values: ColumnValues;
  readonly numbers: ArrayLike<bigint | number> | null;
}

/** The leaves of `column` at `rows`, with placeholders where `present` is 0. */
function leafValues(column: Leaves, rows: Uint32Array, present: Uint8Array | null): LeafValues {
  const absent = (leaf: number): boolean => present !== null && present[leaf] === 0;
  switch (column.kind) {
    case "int": {
      const out = new BigInt64Array(rows.length);
      rows.forEach((row, leaf) => {
        out[leaf] = absent(leaf) ? 0n : at(column.values, row);
      });
      return { values: out, numbers: out };
    }
    case "float": {
      const out = new Float64Array(rows.length);
      rows.forEach((row, leaf) => {
        out[leaf] = absent(leaf) ? 0 : at(column.values, row);
      });
      return { values: out, numbers: out };
    }
    case "bool": {
      const out = new Uint8Array(rows.length);
      rows.forEach((row, leaf) => {
        out[leaf] = absent(leaf) ? 0 : at(column.values, row);
      });
      return { values: out, numbers: null };
    }
    case "bigint": {
      const out = Object.freeze(
        Array.from(rows, (row, leaf) => (absent(leaf) ? 0n : at(column.values, row))),
      );
      return { values: out, numbers: out };
    }
  }
  const strings = column.values;
  const out = Object.freeze(
    Array.from(rows, (row, leaf) => (absent(leaf) ? "" : at(strings, row))),
  );
  return { values: out, numbers: null };
}

/** The path of leaf `leaf` from the root record. */
function leafPath(
  leaf: number,
  offsets: readonly Uint32Array[],
  segments: readonly Segment[],
  prefix: Path,
): PathStep[] {
  const indices: number[] = [];
  let item = leaf;
  for (const bounds of offsets.toReversed()) {
    // The last array whose items start at or before the item holds it.
    let low = 0;
    let high = bounds.length - 1;
    while (low + 1 < high) {
      const middle = (low + high) >>> 1;
      if (at(bounds, middle) <= item) {
        low = middle;
      } else {
        high = middle;
      }
    }
    indices.push(item - at(bounds, low));
    item = low;
  }
  indices.push(item);
  const path: PathStep[] = [...prefix];
  for (const segment of segments) {
    const index = segment === null ? indices.pop() : undefined;
    path.push(segment === null ? (index ?? 0) : segment.name);
  }
  return path;
}
