// Expressions: typed by their value type only, stored as postfix operations.
//
// An expression is a flat list of operations in postfix order, so building,
// printing and dropping one never recurses. Its type parameter is the value
// type; whether a value is a scalar or an array is the language's business,
// which `build()` checks.
import { isHandle, type HandleValue } from "../handle.js";

/**
 * The value type of an expression. A matrix field is indexed like an array
 * of its cells, so its expressions have the type of its cells.
 */
export type ExprType = "int" | "bigint" | "float" | "bool" | "string" | "record" | "dyn";

/** The value type of the expressions of a field of value type `V`. */
export type ExprOf<V extends HandleValue> = V extends "intMatrix"
  ? "int"
  : V extends "floatMatrix"
    ? "float"
    : V extends "bigintMatrix"
      ? "bigint"
      : V;

/** Value types with `plus`, `minus`, `neg`, `sum` and comprehension sums. */
export type Additive = "int" | "bigint" | "float" | "dyn";
/** Value types with `times` and `div`. */
export type Multiplicative = "int" | "float" | "dyn";
/** Value types with `rem`. */
export type Integral = "int" | "dyn";
/** Value types with `lt`, `le`, `gt`, `ge`, `min` and `max`. */
export type Ordered = "int" | "bigint" | "float" | "string" | "dyn";
/** Value types with `eq` and `ne`. */
export type Equatable = "int" | "bigint" | "float" | "string" | "bool" | "dyn";
/** Value types with `not`, `and` and `or`. */
export type Logical = "bool" | "dyn";
/** Value types with fields and tags: records, variants and `dyn`. */
export type Fields = "record" | "dyn";

/**
 * The JavaScript literal of a value type: an int or a float is a number.
 * It distributes over a union, so an operand of any of several types takes
 * a literal of each.
 */
export type Literal<T extends ExprType> = T extends "int" | "float"
  ? number
  : T extends "bigint"
    ? bigint
    : T extends "string"
      ? string
      : T extends "bool"
        ? boolean
        : T extends "dyn"
          ? number | bigint | string | boolean
          : never;

/**
 * An expression usable where a `T` is expected: one of type `T`, one of
 * type `dyn`, or a literal. Every expression is usable where a `dyn` is.
 */
export type Operand<T extends ExprType> =
  | ([T] extends ["dyn"] ? Operable<ExprType> : Operable<T> | Operable<"dyn">)
  | Literal<T>;

/** @internal Where a handle comes from: a definition of a builder, or a path written out. */
export type Origin =
  | { readonly kind: "definition"; readonly builder: number; readonly definition: number }
  | { readonly kind: "declared"; readonly path: readonly string[] };

/** @internal An operator of two operands. */
export type BinaryOperator =
  | "||"
  | "&&"
  | "=="
  | "!="
  | "<"
  | "<="
  | ">"
  | ">="
  | "+"
  | "-"
  | "*"
  | "/"
  | "%";

/** @internal A built-in function. */
export type FunctionName =
  | "size"
  | "distinct"
  | "sum"
  | "min"
  | "max"
  | "flatten"
  | "present"
  | "floor"
  | "ceil"
  | "round";

/** @internal The aggregate of a comprehension. */
export type Quantifier = "all" | "any" | "sum";

/** @internal One postfix operation. */
export type Op =
  /** An int literal, checked to be a 64-bit integer when printed. */
  | { readonly op: "int"; readonly value: number | bigint }
  /** Decimal digits with an optional leading `-`, checked when printed. */
  | { readonly op: "bigint"; readonly digits: string }
  | { readonly op: "float"; readonly value: number }
  | { readonly op: "string"; readonly value: string }
  | { readonly op: "bool"; readonly value: boolean }
  /** A field, local, parameter or index of a builder, named where it is used. */
  | { readonly op: "ref"; readonly origin: Origin }
  /** A comprehension's binder, and the field it ranges over when the domain is or ends with one. */
  | { readonly op: "binder"; readonly id: number; readonly domain: Origin | null }
  /** A name written as given. */
  | { readonly op: "name"; readonly name: string }
  | { readonly op: "library"; readonly namespace: string; readonly name: string }
  | { readonly op: "unary"; readonly operator: "-" | "!" }
  | { readonly op: "binary"; readonly operator: BinaryOperator }
  | { readonly op: "is"; readonly tag: string }
  /** `.path` on the operand. */
  | { readonly op: "member"; readonly path: string }
  /** `.path` on the operand, from its record to a field's definition. */
  | { readonly op: "memberOf"; readonly origin: Origin }
  /** `[index]` on the operand: pops the index, then the operand. */
  | { readonly op: "at" }
  | { readonly op: "call"; readonly name: FunctionName }
  /** Pops the body, the filter when there is one, then the domain. */
  | {
      readonly op: "comprehension";
      readonly quantifier: Quantifier;
      readonly binder: number;
      readonly name: string | null;
      readonly filter: boolean;
    }
  /** A reference resolved where the statement that holds it was recorded. */
  | { readonly op: "path"; readonly path: string }
  /** An iteration index, named when printed. */
  | { readonly op: "index"; readonly definition: number };

/**
 * Anything usable in an expression: an expression, a field, a local, a
 * parameter, a binder or an index, whose values have type `T`. Comparisons
 * take an operand of the same value type, so an int never meets a float or
 * a string.
 */
export class Operable<out T extends ExprType> {
  /** The value type of the expression. */
  readonly exprType: T;
  /** @internal The postfix operations. */
  readonly ops: readonly Op[];

  /** @internal */
  constructor(exprType: T, ops: readonly Op[]) {
    this.exprType = exprType;
    this.ops = ops;
  }

  /** `this + other`. */
  plus(this: Operable<T & Additive>, other: Operand<T>): Expr<T> {
    return binary(this, other, "+", this.exprType);
  }

  /** `this - other`. */
  minus(this: Operable<T & Additive>, other: Operand<T>): Expr<T> {
    return binary(this, other, "-", this.exprType);
  }

  /** `this * other`. */
  times(this: Operable<T & Multiplicative>, other: Operand<T>): Expr<T> {
    return binary(this, other, "*", this.exprType);
  }

  /** `this / other`. */
  div(this: Operable<T & Multiplicative>, other: Operand<T>): Expr<T> {
    return binary(this, other, "/", this.exprType);
  }

  /** `this % other`. */
  rem(this: Operable<T & Integral>, other: Operand<T>): Expr<T> {
    return binary(this, other, "%", this.exprType);
  }

  /** `-this`. */
  neg(this: Operable<T & Additive>): Expr<T> {
    return new Expr(this.exprType, [...this.ops, { op: "unary", operator: "-" }]);
  }

  /** `this < other`. */
  lt(this: Operable<Ordered>, other: Operand<T>): Expr<"bool"> {
    return binary(this, other, "<", "bool");
  }

  /** `this <= other`. */
  le(this: Operable<Ordered>, other: Operand<T>): Expr<"bool"> {
    return binary(this, other, "<=", "bool");
  }

  /** `this > other`. */
  gt(this: Operable<Ordered>, other: Operand<T>): Expr<"bool"> {
    return binary(this, other, ">", "bool");
  }

  /** `this >= other`. */
  ge(this: Operable<Ordered>, other: Operand<T>): Expr<"bool"> {
    return binary(this, other, ">=", "bool");
  }

  /** `this == other`. */
  eq(this: Operable<Equatable>, other: Operand<T>): Expr<"bool"> {
    return binary(this, other, "==", "bool");
  }

  /** `this != other`. */
  ne(this: Operable<Equatable>, other: Operand<T>): Expr<"bool"> {
    return binary(this, other, "!=", "bool");
  }

  /** `this && other`. */
  and(this: Operable<T & Logical>, other: Operand<T>): Expr<T> {
    return binary(this, other, "&&", this.exprType);
  }

  /** `this || other`. */
  or(this: Operable<T & Logical>, other: Operand<T>): Expr<T> {
    return binary(this, other, "||", this.exprType);
  }

  /** `!this`. */
  not(this: Operable<T & Logical>): Expr<T> {
    return new Expr(this.exprType, [...this.ops, { op: "unary", operator: "!" }]);
  }

  /** `this[index]`. */
  at(index: Operand<"int">): Expr<T> {
    return new Expr(this.exprType, [...this.ops, ...operandOps(index, "int"), { op: "at" }]);
  }

  /** `this is tag`: whether a variant has the arm `tag`. */
  is(this: Operable<Fields>, tag: string): Expr<"bool"> {
    return new Expr("bool", [...this.ops, { op: "is", tag: tag }]);
  }

  /** `this.path`: the path from this record to `field`. */
  get<V extends HandleValue>(this: Operable<Fields>, field: FieldLike<V>): Expr<ExprOf<V>> {
    return new Expr(exprOf(field.valueType), [
      ...this.ops,
      { op: "memberOf", origin: originOf(field) },
    ]);
  }

  /** `this.name`, for a field that has no handle here. */
  member(this: Operable<Fields>, field: string): Expr<"dyn"> {
    return new Expr("dyn", [...this.ops, { op: "member", path: field }]);
  }

  /** The same expression, with its value type left to the reader spec. */
  dynamic(): Expr<"dyn"> {
    return new Expr("dyn", this.ops);
  }
}

/** An expression whose values have type `T`. */
export class Expr<T extends ExprType> extends Operable<T> {}

/**
 * What `get` names: a field handle of a builder, or one written
 * out by a view.
 */
export interface FieldLike<V extends HandleValue> {
  readonly path: readonly string[];
  readonly valueType: V;
}

/** @internal The value type of the expressions of a field. */
export function exprOf<V extends HandleValue>(valueType: V): ExprOf<V>;
export function exprOf(valueType: HandleValue): ExprType {
  switch (valueType) {
    case "intMatrix":
      return "int";
    case "floatMatrix":
      return "float";
    case "bigintMatrix":
      return "bigint";
    default:
      return valueType;
  }
}

/** The origin of a builder handle, or the path of a handle written out. */
function originOf(field: FieldLike<HandleValue>): Origin {
  const origin: unknown = Reflect.get(field, "origin");
  return isOrigin(origin) ? origin : { kind: "declared", path: [...field.path] };
}

function isOrigin(value: unknown): value is Origin {
  return typeof value === "object" && value !== null && Reflect.get(value, "kind") === "definition";
}

/**
 * @internal The operations of `value` where a `type` is expected: an
 * expression's own, or a literal's. A number is an int where an int is
 * expected and a float where a float is; where a `dyn` is, an integer is an
 * int. A handle written out, as by a view, refers to its path and fails
 * the provenance check.
 */
export function operandOps(value: unknown, type: ExprType): readonly Op[] {
  if (value instanceof Operable) {
    return value.ops;
  }
  switch (typeof value) {
    case "number":
      return [
        type === "float" || (type === "dyn" && !Number.isInteger(value))
          ? { op: "float", value }
          : { op: "int", value },
      ];
    case "bigint":
      return [{ op: "bigint", digits: value.toString() }];
    case "string":
      return [{ op: "string", value }];
    case "boolean":
      return [{ op: "bool", value }];
    default:
      if (isHandle(value)) {
        return [{ op: "ref", origin: { kind: "declared", path: [...value.path] } }];
      }
      throw new TypeError(
        "an operand is an expression, a handle of this builder or a number, bigint, string or boolean",
      );
  }
}

function binary<R extends ExprType>(
  left: Operable<ExprType>,
  right: unknown,
  operator: BinaryOperator,
  result: R,
): Expr<R> {
  return new Expr(result, [
    ...left.ops,
    ...operandOps(right, left.exprType),
    { op: "binary", operator },
  ]);
}

/** The value type of the expression of a literal or an operable. */
type TypeOf<X> =
  X extends Operable<infer T>
    ? T
    : X extends number
      ? "int"
      : X extends bigint
        ? "bigint"
        : X extends string
          ? "string"
          : X extends boolean
            ? "bool"
            : never;

/** Anything an expression can be made of: an operable or a literal. */
export type Expression = Operable<ExprType> | number | bigint | string | boolean;

function typeOf(value: Expression): ExprType {
  if (value instanceof Operable) {
    return value.exprType;
  }
  switch (typeof value) {
    case "number":
      return Number.isInteger(value) ? "int" : "float";
    case "bigint":
      return "bigint";
    case "string":
      return "string";
    default:
      return "bool";
  }
}

/**
 * A literal or the expression of an operable: `lit(3)` is an int,
 * `lit(3n)` a bigint, `lit("x")` a string and `lit(true)` a bool. A float
 * literal is `floatLit(1.5)`.
 */
export function lit<X extends Expression>(value: X): Expr<TypeOf<X>>;
export function lit(value: Expression): Expr<ExprType> {
  const type = typeOf(value);
  return new Expr(type === "float" ? "int" : type, operandOps(value, "int"));
}

/**
 * An int literal of any 64-bit value: `intLit(-9223372036854775808n)`. A
 * number literal is an int only within `Number.MAX_SAFE_INTEGER`.
 */
export function intLit(value: number | bigint): Expr<"int"> {
  return new Expr("int", [{ op: "int", value }]);
}

/** A float literal: `floatLit(2)` prints `2.0`. */
export function floatLit(value: number): Expr<"float"> {
  return new Expr("float", [{ op: "float", value: value }]);
}

/**
 * A bigint literal from its decimal digits, with an optional leading `-`:
 * `big("12")` and `big(12n)` print `12n`.
 */
export function big(digits: string | bigint): Expr<"bigint"> {
  return new Expr("bigint", [{ op: "bigint", digits: String(digits) }]);
}

/**
 * The constant `name` of the host library `namespace`, as `namespace.name`.
 * Its type is the constant's, which `build()` checks; give it as `type`.
 */
export function library<T extends ExprType = "dyn">(
  namespace: string,
  constant: string,
  type?: T,
): Expr<T>;
export function library(
  namespace: string,
  constant: string,
  type: ExprType = "dyn",
): Expr<ExprType> {
  return new Expr(type, [{ op: "library", namespace, name: constant }]);
}

/**
 * A name written as given, for a binding that has no handle here, such as
 * a section arm that a condition names before its declaration.
 */
export function name(spelling: string): Expr<"dyn"> {
  return new Expr("dyn", [{ op: "name", name: spelling }]);
}

function call<T extends ExprType>(type: T, fn: FunctionName, argument: Expression): Expr<T> {
  return new Expr(type, [...operandOps(argument, typeOf(argument)), { op: "call", name: fn }]);
}

/** `size(x)`: the number of elements, matrix rows or characters. */
export function size(x: Expression): Expr<"int"> {
  return call("int", "size", x);
}

/** `distinct(x)`. */
export function distinct(x: Expression): Expr<"bool"> {
  return call("bool", "distinct", x);
}

/** `present(x)`. */
export function present(x: Expression): Expr<"bool"> {
  return call("bool", "present", x);
}

/** `sum(x)`. */
export function sum<T extends Additive>(x: Operable<T>): Expr<T> {
  return call(x.exprType, "sum", x);
}

/** `min(x)`. */
export function min<T extends Ordered>(x: Operable<T>): Expr<T> {
  return call(x.exprType, "min", x);
}

/** `max(x)`. */
export function max<T extends Ordered>(x: Operable<T>): Expr<T> {
  return call(x.exprType, "max", x);
}

/** `flatten(x)`. */
export function flatten<T extends ExprType>(x: Operable<T>): Expr<T> {
  return call(x.exprType, "flatten", x);
}

function rounding(fn: FunctionName, x: Operand<"float">): Expr<"int"> {
  return new Expr("int", [...operandOps(x, "float"), { op: "call", name: fn }]);
}

/** `floor(x)`. */
export function floor(x: Operand<"float">): Expr<"int"> {
  return rounding("floor", x);
}

/** `ceil(x)`. */
export function ceil(x: Operand<"float">): Expr<"int"> {
  return rounding("ceil", x);
}

/** `round(x)`. */
export function round(x: Operand<"float">): Expr<"int"> {
  return rounding("round", x);
}

/** The binder of a comprehension, such as `x` in `all(x in xs: x > 0)`. */
export class Binder<T extends ExprType> extends Operable<T> {}

let nextBinder = 0;

/**
 * A comprehension over the elements of `domain`, finished by `all`, `any`
 * or `sum`.
 */
export function over<T extends ExprType>(domain: Operable<T>): Over<T> {
  // A binder's elements are the records of the field that its domain ends with, which its paths
  // start from.
  const last = domain.ops.at(-1);
  const field =
    last !== undefined && ((domain.ops.length === 1 && last.op === "ref") || last.op === "memberOf")
      ? last.origin
      : null;
  nextBinder += 1;
  return new Over(
    domain.ops,
    new Binder(domain.exprType, [{ op: "binder", id: nextBinder, domain: field }]),
    nextBinder,
  );
}

/** A comprehension being written: `f(x in domain where filter: body)`. */
export class Over<T extends ExprType> {
  readonly #domain: readonly Op[];
  readonly #binder: Binder<T>;
  readonly #id: number;
  #name: string | null = null;
  #filter: readonly Op[] | null = null;

  /** @internal */
  constructor(domain: readonly Op[], binder: Binder<T>, id: number) {
    this.#domain = domain;
    this.#binder = binder;
    this.#id = id;
  }

  /** Names the binder in the text. By default it gets a fresh name. */
  named(binder: string): this {
    this.#name = binder;
    return this;
  }

  /** Keeps only the elements for which `predicate` holds: `where p`. */
  filter(predicate: (binder: Binder<T>) => Operand<"bool">): this {
    this.#filter = operandOps(predicate(this.#binder), "bool");
    return this;
  }

  /** `all(x in xs: p)`. */
  all(predicate: (binder: Binder<T>) => Operand<"bool">): Expr<"bool"> {
    return this.#finish("all", "bool", operandOps(predicate(this.#binder), "bool"));
  }

  /** `any(x in xs: p)`. */
  any(predicate: (binder: Binder<T>) => Operand<"bool">): Expr<"bool"> {
    return this.#finish("any", "bool", operandOps(predicate(this.#binder), "bool"));
  }

  /** `sum(x in xs: e)`. */
  sum<U extends Additive>(body: (binder: Binder<T>) => Operable<U>): Expr<U> {
    const value = body(this.#binder);
    return this.#finish("sum", value.exprType, value.ops);
  }

  #finish<U extends ExprType>(quantifier: Quantifier, type: U, body: readonly Op[]): Expr<U> {
    return new Expr(type, [
      ...this.#domain,
      ...(this.#filter ?? []),
      ...body,
      {
        op: "comprehension",
        quantifier,
        binder: this.#id,
        name: this.#name,
        filter: this.#filter !== null,
      },
    ]);
  }
}
