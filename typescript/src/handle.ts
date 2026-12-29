// Typed handles: keys into Data that fix the host type of the result entry
// they name. The spec builder in gecode-iris/build and the interfaces of
// `iris gen --lang typescript` give them, and Data.get reads through them.
import {
  copySelection,
  type BigIntRecordValue,
  type BigIntValue,
  type Copy,
  type RecordValue,
  type Value,
} from "./copy.js";
import { copying } from "./narrowing.js";
import { armAt, fieldOf, rangeOf, valueAt, type PathStep } from "./navigate.js";
import type { RecordSchema, Schema } from "./schema.js";
import type { ValueColumn } from "./transfer.js";

/**
 * The value type a handle promises. `int` includes decimals in their stored
 * units, `record` is a record or the selected arm of a variant, a matrix
 * type names the type of its cells, and `dyn` is any value type.
 */
export type HandleValue =
  | "int"
  | "bigint"
  | "float"
  | "bool"
  | "string"
  | "record"
  | "intMatrix"
  | "floatMatrix"
  | "bigintMatrix"
  | "dyn";

/**
 * The number of arrays a handle's path crosses, or `null` when it is open.
 * A matrix is a value and adds no depth.
 */
export type HandleDepth = 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | null;

/** Whether every successful read gives the entry a value at each of its positions. */
export type Presence = "required" | "maybe";

/**
 * The path of field names from the root record to a result entry, with the
 * value type, depth and presence it promises. `data.get(handle)` checks the
 * promise against the data's schema and returns the entry with the type it
 * gives.
 */
export interface Handle<
  V extends HandleValue = HandleValue,
  D extends HandleDepth = HandleDepth,
  P extends Presence = Presence,
> {
  readonly path: readonly string[];
  readonly valueType: V;
  readonly depth: D;
  readonly presence: P;
}

interface Leaves {
  int: number;
  bigint: number;
  float: number;
  bool: boolean;
  string: string;
  record: RecordValue;
  intMatrix: number[][];
  floatMatrix: number[][];
  bigintMatrix: number[][];
  dyn: Value;
}

interface BigIntLeaves {
  int: bigint;
  bigint: bigint;
  float: number;
  bool: boolean;
  string: string;
  record: BigIntRecordValue;
  intMatrix: bigint[][];
  floatMatrix: number[][];
  bigintMatrix: bigint[][];
  dyn: BigIntValue;
}

/** A position of presence `P`: `null` marks an absent one of a `maybe` handle. */
type Position<T, P extends Presence> = [P] extends ["required"] ? T : T | null;

/** An array of the positions of `T`. */
type Level<T, P extends Presence> = Position<T, P>[];

/** The views of leaves `T` at depths 0 to 8. */
type Depths<T, P extends Presence> = [
  T,
  Level<T, P>,
  Level<Level<T, P>, P>,
  Level<Level<Level<T, P>, P>, P>,
  Level<Level<Level<Level<T, P>, P>, P>, P>,
  Level<Level<Level<Level<Level<T, P>, P>, P>, P>, P>,
  Level<Level<Level<Level<Level<Level<T, P>, P>, P>, P>, P>, P>,
  Level<Level<Level<Level<Level<Level<Level<T, P>, P>, P>, P>, P>, P>, P>,
  Level<Level<Level<Level<Level<Level<Level<Level<T, P>, P>, P>, P>, P>, P>, P>, P>,
];

/** The view of leaves `L` at depth `D`, or `Open` when the depth is open. */
type Shaped<L, D extends HandleDepth, P extends Presence, Open> = D extends number
  ? Depths<L, P>[D]
  : Open;

/** A whole entry of presence `P`: `undefined` marks an absent one of a `maybe` handle. */
type Whole<T, P extends Presence> = [P] extends ["required"] ? T : T | undefined;

/** What `data.get(handle)` returns, with integers as `number`. */
export type ViewOf<H extends Handle> =
  H extends Handle<infer V, infer D, infer P> ? Whole<Shaped<Leaves[V], D, P, Value>, P> : never;

/** What `data.get(handle, { bigint: true })` returns, with integers as `bigint`. */
export type BigIntViewOf<H extends Handle> =
  H extends Handle<infer V, infer D, infer P>
    ? Whole<Shaped<BigIntLeaves[V], D, P, BigIntValue>, P>
    : never;

const HANDLE_VALUES: ReadonlySet<unknown> = new Set<HandleValue>([
  "int",
  "bigint",
  "float",
  "bool",
  "string",
  "record",
  "intMatrix",
  "floatMatrix",
  "bigintMatrix",
  "dyn",
]);

/**
 * Whether `value` is a handle: an object with a nonempty array of field
 * names as `path`, a value type, a depth from 0 to 8 or `null`, and a
 * presence.
 */
export function isHandle(value: unknown): value is Handle {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const path: unknown = Reflect.get(value, "path");
  const depth: unknown = Reflect.get(value, "depth");
  const presence: unknown = Reflect.get(value, "presence");
  return (
    Array.isArray(path) &&
    path.length > 0 &&
    path.every((name) => typeof name === "string") &&
    HANDLE_VALUES.has(Reflect.get(value, "valueType")) &&
    (depth === null ||
      (typeof depth === "number" && Number.isInteger(depth) && depth >= 0 && depth <= 8)) &&
    (presence === "required" || presence === "maybe")
  );
}

/** Why a handle does not fit a schema, and the details. */
export interface HandleMismatch {
  /**
   * `unknown` when the path names no entry, `valueType` or `depth` when an
   * entry it reaches has another one, and `absent` when a `required`
   * handle's entry can be absent.
   */
  readonly reason: "unknown" | "valueType" | "depth" | "absent";
  readonly detail: string;
}

/**
 * Why `handle` does not fit `schema`, or `undefined` when it does: every
 * schema its path reaches, through each arm of a variant that has the next
 * field, must have its value type and depth, and a `required` handle needs
 * a value at each of its positions after every successful read. `own` has the
 * tags of the choice arms that define the field, outermost first, when the
 * handle comes from a statement in them: its value type and depth are then
 * those of its own arm, whatever other arms give the field.
 */
export function handleMismatch(
  handle: Handle,
  schema: RecordSchema,
  own: readonly string[] = [],
): HandleMismatch | undefined {
  const leaves: Reached[] = [];
  const unknown = reach(schema, handle.path, own, 0, false, leaves);
  if (unknown !== undefined) {
    return { reason: "unknown", detail: `the data has no entry '${unknown}' on the handle's path` };
  }
  for (const { schema: leaf, arrays } of leaves) {
    if (!accepts(handle.valueType, leaf)) {
      return {
        reason: "valueType",
        detail: `the handle holds ${handle.valueType} values, but the entry holds ${describe(leaf)}`,
      };
    }
    if (handle.depth !== null && handle.depth !== arrays) {
      return {
        reason: "depth",
        detail: `the handle has depth ${handle.depth}, but the entry has depth ${arrays}`,
      };
    }
  }
  if (handle.presence === "required" && !alwaysPresent(schema, handle.path)) {
    return {
      reason: "absent",
      detail: "the handle requires the entry, but a read can leave it absent",
    };
  }
  return undefined;
}

interface Reached {
  readonly schema: Schema;
  readonly arrays: number;
}

/**
 * Pushes the schemas at the end of `path`, each with the number of arrays
 * crossed to it, and returns the first name that a record outside the arms
 * of variants lacks. Below an arm, a missing field, or one below a value
 * that is not a record, reaches nothing. The variants on the path enter only
 * the arms with the tags `own`, outermost first, and every arm once `own` is
 * used up.
 */
function reach(
  schema: Schema,
  path: readonly string[],
  own: readonly string[],
  arrays: number,
  inArm: boolean,
  leaves: Reached[],
): string | undefined {
  if (schema.kind === "optional") {
    return reach(schema.element, path, own, arrays, inArm, leaves);
  }
  if (schema.kind === "array") {
    return reach(schema.element, path, own, arrays + 1, inArm, leaves);
  }
  const [name, ...rest] = path;
  if (name === undefined) {
    leaves.push({ schema, arrays });
    return undefined;
  }
  if (schema.kind === "record") {
    const field = schema.fields.find(([fieldName]) => fieldName === name);
    if (field === undefined) {
      return inArm ? undefined : name;
    }
    return reach(field[1], rest, own, arrays, inArm, leaves);
  }
  if (schema.kind === "variant") {
    const [tag, ...inner] = own;
    for (const [armTag, record] of schema.arms) {
      if (tag !== undefined && armTag !== tag) {
        continue;
      }
      const field = record.fields.find(([fieldName]) => fieldName === name);
      const unknown =
        field === undefined ? undefined : reach(field[1], rest, inner, arrays, true, leaves);
      if (unknown !== undefined) {
        return unknown;
      }
    }
    return undefined;
  }
  return inArm ? undefined : name;
}

function accepts(valueType: HandleValue, schema: Schema): boolean {
  switch (valueType) {
    case "record":
      return schema.kind === "record" || schema.kind === "variant";
    case "dyn":
      return true;
    case "intMatrix":
    case "floatMatrix":
    case "bigintMatrix":
      return schema.kind === "matrix" && `${schema.element.kind}Matrix` === valueType;
    default:
      return schema.kind === valueType;
  }
}

function describe(schema: Schema): string {
  return schema.kind === "matrix" ? `${schema.element.kind} matrices` : `${schema.kind} values`;
}

/** Whether every successful read gives the entry at `path` a value at each position. */
function alwaysPresent(schema: Schema, path: readonly string[]): boolean {
  let current = schema;
  let rest = path;
  for (;;) {
    switch (current.kind) {
      case "optional":
        return false;
      case "array":
      case "matrix":
        current = current.element;
        break;
      case "record": {
        const [name, ...tail] = rest;
        if (name === undefined) {
          return true;
        }
        const field = current.fields.find(([fieldName]) => fieldName === name);
        if (field === undefined) {
          return false;
        }
        current = field[1];
        rest = tail;
        break;
      }
      case "variant": {
        const [name, ...tail] = rest;
        if (name === undefined) {
          return true;
        }
        return (
          current.arms.length > 0 &&
          current.arms.every(([, record]) => {
            const field = record.fields.find(([fieldName]) => fieldName === name);
            return field !== undefined && alwaysPresent(field[1], tail);
          })
        );
      }
      default:
        return rest.length === 0;
    }
  }
}

/** Where a path leads from one value: to nothing, to an array to cross, or to a value. */
type Step =
  | { readonly kind: "absent" }
  | {
      readonly kind: "array";
      readonly offsets: Uint32Array;
      readonly element: ValueColumn;
      readonly row: number;
      readonly rest: readonly string[];
    }
  | { readonly kind: "value"; readonly column: ValueColumn; readonly row: number };

/**
 * Follows `path` from row `row` of `column` up to the next array, through
 * records, selected arms and optional values, pushing the names it takes
 * onto `steps`. A field that the selected arm lacks, or an absent optional
 * value, makes the position absent.
 */
function walk(column: ValueColumn, row: number, path: readonly string[], steps: PathStep[]): Step {
  let rest = path;
  for (;;) {
    if (column.kind === "optional") {
      const { start, end } = rangeOf(column.offsets, row);
      if (start === end) {
        return { kind: "absent" };
      }
      column = column.element;
      row = start;
      continue;
    }
    if (column.kind === "array") {
      return { kind: "array", offsets: column.offsets, element: column.element, row, rest };
    }
    const [name, ...tail] = rest;
    if (name === undefined) {
      return { kind: "value", column, row };
    }
    const record =
      column.kind === "variant"
        ? armAt(column, row)
        : column.kind === "record"
          ? { column, row }
          : undefined;
    const field = record === undefined ? undefined : fieldOf(record.column, name);
    if (record === undefined || field === undefined) {
      return { kind: "absent" };
    }
    steps.push(name);
    column = field.column;
    row = record.row;
    rest = tail;
  }
}

/**
 * The entry that `handle` names from row 0 of `root`, as the handle's view,
 * or `undefined` when it is absent. Integers are `bigint` when `bigint` is
 * set. The handle must fit the root's schema.
 */
export function readHandle(root: ValueColumn, handle: Handle, bigint: boolean): Copy | undefined {
  const steps: PathStep[] = [];
  const step = walk(root, 0, handle.path, steps);
  return step.kind === "absent" ? undefined : viewOf(step, handle.depth, steps, bigint);
}

/**
 * The view of the positions from `step`, `depth` arrays deep or, when the
 * depth is open, as deep as the data goes. An absent position is `null`.
 */
function viewOf(step: Step, depth: number | null, steps: PathStep[], bigint: boolean): Copy {
  switch (step.kind) {
    case "absent":
      return null;
    case "value":
      if (depth !== null && depth !== 0) {
        throw new TypeError("the data has a value where the handle expects an array");
      }
      return copying(steps, () => copySelection(valueAt(step.column, step.row), bigint));
    case "array":
      break;
  }
  if (depth === 0) {
    throw new TypeError("the data has an array where the handle expects a value");
  }
  const { start, end } = rangeOf(step.offsets, step.row);
  const items: Copy[] = [];
  for (let row = start; row < end; row++) {
    const inner = [...steps, row - start];
    const next = walk(step.element, row, step.rest, inner);
    items.push(viewOf(next, depth === null ? null : depth - 1, inner, bigint));
  }
  return items;
}
