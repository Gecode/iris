// Checked narrowing of Iris ints and bigints to fixed-width JavaScript
// numbers, and the paths of the values that do not fit.
import { NarrowingError } from "./errors.js";
import type { Path, PathStep } from "./navigate.js";

/**
 * A type that ints and bigints narrow to: a fixed-width integer type of a
 * typed array, or `number`, whose integers are exact within
 * `Number.MAX_SAFE_INTEGER` in magnitude.
 */
export type NarrowTarget =
  | "int8"
  | "uint8"
  | "int16"
  | "uint16"
  | "int32"
  | "uint32"
  | "int64"
  | "uint64"
  | "number";

/** The targets whose values are `bigint`. */
export type BigIntTarget = "int64" | "uint64";

/** The typed array of each target. */
export interface TypedArrays {
  readonly int8: Int8Array;
  readonly uint8: Uint8Array;
  readonly int16: Int16Array;
  readonly uint16: Uint16Array;
  readonly int32: Int32Array;
  readonly uint32: Uint32Array;
  readonly int64: BigInt64Array;
  readonly uint64: BigUint64Array;
  readonly number: Float64Array;
}

/** A typed array of a target, and how to set its elements. */
export interface TargetArray {
  readonly array: TypedArrays[NarrowTarget];
  /** Sets element `index` to `value`, which fits the target. */
  readonly set: (index: number, value: bigint) => void;
}

interface TargetRange {
  readonly min: bigint;
  readonly max: bigint;
  /** Allocates a typed array of `length` elements of the target, all zero. */
  readonly allocate: (length: number) => TargetArray;
}

/** A target whose typed array holds `number` elements. */
function numbers(
  min: bigint,
  max: bigint,
  array: (length: number) => TypedArrays[NarrowTarget] & { [index: number]: number },
): TargetRange {
  return {
    min,
    max,
    allocate: (length) => {
      const out = array(length);
      return {
        array: out,
        set: (index, value) => {
          out[index] = Number(value);
        },
      };
    },
  };
}

/** A target whose typed array holds `bigint` elements. */
function bigints(
  min: bigint,
  max: bigint,
  array: (length: number) => BigInt64Array | BigUint64Array,
): TargetRange {
  return {
    min,
    max,
    allocate: (length) => {
      const out = array(length);
      return {
        array: out,
        set: (index, value) => {
          out[index] = value;
        },
      };
    },
  };
}

const SAFE = BigInt(Number.MAX_SAFE_INTEGER);

const TARGETS: Readonly<Record<NarrowTarget, TargetRange>> = {
  int8: numbers(-(2n ** 7n), 2n ** 7n - 1n, (length) => new Int8Array(length)),
  uint8: numbers(0n, 2n ** 8n - 1n, (length) => new Uint8Array(length)),
  int16: numbers(-(2n ** 15n), 2n ** 15n - 1n, (length) => new Int16Array(length)),
  uint16: numbers(0n, 2n ** 16n - 1n, (length) => new Uint16Array(length)),
  int32: numbers(-(2n ** 31n), 2n ** 31n - 1n, (length) => new Int32Array(length)),
  uint32: numbers(0n, 2n ** 32n - 1n, (length) => new Uint32Array(length)),
  int64: bigints(-(2n ** 63n), 2n ** 63n - 1n, (length) => new BigInt64Array(length)),
  uint64: bigints(0n, 2n ** 64n - 1n, (length) => new BigUint64Array(length)),
  number: numbers(-SAFE, SAFE, (length) => new Float64Array(length)),
};

/** Whether `target` names a narrowing target. */
function isTarget(target: string): target is NarrowTarget {
  return Object.hasOwn(TARGETS, target);
}

/** Checks that `target` names a narrowing target, else throws `TypeError`. */
export function checkTarget(target: unknown): NarrowTarget {
  if (typeof target === "string" && isTarget(target)) {
    return target;
  }
  throw new TypeError(
    `a narrowing target is an integer type from int8 to uint64 or number, not ${String(target)}`,
  );
}

/** Whether `value` fits `target`. */
export function fits(value: bigint, target: NarrowTarget): boolean {
  const { min, max } = TARGETS[target];
  return value >= min && value <= max;
}

/** A typed array of `length` elements of `target`, all zero. */
export function allocate(target: NarrowTarget, length: number): TargetArray {
  return TARGETS[target].allocate(length);
}

/** `value`, which fits `target`, as the element type of the target. */
export function narrowed(value: bigint, target: NarrowTarget): number | bigint {
  return target === "int64" || target === "uint64" ? value : Number(value);
}

/** The error for `value` at `path`, which does not fit `target`. */
export function narrowingError(path: Path, value: bigint, target: NarrowTarget): NarrowingError {
  const { min, max } = TARGETS[target];
  return NarrowingError.create(path, value, target, min, max);
}

/**
 * An integer that does not fit `number` in a copy, on its way up from the
 * value to the start of the copy. Each level that it leaves adds its step, so
 * a successful copy spends nothing on paths.
 */
export class Misfit extends Error {
  readonly value: bigint;
  /** The steps from the start of the copy to the value, last step first. */
  readonly steps: PathStep[] = [];

  constructor(value: bigint) {
    super("an integer does not fit number");
    this.value = value;
  }
}

/** Adds `step` to a `Misfit` that leaves its level, and throws it, or any other error, on. */
export function unwound(error: unknown, step: PathStep): unknown {
  if (error instanceof Misfit) {
    error.steps.push(step);
  }
  return error;
}

/**
 * Runs a copy that starts at `prefix`, turning a `Misfit` into the
 * `NarrowingError` of its full path.
 */
export function copying<T>(prefix: Path, copy: () => T): T {
  try {
    return copy();
  } catch (error) {
    if (error instanceof Misfit) {
      throw narrowingError([...prefix, ...error.steps.toReversed()], error.value, "number");
    }
    throw error;
  }
}

/** An integer as a `bigint`, or as a `number` when it is safe, else a `Misfit`. */
export function integer(value: bigint, bigint: boolean): bigint | number {
  return bigint ? value : safeNumber(value);
}

/** An integer as a `number` when it is safe, else a `Misfit`. */
export function safeNumber(value: bigint): number {
  if (value > SAFE || value < -SAFE) {
    throw new Misfit(value);
  }
  return Number(value);
}
