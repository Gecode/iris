// Readers: scalars, matrices and the fluent field statement.
import type { CallSite } from "../call-sites.js";
import type { HandleDepth, HandleValue, Presence } from "../handle.js";
import { operandOps, type Op, type Operable, type Operand, type Origin } from "./expr.js";
import { Field, Index } from "./field.js";
import { checkedName, Choice, Scope } from "./scope.js";
import { caller } from "./site.js";
import { CLOSE, expr, OPEN, text, type State, type Token } from "./state.js";
import { quoted } from "./text.js";

/** The depth after one more array: past 8 the depth is open. */
export type Next<D extends HandleDepth> = D extends number
  ? [1, 2, 3, 4, 5, 6, 7, 8, null][D]
  : null;

type Previous = [never, 0, 1, 2, 3, 4, 5, 6, 7];

/** Depth `D` with `A` more arrays. */
export type Raise<D extends HandleDepth, A extends HandleDepth> = A extends 0
  ? D
  : A extends number
    ? Raise<Next<D>, Previous[A]>
    : null;

const DEPTHS: readonly HandleDepth[] = [0, 1, 2, 3, 4, 5, 6, 7, 8];

function raise(depth: HandleDepth, arrays: HandleDepth): HandleDepth {
  if (depth === null || arrays === null || depth + arrays > 8) {
    return null;
  }
  // The sum of two depths that is at most 8 is a depth.
  return DEPTHS[depth + arrays] ?? null;
}

/**
 * A reader written without a callback: it reads values of type `V` and adds
 * `A` arrays to the depth of its field.
 */
export class Reader<V extends HandleValue, A extends HandleDepth> {
  /** The value type of the field it reads. */
  readonly valueType: V;
  /** The arrays it adds to the field's depth. */
  readonly arrays: A;
  /** @internal */
  readonly tokens: readonly Token[];

  /** @internal */
  constructor(valueType: V, arrays: A, tokens: readonly Token[]) {
    this.valueType = valueType;
    this.arrays = arrays;
    this.tokens = tokens;
  }
}

/** A scalar reader, such as `int`, `0..<n` or `one of "a" | "b"`. */
export class Scalar<V extends HandleValue> extends Reader<V, 0> {
  /** @internal */
  constructor(valueType: V, tokens: readonly Token[]) {
    super(valueType, 0, tokens);
  }

  /** `subtract k`: the value read less `k`. */
  subtract(this: Scalar<"int">, k: Operand<"int">): Scalar<"int"> {
    return new Scalar("int", [
      ...this.tokens,
      text(" subtract "),
      expr(operandOps(k, "int"), "atom"),
    ]);
  }

  /** `... as indices from b`: the position of the label, counting from `b`. Applies to `one of`. */
  asIndicesFrom(this: Scalar<"string">, base: number | bigint): Scalar<"int"> {
    return new Scalar("int", [...this.tokens, text(" as indices from "), intToken(base)]);
  }
}

/**
 * An int literal in a reader, a safe integer or a `bigint`, which `build()`
 * refuses when it is neither or is beyond 64 bits, as it does in an
 * expression.
 */
function intToken(value: number | bigint): Token {
  return expr([{ op: "int", value }], "expr");
}

function scalar<V extends HandleValue>(valueType: V, spelling: string): Scalar<V> {
  return new Scalar(valueType, [text(spelling)]);
}

/** `int`. */
export function int(): Scalar<"int"> {
  return scalar("int", "int");
}

/** `float`. */
export function float(): Scalar<"float"> {
  return scalar("float", "float");
}

/** `bigint`. */
export function bigint(): Scalar<"bigint"> {
  return scalar("bigint", "bigint");
}

/** `word`. */
export function word(): Scalar<"string"> {
  return scalar("string", "word");
}

/** `rest`: the rest of the line. */
export function rest(): Scalar<"string"> {
  return scalar("string", "rest");
}

/** `raw`: the line as it is. */
export function raw(): Scalar<"string"> {
  return scalar("string", "raw");
}

/** A numeric range, `low..high` or `low..<high`, with either end left out. */
export class Range<V extends "int" | "float" | "bigint"> extends Scalar<V> {
  readonly #low: readonly Op[] | null;
  readonly #high: readonly Op[] | null;

  /** @internal */
  constructor(
    valueType: V,
    low: readonly Op[] | null,
    high: readonly Op[] | null,
    operator: ".." | "..<",
  ) {
    const tokens: Token[] = [];
    if (low !== null) {
      tokens.push(expr(low, "sum"));
    }
    tokens.push(text(operator));
    if (high !== null) {
      tokens.push(expr(high, "sum"));
    }
    super(valueType, tokens);
    this.#low = low;
    this.#high = high;
  }

  /** The range up to `high` inclusive: `low..high`. */
  to(high: Operand<V>): Range<V> {
    return new Range(this.valueType, this.#low, operandOps(high, this.valueType), "..");
  }

  /** The range up to `high` exclusive: `low..<high`. */
  below(high: Operand<V>): Range<V> {
    return new Range(this.valueType, this.#low, operandOps(high, this.valueType), "..<");
  }

  /** @internal The bounds, when both are given. */
  get bounds(): readonly Token[] | null {
    return this.#low === null || this.#high === null ? null : this.tokens;
  }
}

function lowBound<V extends "int" | "float" | "bigint">(valueType: V, low: unknown): Range<V> {
  return new Range(valueType, low === undefined ? null : operandOps(low, valueType), null, "..");
}

/**
 * An int reader restricted to a range: `range(1)` prints `1..`,
 * `range(0).below(n)` prints `0..<n`, `range(0).to(n)` prints `0..n` and
 * `range().below(5)` prints `..<5`.
 */
export function range(low?: Operand<"int">): Range<"int"> {
  return lowBound("int", low);
}

/** A float reader restricted to a range: `floatRange(lo).to(1.5)` prints `lo..1.5`. */
export function floatRange(low?: Operand<"float">): Range<"float"> {
  return lowBound("float", low);
}

/** A bigint reader restricted to a range: `bigintRange(1n)` prints `1n..`. */
export function bigintRange(low?: Operand<"bigint">): Range<"bigint"> {
  return lowBound("bigint", low);
}

/**
 * `decimal places p`: an exact decimal, stored as an int in units of
 * `10 ** -p`, with an optional bound.
 */
export class Decimal extends Scalar<"int"> {
  #bound(operator: string, limit: Operand<"int">): Scalar<"int"> {
    return new Scalar("int", [
      ...this.tokens,
      text(` ${operator} `),
      expr(operandOps(limit, "int"), "sum"),
    ]);
  }

  /** `decimal places p < x`. */
  lt(limit: Operand<"int">): Scalar<"int"> {
    return this.#bound("<", limit);
  }

  /** `decimal places p <= x`. */
  le(limit: Operand<"int">): Scalar<"int"> {
    return this.#bound("<=", limit);
  }

  /** `decimal places p > x`. */
  gt(limit: Operand<"int">): Scalar<"int"> {
    return this.#bound(">", limit);
  }

  /** `decimal places p >= x`. */
  ge(limit: Operand<"int">): Scalar<"int"> {
    return this.#bound(">=", limit);
  }

  /** `decimal places p in a..b`, or `in a..<b` for a half-open range; both bounds are needed. */
  within(interval: Range<"int">): Scalar<"int"> {
    const { bounds } = interval;
    if (bounds === null) {
      throw new TypeError("`within` takes a range with both bounds");
    }
    return new Scalar("int", [...this.tokens, text(" in "), ...bounds]);
  }
}

/** `decimal places p`. */
export function decimal(places: number): Decimal {
  return new Decimal("int", [text("decimal places "), intToken(places)]);
}

function labels(choices: readonly string[]): string {
  return choices.map((label) => quoted(label)).join(" | ");
}

/** `one of "a" | "b"`: one of the labels, as a string. */
export function oneOf(choices: readonly string[]): Scalar<"string"> {
  return scalar("string", `one of ${labels(choices)}`);
}

/** A packing of a matrix layout, as Iris writes it. */
export type Packing =
  | "full"
  | "lower by rows"
  | "lower by columns"
  | "lower diagonal by rows"
  | "lower diagonal by columns"
  | "upper by rows"
  | "upper by columns"
  | "upper diagonal by rows"
  | "upper diagonal by columns";

/** `layouts { "LABEL" => packing, ... }`: a label naming a matrix layout. */
export function layouts(
  packings: readonly (readonly [label: string, packing: Packing])[],
): Scalar<"string"> {
  const site = caller();
  const tokens: Token[] = [text("layouts"), OPEN];
  for (const [label, packing] of packings) {
    tokens.push({ token: "statement", site }, text(`${quoted(label)} => ${packing}`));
  }
  tokens.push(CLOSE);
  return new Scalar("string", tokens);
}

/** The value type of a matrix of cells of type `V`. */
export type MatrixOf<V extends "int" | "float" | "bigint"> = `${V}Matrix`;

/** A matrix reader, with its layout. */
export class MatrixReader<V extends "intMatrix" | "floatMatrix" | "bigintMatrix"> extends Reader<
  V,
  0
> {
  /** @internal */
  constructor(valueType: V, tokens: readonly Token[]) {
    super(valueType, 0, tokens);
  }

  /** `strict`: each row on its own line. */
  strict(): MatrixReader<V> {
    return new MatrixReader(this.valueType, [...this.tokens, text(" strict")]);
  }

  /** `wrapped`: rows across lines. */
  wrapped(): MatrixReader<V> {
    return new MatrixReader(this.valueType, [...this.tokens, text(" wrapped")]);
  }

  /** `layout path`: the packing that a `layouts` field names. */
  layout(path: Operable<"string" | "dyn">): MatrixReader<V> {
    return new MatrixReader(this.valueType, [
      ...this.tokens,
      text(" layout "),
      expr(path.ops, "atom"),
    ]);
  }
}

/** `matrix[rows, columns] cell`. */
export function matrix<V extends "int" | "float" | "bigint">(
  rows: Operand<"int">,
  columns: Operand<"int">,
  cell: Scalar<V>,
): MatrixReader<MatrixOf<V>>;
export function matrix(
  rows: Operand<"int">,
  columns: Operand<"int">,
  cell: Scalar<"int" | "float" | "bigint">,
): MatrixReader<MatrixOf<"int" | "float" | "bigint">> {
  return new MatrixReader(`${cell.valueType}Matrix`, [
    text("matrix["),
    expr(operandOps(rows, "int"), "expr"),
    text(", "),
    expr(operandOps(columns, "int"), "expr"),
    text("] "),
    ...cell.tokens,
  ]);
}

/** A `chars` reader: one element per character of a line. */
export class Chars<V extends "string" | "int"> extends Reader<V, 1> {
  /** @internal */
  constructor(valueType: V, tokens: readonly Token[]) {
    super(valueType, 1, tokens);
  }

  /** `... as indices from b`: each character's position in the alphabet. */
  asIndicesFrom(this: Chars<"string">, base: number | bigint): Chars<"int"> {
    return new Chars("int", [...this.tokens, text(" as indices from "), intToken(base)]);
  }
}

/** `chars`: the characters of a line. */
export function chars(): Chars<"string"> {
  return new Chars("string", [text("chars")]);
}

/** `chars "abc"`: the characters of a line, each one of `alphabet`. */
export function charsOf(alphabet: string): Chars<"string"> {
  return new Chars("string", [text(`chars ${quoted(alphabet)}`)]);
}

/** A reader defined with `type Name = reader`, used by its name. */
export class NamedReader<V extends HandleValue, A extends HandleDepth> extends Reader<V, A> {
  /** The named reader where a scalar is expected, as in a capture. */
  scalar(this: NamedReader<V, 0>): Scalar<V> {
    return new Scalar(this.valueType, this.tokens);
  }
}

/** `ty(named)`: a named reader, read in place. */
export function ty<V extends HandleValue, A extends HandleDepth>(
  named: NamedReader<V, A>,
): NamedReader<V, A> {
  return named;
}

/** What a finished reader gives: a named field, nothing for `_`, or the field an inline reader writes. */
export type Target = "named" | "discard" | "inline";

/** What a reader of target `K` gives for a field of value type `V`, depth `D` and presence `P`. */
export type Out<
  K extends Target,
  V extends HandleValue,
  D extends HandleDepth,
  P extends Presence,
> = K extends "discard" ? undefined : Field<V, D, P>;

/** @internal A target and what it names. */
export type TargetOf =
  | { readonly kind: "named"; readonly name: string }
  | { readonly kind: "discard" }
  | { readonly kind: "inline"; readonly inline: Inline };

/** @internal A field written inside another reader: an `if` arm, an `after` arm or a type. */
export interface Inline {
  readonly path: readonly string[];
  readonly origin: Origin;
  readonly record: number;
}

/**
 * @internal Defines the named field `name` in the record of `home`, and the
 * record it opens: the field as an inline target, that record and the
 * definition.
 */
export function defineField(
  state: State,
  home: number,
  name: string,
  opens: boolean,
  site: CallSite | null,
): [Inline, number | null, number] {
  const definition = state.define(home, name, "field", site);
  const parent = state.recordOf(home);
  const own = opens ? state.record(parent, name) : null;
  state.definition(definition).own = own;
  return [
    { path: state.path(parent, name), origin: state.origin(definition), record: own ?? parent },
    own,
    definition,
  ];
}

interface Shape<V extends HandleValue, D extends HandleDepth, P extends Presence> {
  readonly valueType: V;
  readonly depth: D;
  readonly presence: P;
}

/** @internal Finishes `target` with a field of `shape`: its output and the record it opens. */
function finishTarget<V extends HandleValue, D extends HandleDepth, P extends Presence>(
  target: TargetOf,
  state: State,
  home: number,
  opens: boolean,
  site: CallSite | null,
  shape: Shape<V, D, P>,
): [Field<V, D, P> | undefined, number | null] {
  switch (target.kind) {
    case "named": {
      const [inline, own] = defineField(state, home, target.name, opens, site);
      const parent = state.recordOf(home);
      return [state.returnedField(parent, inline.path, inline.origin, site, shape), own];
    }
    case "discard":
      return [undefined, opens ? state.record(state.recordOf(home), "_") : null];
    case "inline":
      break;
  }
  const { inline } = target;
  const field = state.returnedField(inline.record, inline.path, inline.origin, site, shape);
  return [field, opens ? inline.record : null];
}

/** The inline target of `target`, for the arms of an `if`. */
function inlineOf(target: TargetOf, state: State, home: number, site: CallSite | null): Inline {
  switch (target.kind) {
    case "named":
      return defineField(state, home, target.name, true, site)[0];
    case "discard":
      return {
        path: [],
        origin: { kind: "declared", path: [] },
        record: state.record(state.recordOf(home), "_"),
      };
    case "inline":
      break;
  }
  return target.inline;
}

/** @internal Where a reader is written. */
export interface ReadContext {
  readonly state: State;
  /** The scope that names handles in this statement. */
  readonly scope: number;
  /** The scope that receives the field. */
  readonly home: number;
  readonly reader: number;
  readonly site: CallSite | null;
  readonly target: TargetOf;
}

/**
 * A field statement being written, left to right: `name:`, then prefixes
 * such as `[n]` and `line`, then the reader that finishes it. `D` and `P`
 * are the depth and presence of the field so far, and `K` says what the
 * finished reader gives.
 */
export class Read<D extends HandleDepth, P extends Presence, K extends Target> {
  readonly #context: ReadContext;
  readonly #depth: D;
  readonly #presence: P;
  #used = false;

  /** @internal */
  constructor(context: ReadContext, depth: D, presence: P) {
    this.#context = context;
    this.#depth = depth;
    this.#presence = presence;
  }

  /** Marks this reader as continued, and records a problem when it already was. */
  #take(): ReadContext {
    if (this.#used) {
      this.#context.state.issue(
        "scope",
        "this reader was already continued; go on from the reader its last call returned",
        this.#context.site,
      );
    }
    this.#used = true;
    return this.#context;
  }

  #push(tokens: readonly Token[]): void {
    const { state, scope, site } = this.#context;
    state.tokens.push(...state.resolveTokens(scope, tokens, site));
  }

  #prefix(tokens: readonly Token[]): Read<Next<D>, P, K> {
    const context = this.#take();
    this.#push(tokens);
    return new Read(context, nextOf(this.#depth), this.#presence);
  }

  /** `[n] reader`: exactly `n` elements. */
  each(count: Operand<"int">): Read<Next<D>, P, K> {
    return this.#prefix([text("["), expr(operandOps(count, "int"), "expr"), text("] ")]);
  }

  /** `[n as i] reader`: exactly `n` elements, with the index `i` in reach of the element reader. */
  eachAs(count: Operand<"int">): [Read<Next<D>, P, K>, Index] {
    const context = this.#take();
    this.#push([text("["), expr(operandOps(count, "int"), "expr"), text(" as ")]);
    const { state } = context;
    const scope = state.scope(context.scope, state.recordOf(context.scope));
    const definition = state.define(scope, null, "index", context.site);
    const origin = state.origin(definition);
    const inner = { ...context, scope };
    state.tokens.push(
      ...state.resolveTokens(
        scope,
        [expr([{ op: "ref", origin }], "atom"), text("] ")],
        context.site,
      ),
    );
    return [
      new Read(inner, nextOf(this.#depth), this.#presence),
      new Index("int", [{ op: "ref", origin }]),
    ];
  }

  /** `[range] reader`: as many elements as the range allows. */
  count(interval: Range<"int">): Read<Next<D>, P, K> {
    return this.#prefix([text("["), ...interval.tokens, text("] ")]);
  }

  /** `[] reader`: elements until the reader no longer applies. */
  open(): Read<Next<D>, P, K> {
    return this.#prefix([text("[] ")]);
  }

  /** `[until blank] reader`. */
  untilBlank(): Read<Next<D>, P, K> {
    return this.#prefix([text("[until blank] ")]);
  }

  /** `[until blank or eof] reader`. */
  untilBlankOrEof(): Read<Next<D>, P, K> {
    return this.#prefix([text("[until blank or eof] ")]);
  }

  /** `[until "END"] scalar`: scalars up to a sentinel token. */
  until(sentinel: string): Read<Next<D>, P, K> {
    return this.#prefix([text(`[until ${quoted(sentinel)}] `)]);
  }

  /** `[until -1] scalar`: scalars up to a sentinel int, a safe integer or a `bigint`. */
  untilNumber(sentinel: number | bigint): Read<Next<D>, P, K> {
    return this.#prefix([text("[until "), intToken(sentinel), text("] ")]);
  }

  /** `[until 0n] scalar`: scalars up to a bigint sentinel, given by its digits. */
  untilBigint(sentinel: string | bigint): Read<Next<D>, P, K> {
    const digits = expr([{ op: "bigint", digits: String(sentinel) }], "expr");
    return this.#prefix([text("[until "), digits, text("] ")]);
  }

  /** `line reader`: the reader reads one whole line. */
  line(): Read<D, P, K> {
    const context = this.#take();
    this.#push([text("line ")]);
    return new Read(context, this.#depth, this.#presence);
  }

  #finish<V extends HandleValue, E extends HandleDepth>(
    valueType: V,
    depth: E,
    opens: boolean,
  ): [Out<K, V, E, P>, number | null, ReadContext] {
    const context = this.#take();
    const { state, home, site, target } = context;
    state.finishReader(context.reader);
    const [out, record] = finishTarget(target, state, home, opens, site, {
      valueType,
      depth,
      presence: this.#presence,
    });
    return [outOf<K, V, E, P>(out), record, context];
  }

  /**
   * Finishes with a reader written without a callback: a scalar, a
   * matrix, `raw`, `chars` or a named reader.
   */
  read<V extends HandleValue, A extends HandleDepth>(
    reader: Reader<V, A>,
  ): Out<K, V, Raise<D, A>, P> {
    if (!(reader instanceof Reader)) {
      throw new TypeError("read takes a reader, such as int() or matrix(n, n, int())");
    }
    this.#push(reader.tokens);
    return this.#finish(reader.valueType, raiseOf(this.#depth, reader.arrays), false)[0];
  }

  #scoped<R, E extends HandleDepth>(
    open: readonly Token[],
    slot: boolean,
    depth: E,
    body: (scope: Scope<E, P>) => R,
    block: boolean,
  ): [Out<K, "record", E, P>, R] {
    this.#push(open);
    const { state } = this.#context;
    let pattern: number | null = null;
    if (slot) {
      pattern = state.slot();
      state.tokens.push({ token: "slot", slot: pattern });
    }
    const [out, record, context] = this.#finish("record", depth, true);
    const result = Scope.enter(
      state,
      context.scope,
      record ?? 0,
      { pattern, site: context.site },
      depth,
      this.#presence,
      (scope: Scope<E, P>) => {
        if (block) {
          state.tokens.push(OPEN);
        }
        const value = body(scope);
        if (block) {
          state.tokens.push(CLOSE);
        }
        return value;
      },
    );
    return [out, result];
  }

  /** `{ ... }`: a block of statements, one record. */
  block<R>(body: (scope: Scope<D, P>) => R): [Out<K, "record", D, P>, R] {
    return this.#scoped([], false, this.#depth, body, true);
  }

  /**
   * `line "pattern"`: one line matched against a pattern, whose captures
   * are the fields of the record. Give the pattern with `pattern` in `body`.
   */
  pattern<R>(body: (scope: Scope<D, P>) => R): [Out<K, "record", D, P>, R] {
    return this.#scoped([text("line ")], true, this.#depth, body, false);
  }

  /** `keyed n by NAME from b line { ... }`: `n` rows, placed by the key field `by` counting from `base`. */
  keyed<R>(
    count: Operand<"int">,
    by: string,
    base: number | bigint,
    body: (scope: Scope<Next<D>, P>) => R,
  ): [Out<K, "record", Next<D>, P>, R] {
    const { state, site } = this.#context;
    const open = [
      text("keyed "),
      expr(operandOps(count, "int"), "atom"),
      text(` by ${checkedName(state, by, site)} from `),
      intToken(base),
      text(" line"),
    ];
    return this.#scoped(open, false, nextOf(this.#depth), body, true);
  }

  /** `choice { ... }`: the first branch that matches. Its fields belong to the branch, so they are `maybe`. */
  choice<R>(body: (choice: Choice<D>) => R): [Out<K, "record", D, P>, R] {
    this.#push([text("choice")]);
    const [out, record, context] = this.#finish("record", this.#depth, true);
    return [out, Choice.enter(context.state, context.scope, record ?? 0, this.#depth, body)];
  }

  /** `if cond then A else B`: each arm finishes the same field, and returns its handle as that arm reads it. */
  if<A, B>(
    condition: Operand<"bool">,
    then: (read: Read<D, P, "inline">) => A,
    otherwise: (read: Read<D, P, "inline">) => B,
  ): [A, B] {
    this.#push([text("if "), expr(operandOps(condition, "bool"), "expr"), text(" then ")]);
    const context = this.#take();
    const { state, scope, site } = context;
    state.finishReader(context.reader);
    const inline = inlineOf(context.target, state, context.home, site);
    const branch = (): Read<D, P, "inline"> =>
      new Read(
        {
          state,
          scope,
          home: scope,
          reader: state.beginReader(site, scope),
          site,
          target: { kind: "inline", inline },
        },
        this.#depth,
        this.#presence,
      );
    const a = then(branch());
    state.tokens.push(text(" else "));
    const b = otherwise(branch());
    return [a, b];
  }
}

/** @internal Begins a field statement in `scope`. */
export function beginRead<D extends HandleDepth, P extends Presence, K extends Target>(
  state: State,
  scope: number,
  target: TargetOf,
  site: CallSite | null,
  head: string,
  depth: D,
  presence: P,
): Read<D, P, K> {
  state.checkOpen(scope, site);
  const reader = state.beginReader(site, scope);
  state.tokens.push({ token: "statement", site }, text(head));
  return new Read({ state, scope, home: scope, reader, site, target }, depth, presence);
}

/** @internal The depth after one more array, typed. */
export function nextOf<D extends HandleDepth>(depth: D): Next<D>;
export function nextOf(depth: HandleDepth): HandleDepth {
  return raise(depth, 1);
}

/** @internal Depth `depth` with `arrays` more arrays, typed. */
export function raiseOf<D extends HandleDepth, A extends HandleDepth>(
  depth: D,
  arrays: A,
): Raise<D, A>;
export function raiseOf(depth: HandleDepth, arrays: HandleDepth): HandleDepth {
  return raise(depth, arrays);
}

function outOf<K extends Target, V extends HandleValue, D extends HandleDepth, P extends Presence>(
  out: Field<V, D, P> | undefined,
): Out<K, V, D, P>;
function outOf(out: Field<HandleValue, HandleDepth, Presence> | undefined): unknown {
  return out;
}
