// Blocks and their statements, sections, choices and the builder itself.
import type { CallSite } from "../call-sites.js";
import { IrisError } from "../errors.js";
import {
  handleMismatch,
  type HandleDepth,
  type HandleMismatch,
  type HandleValue,
  type Presence,
} from "../handle.js";
import type { Library } from "../library.js";
import { Spec } from "../spec.js";
import { BuildError, type Issue } from "./error.js";
import {
  exprOf,
  operandOps,
  type ExprOf,
  type ExprType,
  type Op,
  type Operable,
  type Operand,
} from "./expr.js";
import { Field, Local, Param } from "./field.js";
import { Pattern } from "./pattern.js";
import { render } from "./print.js";
import {
  beginRead,
  defineField,
  NamedReader,
  nextOf,
  raiseOf,
  Read,
  Reader,
  type Inline,
  type Next,
  type Raise,
  type Scalar,
  type Target,
  type TargetOf,
} from "./reader.js";
import { caller } from "./site.js";
import { CLOSE, expr, OPEN, State, text, type Token } from "./state.js";
import { nameProblem, quoted } from "./text.js";

/** @internal What a block was opened for. */
export interface Context {
  /** The slot of the pattern the block's statements must supply. */
  readonly pattern: number | null;
  readonly site: CallSite | null;
  /** The tag, when the block is a choice arm. */
  readonly tag?: string;
}

/** @internal `name`, with a `printable` issue at `site` unless it is a name. */
export function checkedName(state: State, name: string, site: CallSite | null): string {
  const problem = nameProblem(name);
  if (problem !== null) {
    state.issue("printable", problem, site);
  }
  return name;
}

/** The depth and presence of a field computed with `compute`, when they differ from its block's. */
export interface ComputedShape<E extends HandleDepth, Q extends Presence> {
  readonly depth: E;
  readonly presence: Q;
}

/** Options of `sections`. */
export interface SectionsOptions {
  /** `skip other`: skip sections whose label no arm has. */
  readonly skipOther?: boolean;
}

/** Where `sections` stop: `eof()` or `until(pattern)`. */
export class Until {
  /** @internal `null` for the end of the input. */
  readonly pattern: Pattern | null;

  /** @internal */
  constructor(pattern: Pattern | null) {
    this.pattern = pattern;
  }
}

/** `until eof`. */
export function eof(): Until {
  return new Until(null);
}

/** `until "pattern"`: a line matching a pattern, whose captures become fields after the arms. */
export function until(pattern: Pattern | string): Until {
  return new Until(typeof pattern === "string" ? new Pattern().text(pattern) : pattern);
}

/**
 * An open block: its statements become fields of one record. `D` counts
 * the arrays between the root and that record, and `P` says whether the
 * record can be absent.
 */
export class Scope<D extends HandleDepth, P extends Presence> {
  /** @internal */
  readonly state: State;
  /** @internal */
  readonly id: number;
  /** @internal */
  readonly context: Context;
  /** @internal */
  readonly depth: D;
  /** @internal */
  readonly presence: P;

  /** @internal */
  constructor(state: State, id: number, context: Context, depth: D, presence: P) {
    this.state = state;
    this.id = id;
    this.context = context;
    this.depth = depth;
    this.presence = presence;
  }

  /** @internal Runs `body` in a new block of `record`, inside the scope `parent`. */
  static enter<R, D extends HandleDepth, P extends Presence>(
    state: State,
    parent: number,
    record: number,
    context: Context,
    depth: D,
    presence: P,
    body: (scope: Scope<D, P>) => R,
  ): R {
    const id = state.scope(parent, record, context.tag);
    return Scope.run(new Scope(state, id, context, depth, presence), body);
  }

  /** @internal Runs `body` with `scope` as the innermost open block. */
  static run<R, S extends Scope<HandleDepth, Presence>>(scope: S, body: (scope: S) => R): R {
    const { state, context } = scope;
    state.open.push(scope.id);
    try {
      return body(scope);
    } finally {
      state.open.pop();
      if (context.pattern !== null && state.slots[context.pattern] === null) {
        state.issue(
          "scope",
          "this pattern reader needs its pattern; give it with `pattern`",
          context.site,
        );
      }
    }
  }

  /** @internal Begins a statement: checks the block and pushes its first tokens. */
  statement(site: CallSite | null, tokens: readonly Token[]): void {
    this.state.checkOpen(this.id, site);
    this.state.tokens.push({ token: "statement", site });
    this.state.tokens.push(...this.state.resolveTokens(this.id, tokens, site));
  }

  #shape<V extends HandleValue>(valueType: V): { valueType: V; depth: D; presence: P } {
    return { valueType, depth: this.depth, presence: this.presence };
  }

  /** `name: reader`: a field, finished by its reader. */
  field(name: string): Read<D, P, "named"> {
    const site = caller();
    const checked = checkedName(this.state, name, site);
    return beginRead(
      this.state,
      this.id,
      { kind: "named", name: checked },
      site,
      `${checked}: `,
      this.depth,
      this.presence,
    );
  }

  /** `_: reader`: a read whose value is not kept. */
  discard(): Read<D, P, "discard"> {
    const site = caller();
    return beginRead(
      this.state,
      this.id,
      { kind: "discard" },
      site,
      "_: ",
      this.depth,
      this.presence,
    );
  }

  /**
   * `name = expr`: a computed field. Its handle has the depth and presence
   * of the block unless `shape` gives others, as `{ depth: 1, presence:
   * "required" }` for a copy of the projection `xs.x`, or `presence:
   * "maybe"` for a value that can be absent. `build()` checks them
   * against the reader spec's schema.
   */
  compute<T extends ExprType>(name: string, value: Operable<T>): Field<T, D, P>;
  compute<T extends ExprType, E extends HandleDepth, Q extends Presence>(
    name: string,
    value: Operable<T>,
    shape: ComputedShape<E, Q>,
  ): Field<T, E, Q>;
  compute(
    name: string,
    value: Operable<ExprType>,
    shape?: ComputedShape<HandleDepth, Presence>,
  ): Field<ExprType, HandleDepth, Presence> {
    const site = caller();
    const checked = checkedName(this.state, name, site);
    this.statement(site, [text(`${checked} = `), expr(value.ops, "expr")]);
    const definition = this.state.define(this.id, checked, "field", site);
    const record = this.state.recordOf(this.id);
    return this.state.returnedField(
      record,
      this.state.path(record, checked),
      this.state.origin(definition),
      site,
      {
        valueType: value.exprType,
        depth: shape === undefined ? this.depth : shape.depth,
        presence: shape === undefined ? this.presence : shape.presence,
      },
    );
  }

  /** `let name = expr`: a value for later expressions, absent from the result. */
  let<T extends ExprType>(name: string, value: Operable<T>): Local<T> {
    const site = caller();
    const checked = checkedName(this.state, name, site);
    this.statement(site, [text(`let ${checked} = `), expr(value.ops, "expr")]);
    const definition = this.state.define(this.id, checked, "local", site);
    return new Local(value.exprType, [{ op: "ref", origin: this.state.origin(definition) }]);
  }

  /**
   * `type Name = reader`: a reader used by its name later. `body` finishes
   * the reader and returns its handle, whose value type and depth the
   * named reader keeps.
   */
  defineType<V extends HandleValue, A extends HandleDepth>(
    name: string,
    body: (read: Read<0, "required", "inline">) => Field<V, A, Presence>,
  ): NamedReader<V, A> {
    const site = caller();
    const { state } = this;
    const checked = checkedName(state, name, site);
    state.checkOpen(this.id, site);
    state.tokens.push({ token: "statement", site }, text(`type ${checked} = `));
    const record = state.detachedRecord(state.recordOf(this.id));
    const reader = state.beginReader(site, this.id);
    const inline: Inline = { path: [], origin: { kind: "declared", path: [] }, record };
    const field = body(
      new Read(
        { state, scope: this.id, home: this.id, reader, site, target: { kind: "inline", inline } },
        0,
        "required",
      ),
    );
    if (!(field instanceof Field)) {
      throw new TypeError("the body of defineType returns the handle its reader gives");
    }
    state.define(this.id, checked, "type", site);
    return new NamedReader(field.valueType, field.depth, [text(checked)]);
  }

  /** `check cond "message"`: fails the read with `message` unless `cond` holds. */
  check(condition: Operand<"bool">, message: string): void {
    this.statement(caller(), [
      text("check "),
      expr(operandOps(condition, "bool"), "expr"),
      text(` ${quoted(message)}`),
    ]);
  }

  /** `check cond at path "message"`: as `check`, reported at the field `at`. */
  checkAt(condition: Operand<"bool">, at: Operable<ExprType>, message: string): void {
    this.statement(caller(), [
      text("check "),
      expr(operandOps(condition, "bool"), "expr"),
      text(" at "),
      expr(at.ops, "atom"),
      text(` ${quoted(message)}`),
    ]);
  }

  /** `expect "text"`: the next token is `text`. */
  expect(token: string): void {
    this.statement(caller(), [text(`expect ${quoted(token)}`)]);
  }

  /** `skip blank lines`. */
  skipBlankLines(): void {
    this.statement(caller(), [text("skip blank lines")]);
  }

  /** `line "pattern"`: one line, whose captures become fields of this record. */
  line(pattern: Pattern): void {
    const site = caller();
    this.statement(site, [text("line ")]);
    this.state.tokens.push(...pattern.tokens(this.state, this.id, site));
  }

  /** `line { ... }`: one line read by a block, whose fields join this record. */
  lineBlock<R>(body: (scope: Scope<D, P>) => R): R {
    const site = caller();
    const { state } = this;
    this.statement(site, [text("line "), OPEN]);
    const id = state.scope(this.id, state.recordOf(this.id));
    const first = state.definitions.length;
    const result = Scope.run(
      new Scope(state, id, { pattern: null, site }, this.depth, this.presence),
      body,
    );
    for (let definition = first; definition < state.definitions.length; definition++) {
      const found = state.definition(definition);
      if (found.scope === id && found.kind === "field") {
        state.export(this.id, definition);
      }
    }
    state.tokens.push(CLOSE);
    return result;
  }

  /** `line of "*"`: a line of copies of one text. */
  lineOf(token: string): void {
    this.statement(caller(), [text(`line of ${quoted(token)}`)]);
  }

  /** A capture for a pattern of this block: a field of its record that the pattern reads with `scalar`. */
  capture<V extends HandleValue>(name: string, scalar: Scalar<V>): Field<V, D, P> {
    const site = caller();
    const { state } = this;
    const checked = checkedName(state, name, site);
    const tokens = state.resolveTokens(this.id, scalar.tokens, site);
    const definition = state.define(this.id, checked, "field", site);
    state.captures.push({ definition, scalar: tokens, bound: false });
    const record = state.recordOf(this.id);
    return state.returnedField(
      record,
      state.path(record, checked),
      state.origin(definition),
      site,
      this.#shape(scalar.valueType),
    );
  }

  /** The pattern of a pattern reader or a choice branch. */
  pattern(pattern: Pattern): void {
    const site = caller();
    const slot = this.context.pattern;
    if (slot === null) {
      this.state.issue(
        "scope",
        "this block takes no pattern; use `line` for a line statement",
        site,
      );
      return;
    }
    this.state.fill(slot, pattern.tokens(this.state, this.id, site), site);
  }

  /**
   * The same field, asserted to be present whenever a read succeeds.
   * `build()` checks the assertion against the reader spec's schema.
   */
  required<V extends HandleValue, E extends HandleDepth>(
    field: Field<V, E, "maybe">,
  ): Field<V, E, "required"> {
    const site = caller();
    const { origin } = field;
    const record =
      origin.kind === "definition" && origin.builder === this.state.id
        ? this.state.definition(origin.definition).record
        : 0;
    return this.state.returnedField(record, field.path, origin, site, {
      valueType: field.valueType,
      depth: field.depth,
      presence: "required",
    });
  }

  /** `sections until ...`: sections in any order, each starting at one of its arm's labels. */
  sections<R>(end: Until, body: (arms: Arms<D, P>) => R): R;
  sections<R>(end: Until, options: SectionsOptions, body: (arms: Arms<D, P>) => R): R;
  sections<R>(
    end: Until,
    options: SectionsOptions | ((arms: Arms<D, P>) => R),
    body?: (arms: Arms<D, P>) => R,
  ): R {
    const site = caller();
    const run = typeof options === "function" ? options : body;
    if (run === undefined) {
      throw new TypeError("sections takes a function that writes the arms");
    }
    const skipOther = typeof options === "function" ? false : options.skipOther === true;
    const { state } = this;
    this.statement(site, [text("sections until ")]);
    state.tokens.push(
      ...(end.pattern === null ? [text("eof")] : end.pattern.tokens(state, this.id, site)),
    );
    if (skipOther) {
      state.tokens.push(text(" skip other"));
    }
    state.tokens.push(OPEN);
    const id = state.scope(this.id, state.recordOf(this.id));
    state.open.push(id);
    try {
      return run(new Arms(state, id, this.id, this.depth, this.presence));
    } finally {
      state.open.pop();
      state.tokens.push(CLOSE);
    }
  }
}

/** The arms of a `sections` statement. */
export class Arms<D extends HandleDepth, P extends Presence> {
  /** @internal */
  readonly state: State;
  /** @internal */
  readonly id: number;
  readonly #parent: number;
  readonly #depth: D;
  readonly #presence: P;

  /** @internal */
  constructor(state: State, id: number, parent: number, depth: D, presence: P) {
    this.state = state;
    this.id = id;
    this.#parent = parent;
    this.#depth = depth;
    this.#presence = presence;
  }

  /** `name: "LABEL" | "ALIAS" ...`: an arm, finished by its reader. */
  arm(name: string, labels: readonly string[]): Arm<D, P> {
    const site = caller();
    return this.#labeled(checkedName(this.state, name, site), labels, site);
  }

  /** `_: "LABEL" | "ALIAS" ...`: an arm whose value is not kept, finished by its reader. */
  discard(labels: readonly string[]): DiscardArm<D, P> {
    return new DiscardArm(this.#labeled("_", labels, caller()));
  }

  #labeled(name: string, labels: readonly string[], site: CallSite | null): Arm<D, P> {
    const spelled = labels.map((label) => quoted(label)).join(" | ");
    return new Arm(this, name, spelled, [], site, this.#depth, this.#presence);
  }

  /** @internal Begins an arm's statement. */
  begin(site: CallSite | null, tokens: readonly Token[]): void {
    this.state.checkOpen(this.id, site);
    this.state.tokens.push({ token: "statement", site });
    this.state.tokens.push(...this.state.resolveTokens(this.id, tokens, site));
  }

  /** @internal The reader of an arm, which `target` receives. */
  reader<K extends Target, E extends HandleDepth, Q extends Presence>(
    target: TargetOf & { readonly kind: K },
    site: CallSite | null,
    depth: E,
    presence: Q,
  ): Read<E, Q, K> {
    const reader = this.state.beginReader(site, this.id);
    return new Read(
      { state: this.state, scope: this.id, home: this.id, reader, site, target },
      depth,
      presence,
    );
  }

  /** @internal Defines the field of an arm, visible after the sections, and the record it opens. */
  defineField(name: string, opens: boolean, site: CallSite | null): [Inline, number | null] {
    const [inline, own, definition] = defineField(this.state, this.id, name, opens, site);
    this.state.export(this.#parent, definition);
    return [inline, own];
  }

  /** @internal The handle of an arm's field. */
  field<V extends HandleValue, E extends HandleDepth, Q extends Presence>(
    name: string,
    opens: boolean,
    site: CallSite | null,
    shape: { readonly valueType: V; readonly depth: E; readonly presence: Q },
  ): [Field<V, E, Q>, number | null] {
    const [inline, own] = this.defineField(name, opens, site);
    const parent = this.state.recordOf(this.id);
    return [this.state.returnedField(parent, inline.path, inline.origin, site, shape), own];
  }
}

/**
 * One arm being written. `E` and `Q` are the depth and presence of its
 * field so far.
 */
export class Arm<E extends HandleDepth, Q extends Presence> {
  readonly #arms: Arms<HandleDepth, Presence>;
  readonly #name: string;
  readonly #labels: string;
  readonly #modifier: readonly Token[];
  readonly #site: CallSite | null;
  readonly #depth: E;
  readonly #presence: Q;

  /** @internal */
  constructor(
    arms: Arms<HandleDepth, Presence>,
    name: string,
    labels: string,
    modifier: readonly Token[],
    site: CallSite | null,
    depth: E,
    presence: Q,
  ) {
    this.#arms = arms;
    this.#name = name;
    this.#labels = labels;
    this.#modifier = modifier;
    this.#site = site;
    this.#depth = depth;
    this.#presence = presence;
  }

  #modify<F extends HandleDepth, R extends Presence>(
    tokens: readonly Token[],
    depth: F,
    presence: R,
  ): Arm<F, R> {
    return new Arm(
      this.#arms,
      this.#name,
      this.#labels,
      [...this.#modifier, ...tokens],
      this.#site,
      depth,
      presence,
    );
  }

  /** `optional`: the section may be missing. */
  optional(): Arm<E, "maybe"> {
    return this.#modify([text("optional ")], this.#depth, "maybe");
  }

  /** `many`: any number of these sections, in order. */
  many(): Arm<Next<E>, Q> {
    return this.#modify([text("many ")], nextOf(this.#depth), this.#presence);
  }

  /** `required when cond`: the section must be present when `cond` holds, and may be missing otherwise. */
  requiredWhen(condition: Operand<"bool">): Arm<E, "maybe"> {
    return this.#modify(
      [text("required when "), expr(operandOps(condition, "bool"), "expr"), text(" ")],
      this.#depth,
      "maybe",
    );
  }

  /** @internal The modifiers and the head of the arm. */
  head(after: boolean): Token[] {
    return [...this.#modifier, text(`${this.#name}: ${after ? "after " : ""}${this.#labels} `)];
  }

  /** @internal */
  get arms(): Arms<HandleDepth, Presence> {
    return this.#arms;
  }

  /** @internal */
  get site(): CallSite | null {
    return this.#site;
  }

  /** @internal */
  get modifier(): readonly Token[] {
    return this.#modifier;
  }

  /** @internal */
  get armName(): string {
    return this.#name;
  }

  /** @internal */
  get depth(): E {
    return this.#depth;
  }

  /** @internal */
  get presence(): Q {
    return this.#presence;
  }

  /** `name: "LABEL" reader`, with a reader written without a callback. */
  read<V extends HandleValue, A extends HandleDepth>(
    reader: Reader<V, A>,
  ): Field<V, Raise<E, A>, Q> {
    this.#arms.begin(this.#site, [...this.head(false), ...reader.tokens]);
    return this.#arms.field(this.#name, false, this.#site, {
      valueType: reader.valueType,
      depth: raiseOf(this.#depth, reader.arrays),
      presence: this.#presence,
    })[0];
  }

  /**
   * `name: "LABEL" scalar default value`: the value when the section is
   * missing. The default makes the field as present as the block of the
   * sections, so inside a choice arm it is `"maybe"`.
   */
  readOr<V extends HandleValue>(scalar: Scalar<V>, fallback: Operand<ExprOf<V>>): Field<V, E, Q> {
    this.#arms.begin(this.#site, [
      ...this.head(false),
      ...scalar.tokens,
      text(" default "),
      expr(operandOps(fallback, exprOf(scalar.valueType)), "atom"),
    ]);
    return this.#arms.field(this.#name, false, this.#site, {
      valueType: scalar.valueType,
      depth: this.#depth,
      presence: this.#presence,
    })[0];
  }

  /** `name: "LABEL" { ... }`. */
  block<R>(body: (scope: Scope<E, Q>) => R): [Field<"record", E, Q>, R] {
    const arms = this.#arms;
    arms.begin(this.#site, [...this.head(false), OPEN]);
    const [field, record] = arms.field(this.#name, true, this.#site, {
      valueType: "record",
      depth: this.#depth,
      presence: this.#presence,
    });
    const result = Scope.enter(
      arms.state,
      arms.id,
      record ?? 0,
      { pattern: null, site: this.#site },
      this.#depth,
      this.#presence,
      body,
    );
    arms.state.tokens.push(CLOSE);
    return [field, result];
  }

  /**
   * `name: "LABEL" reader`, with a reader that takes a callback or a
   * prefix, such as `[n] int`, a `choice` or an `if`. It reads the rest of
   * the label's line. `body` finishes the reader it is given.
   */
  inline<X>(body: (read: Read<E, Q, "inline">) => X): X {
    return this.reader(this.head(false), this.#presence, body);
  }

  /**
   * `name: after "LABEL" reader`: the section's reader starts after its
   * label line. `body` finishes the reader it is given.
   */
  after<X>(body: (read: Read<E, Q, "inline">) => X): X {
    return this.reader(this.head(true), this.#presence, body);
  }

  /** @internal The reader of the arm's field after `tokens`, finished by `body`. */
  reader<R extends Presence, X>(
    tokens: readonly Token[],
    presence: R,
    body: (read: Read<E, R, "inline">) => X,
  ): X {
    const arms = this.#arms;
    arms.begin(this.#site, tokens);
    const [inline] = arms.defineField(this.#name, true, this.#site);
    return body(arms.reader({ kind: "inline", inline }, this.#site, this.#depth, presence));
  }

  /**
   * `name: "LABEL" keyed lo..hi of ...`: sections keyed by a number in the
   * label's line, one element per key.
   */
  keyed(low: Operand<"int">, high: Operand<"int">): KeyedArm<Next<E>, Q> {
    return new KeyedArm(this.keyedBy(low, high, this.#presence));
  }

  /** @internal The arm of one key's element: the text before it is all modifier. */
  keyedBy<R extends Presence>(
    low: Operand<"int">,
    high: Operand<"int">,
    presence: R,
  ): Arm<Next<E>, R> {
    return new Arm(
      this.#arms,
      this.#name,
      "",
      [
        ...this.head(false),
        text("keyed "),
        expr(operandOps(low, "int"), "sum"),
        text(".."),
        expr(operandOps(high, "int"), "sum"),
        text(" of "),
      ],
      this.#site,
      nextOf(this.#depth),
      presence,
    );
  }
}

/**
 * An arm whose value is not kept, `_: "LABEL" reader`, being written. It
 * defines no field, so its readers return no handle.
 */
export class DiscardArm<E extends HandleDepth, Q extends Presence> {
  readonly #arm: Arm<E, Q>;

  /** @internal */
  constructor(arm: Arm<E, Q>) {
    this.#arm = arm;
  }

  /** `optional`: the section may be missing. */
  optional(): DiscardArm<E, "maybe"> {
    return new DiscardArm(this.#arm.optional());
  }

  /** `many`: any number of these sections, in order. */
  many(): DiscardArm<Next<E>, Q> {
    return new DiscardArm(this.#arm.many());
  }

  /** `required when cond`. */
  requiredWhen(condition: Operand<"bool">): DiscardArm<E, "maybe"> {
    return new DiscardArm(this.#arm.requiredWhen(condition));
  }

  /** `_: "LABEL" reader`. */
  read(reader: Reader<HandleValue, HandleDepth>): void {
    discardRead(this.#arm, this.#arm.head(false), reader);
  }

  /** `_: "LABEL" scalar default value`. */
  readOr<V extends HandleValue>(scalar: Scalar<V>, fallback: Operand<ExprOf<V>>): void {
    discardReadOr(this.#arm, this.#arm.head(false), scalar, fallback);
  }

  /** `_: "LABEL" { ... }`. */
  block<R>(body: (scope: Scope<E, Q>) => R): R {
    return discardBlock(this.#arm, this.#arm.head(false), body);
  }

  /** `_: "LABEL" reader`, with a reader that takes a callback or a prefix. */
  inline<X>(body: (read: Read<E, Q, "discard">) => X): X {
    return discardReader(this.#arm, this.#arm.head(false), body);
  }

  /** `_: after "LABEL" reader`. */
  after<X>(body: (read: Read<E, Q, "discard">) => X): X {
    return discardReader(this.#arm, this.#arm.head(true), body);
  }

  /** `_: "LABEL" keyed lo..hi of ...`. */
  keyed(low: Operand<"int">, high: Operand<"int">): KeyedDiscardArm<Next<E>> {
    return new KeyedDiscardArm(this.#arm.keyedBy(low, high, "maybe"));
  }
}

/**
 * A keyed arm whose value is not kept, `_: "LABEL" keyed lo..hi of ...`,
 * being written. Its readers return no handle.
 */
export class KeyedDiscardArm<E extends HandleDepth> {
  readonly #arm: Arm<E, "maybe">;

  /** @internal */
  constructor(arm: Arm<E, "maybe">) {
    this.#arm = arm;
  }

  /** `... of reader`, with a reader written without a callback. */
  read(reader: Reader<HandleValue, HandleDepth>): void {
    discardRead(this.#arm, this.#arm.modifier, reader);
  }

  /** `... of scalar default value`. */
  readOr<V extends HandleValue>(scalar: Scalar<V>, fallback: Operand<ExprOf<V>>): void {
    discardReadOr(this.#arm, this.#arm.modifier, scalar, fallback);
  }

  /** `... of { ... }`. */
  block<R>(body: (scope: Scope<E, "maybe">) => R): R {
    return discardBlock(this.#arm, this.#arm.modifier, body);
  }

  /** `... of reader`, with a reader that takes a callback or a prefix. */
  inline<X>(body: (read: Read<E, "maybe", "discard">) => X): X {
    return discardReader(this.#arm, this.#arm.modifier, body);
  }
}

function discardRead(
  arm: Arm<HandleDepth, Presence>,
  head: readonly Token[],
  reader: Reader<HandleValue, HandleDepth>,
): void {
  arm.arms.begin(arm.site, [...head, ...reader.tokens]);
}

function discardReadOr<V extends HandleValue>(
  arm: Arm<HandleDepth, Presence>,
  head: readonly Token[],
  scalar: Scalar<V>,
  fallback: Operand<ExprOf<V>>,
): void {
  arm.arms.begin(arm.site, [
    ...head,
    ...scalar.tokens,
    text(" default "),
    expr(operandOps(fallback, exprOf(scalar.valueType)), "atom"),
  ]);
}

function discardReader<E extends HandleDepth, Q extends Presence, X>(
  arm: Arm<E, Q>,
  head: readonly Token[],
  body: (read: Read<E, Q, "discard">) => X,
): X {
  arm.arms.begin(arm.site, head);
  return body(arm.arms.reader({ kind: "discard" }, arm.site, arm.depth, arm.presence));
}

function discardBlock<E extends HandleDepth, Q extends Presence, R>(
  arm: Arm<E, Q>,
  head: readonly Token[],
  body: (scope: Scope<E, Q>) => R,
): R {
  const { arms } = arm;
  arms.begin(arm.site, [...head, OPEN]);
  const record = arms.state.record(arms.state.recordOf(arms.id), "_");
  const result = Scope.enter(
    arms.state,
    arms.id,
    record,
    { pattern: null, site: arm.site },
    arm.depth,
    arm.presence,
    body,
  );
  arms.state.tokens.push(CLOSE);
  return result;
}

/**
 * A keyed arm being written: a slot without a section is absent unless the
 * arm has a default. `Q` is the presence of the block of the sections.
 */
export class KeyedArm<E extends HandleDepth, Q extends Presence> {
  readonly #arm: Arm<E, Q>;

  /** @internal */
  constructor(arm: Arm<E, Q>) {
    this.#arm = arm;
  }

  /** `... of reader`, with a reader written without a callback. */
  read<V extends HandleValue, A extends HandleDepth>(
    reader: Reader<V, A>,
  ): Field<V, Raise<E, A>, "maybe"> {
    const arm = this.#arm;
    arm.arms.begin(arm.site, [...arm.modifier, ...reader.tokens]);
    return arm.arms.field(arm.armName, false, arm.site, {
      valueType: reader.valueType,
      depth: raiseOf(arm.depth, reader.arrays),
      presence: "maybe",
    })[0];
  }

  /** `... of scalar default value`, as present as the block of the sections. */
  readOr<V extends HandleValue>(scalar: Scalar<V>, fallback: Operand<ExprOf<V>>): Field<V, E, Q> {
    const arm = this.#arm;
    arm.arms.begin(arm.site, [
      ...arm.modifier,
      ...scalar.tokens,
      text(" default "),
      expr(operandOps(fallback, exprOf(scalar.valueType)), "atom"),
    ]);
    return arm.arms.field(arm.armName, false, arm.site, {
      valueType: scalar.valueType,
      depth: arm.depth,
      presence: arm.presence,
    })[0];
  }

  /** `... of { ... }`. */
  block<R>(body: (scope: Scope<E, "maybe">) => R): [Field<"record", E, "maybe">, R] {
    const arm = this.#arm;
    const { arms } = arm;
    arms.begin(arm.site, [...arm.modifier, OPEN]);
    const [field, record] = arms.field(arm.armName, true, arm.site, {
      valueType: "record",
      depth: arm.depth,
      presence: "maybe",
    });
    const result = Scope.enter(
      arms.state,
      arms.id,
      record ?? 0,
      { pattern: null, site: arm.site },
      arm.depth,
      "maybe",
      body,
    );
    arms.state.tokens.push(CLOSE);
    return [field, result];
  }

  /**
   * `... of reader`, with a reader that takes a callback or a prefix, such
   * as `[n] int`. `body` finishes the reader it is given.
   */
  inline<X>(body: (read: Read<E, "maybe", "inline">) => X): X {
    return this.#arm.reader(this.#arm.modifier, "maybe", body);
  }
}

/** The branches of a `choice`. */
export class Choice<D extends HandleDepth> {
  readonly #state: State;
  readonly #id: number;
  readonly #record: number;
  readonly #depth: D;

  private constructor(state: State, id: number, record: number, depth: D) {
    this.#state = state;
    this.#id = id;
    this.#record = record;
    this.#depth = depth;
  }

  /** @internal Writes the branches of a choice with `body`. */
  static enter<R, D extends HandleDepth>(
    state: State,
    scope: number,
    record: number,
    depth: D,
    body: (choice: Choice<D>) => R,
  ): R {
    state.tokens.push(OPEN);
    const id = state.scope(scope, record);
    state.open.push(id);
    try {
      return body(new Choice(state, id, record, depth));
    } finally {
      state.open.pop();
      state.tokens.push(CLOSE);
    }
  }

  #branch<R>(
    site: CallSite | null,
    line: boolean | null,
    tag: string,
    body: (scope: Scope<D, "maybe">) => R,
  ): R {
    const state = this.#state;
    const checked = checkedName(state, tag, site);
    state.checkOpen(this.#id, site);
    state.tokens.push({ token: "statement", site });
    let pattern: number | null = null;
    if (line === null) {
      state.tokens.push(text("otherwise"));
    } else {
      if (line) {
        state.tokens.push(text("line "));
      }
      pattern = state.slot();
      state.tokens.push({ token: "slot", slot: pattern });
    }
    state.tokens.push(text(` => ${checked}`), OPEN);
    const result = Scope.enter(
      state,
      this.#id,
      this.#record,
      { pattern, site, tag: checked },
      this.#depth,
      "maybe",
      body,
    );
    state.tokens.push(CLOSE);
    return result;
  }

  /** `"pattern" => tag { ... }`: a branch that matches one token. Give the pattern with `pattern`. */
  token<R>(tag: string, body: (scope: Scope<D, "maybe">) => R): R {
    return this.#branch(caller(), false, tag, body);
  }

  /** `line "pattern" => tag { ... }`: a branch that matches a whole line. */
  line<R>(tag: string, body: (scope: Scope<D, "maybe">) => R): R {
    return this.#branch(caller(), true, tag, body);
  }

  /** `otherwise => tag { ... }`: the branch when no other matches. */
  otherwise<R>(tag: string, body: (scope: Scope<D, "maybe">) => R): R {
    return this.#branch(caller(), null, tag, body);
  }
}

/** The block of `instances`, whose fields belong to each instance. */
export class InstanceBlock extends Scope<0, "required"> {
  readonly #count: number;
  readonly #key: number;

  /** @internal */
  constructor(state: State, id: number, site: CallSite | null, count: number, key: number) {
    super(state, id, { pattern: null, site }, 0, "required");
    this.#count = count;
    this.#key = key;
  }

  /**
   * `instances n { ... }`: exactly `n` instances. A count that is a path whose first name is `key`
   * prints in parentheses, `instances (key)`, since a bare `key` there begins the key clause.
   */
  count(count: Operand<"int">): void {
    const site = caller();
    const ops = this.state.resolve(this.id, operandOps(count, "int"), site);
    this.state.fill(this.#count, [text(" "), expr(ops, "count")], site);
  }

  /** `instances key path { ... }`: instances selected by the field that the path `key` names. */
  key(key: Operable<ExprType>): void {
    const site = caller();
    const ops = this.state.resolve(this.id, key.ops, site);
    this.state.fill(this.#key, [text(" key "), expr(ops, "atom")], site);
  }
}

/** Options of `build`. */
export interface BuildOptions {
  /** The host libraries that qualified names resolve in, in order. */
  readonly libraries?: Iterable<Library>;
}

/**
 * A reader spec being built: its root block, whose statements it records,
 * and the settings.
 */
export class SpecBuilder extends Scope<0, "required"> {
  #origin = "builder";

  /** An empty reader spec, whose errors name the origin `builder`. */
  constructor() {
    super(new State(), 0, { pattern: null, site: caller() }, 0, "required");
  }

  /** Sets the origin that the errors of the built spec name. */
  origin(origin: string): this {
    this.#origin = origin;
    return this;
  }

  #setting(site: CallSite | null, setting: string): this {
    this.statement(site, [text(setting)]);
    return this;
  }

  /** `format "name"`. */
  format(name: string): this {
    return this.#setting(caller(), `format ${quoted(name)}`);
  }

  /** `comment "#" "%"`: lines that start with one of `prefixes` are comments. */
  comment(...prefixes: string[]): this {
    const site = caller();
    return this.#setting(site, `comment ${prefixes.map((prefix) => quoted(prefix)).join(" ")}`);
  }

  /** `stop "text"`: reading stops at a line that is `text`. */
  stop(line: string): this {
    return this.#setting(caller(), `stop ${quoted(line)}`);
  }

  /** `ignore blank lines`. */
  ignoreBlankLines(): this {
    return this.#setting(caller(), "ignore blank lines");
  }

  /** `separators ",;"`: extra characters that separate tokens. */
  separators(characters: string): this {
    return this.#setting(caller(), `separators ${quoted(characters)}`);
  }

  /** `param name: scalar`: a value the caller sets for each read. */
  param<V extends HandleValue>(name: string, scalar: Scalar<V>): Param<ExprOf<V>> {
    return this.#param(caller(), name, scalar, null);
  }

  /** `param name: scalar = default`. */
  paramOr<V extends HandleValue>(
    name: string,
    scalar: Scalar<V>,
    fallback: Operand<ExprOf<V>>,
  ): Param<ExprOf<V>> {
    const site = caller();
    return this.#param(site, name, scalar, operandOps(fallback, exprOf(scalar.valueType)));
  }

  #param<V extends HandleValue>(
    site: CallSite | null,
    name: string,
    scalar: Scalar<V>,
    fallback: readonly Op[] | null,
  ): Param<ExprOf<V>> {
    const checked = checkedName(this.state, name, site);
    const tokens = [text(`param ${checked}: `), ...scalar.tokens];
    if (fallback !== null) {
      tokens.push(text(" = "), expr(fallback, "expr"));
    }
    this.statement(site, tokens);
    const definition = this.state.define(this.id, checked, "param", site);
    return new Param(exprOf(scalar.valueType), [
      { op: "ref", origin: this.state.origin(definition) },
    ]);
  }

  /**
   * `instances { ... }`: the input holds instances, each read by the
   * block. Give a count and a key with `count` and `key`.
   */
  instances<R>(body: (instances: InstanceBlock) => R): R {
    const site = caller();
    const { state } = this;
    this.statement(site, [text("instances")]);
    const count = state.slot();
    const key = state.slot();
    state.tokens.push({ token: "slot", slot: count }, { token: "slot", slot: key }, OPEN);
    const id = state.scope(0, 0);
    try {
      return Scope.run(new InstanceBlock(state, id, site, count, key), body);
    } finally {
      for (const slot of [count, key]) {
        if (state.slots[slot] === null) {
          state.slots[slot] = [];
        }
      }
      state.tokens.push(CLOSE);
    }
  }

  /** The text of the reader spec so far. */
  source(): string {
    return render(this.state).text;
  }

  /**
   * Checks the builder, prints the reader spec and parses it. A failed
   * check or a language error throws `BuildError` with the call site of
   * the statement that caused it.
   */
  build(options: BuildOptions = {}): Spec {
    const { state } = this;
    const rendered = render(state);
    const issues: Issue[] = [...state.issues, ...rendered.issues];
    for (const capture of state.captures) {
      if (!capture.bound) {
        const definition = state.definition(capture.definition);
        issues.push({
          kind: "reference",
          reason: `the capture '${definition.name ?? "_"}' is in no pattern`,
          site: definition.site,
          other: null,
        });
      }
    }
    for (const pending of state.pending) {
      issues.push({
        kind: "scope",
        reason: "this reader was left without its final part",
        site: pending.site,
        other: null,
      });
    }
    const [issue] = issues;
    if (issue !== undefined) {
      throw BuildError.fromIssue(issue, rendered.text);
    }
    let built: Spec;
    try {
      built = Spec.parseBuilt(rendered.text, this.#origin, rendered.sites, options.libraries);
    } catch (error) {
      throw error instanceof IrisError ? BuildError.fromError(error, rendered.text) : error;
    }
    for (const { field, arms, site } of state.returned) {
      const mismatch = handleMismatch(field, built.schema, arms);
      if (mismatch !== undefined) {
        throw BuildError.fromIssue(
          returnedIssue(field.path.join("."), mismatch, site),
          rendered.text,
        );
      }
    }
    return built;
  }
}

/** Why a returned handle does not fit its field, as the issue of its statement. */
function returnedIssue(path: string, mismatch: HandleMismatch, site: CallSite | null): Issue {
  if (mismatch.reason === "absent") {
    return {
      kind: "presence",
      reason: `'${path}' is not present on every successful read, so its handle is \`maybe\``,
      site,
      other: null,
    };
  }
  const reasons: Readonly<Record<Exclude<HandleMismatch["reason"], "absent">, string>> = {
    depth: `the handle of '${path}' has another depth than the arrays its path crosses; give a computed field its depth with \`compute(name, value, { depth, presence })\``,
    valueType: `the handle of '${path}' has another value type than its field`,
    unknown: `the handle of '${path}' names no field of the result: ${mismatch.detail}`,
  };
  return { kind: "handle", reason: reasons[mismatch.reason], site, other: null };
}

/**
 * Builds a reader spec with `body`, which returns the handles it needs:
 * `const [built, { n }] = spec((b) => ({ n: b.field("n").read(int()) }))`.
 */
export function spec<H>(body: (builder: SpecBuilder) => H, options: BuildOptions = {}): [Spec, H] {
  const builder = new SpecBuilder();
  const handles = body(builder);
  return [builder.build(options), handles];
}
