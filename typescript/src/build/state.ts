// What a builder has recorded: the text as tokens, and the definitions,
// records and lexical scopes that name its handles.
import type { CallSite } from "../call-sites.js";
import type { HandleDepth, HandleValue, Presence } from "../handle.js";
import type { BuildErrorKind, Issue } from "./error.js";
import type { Op, Origin } from "./expr.js";
import { Field } from "./field.js";

/**
 * The precedence an expression is printed at: any, a sum or tighter, an atom, or the count of
 * `instances`, an atom that is not a path whose first name is `key`, which would begin the key
 * clause instead.
 */
export type Level = "expr" | "sum" | "atom" | "count";

/** One piece of the emitted text. */
export type Token =
  /** A new statement at the current depth, which starts at `site`. */
  | { readonly token: "statement"; readonly site: CallSite | null }
  | { readonly token: "text"; readonly text: string }
  | { readonly token: "expr"; readonly ops: readonly Op[]; readonly level: Level }
  /** ` {`, then one more level of indentation. */
  | { readonly token: "open" }
  /** The end of a block; `{}` when nothing came since its open. */
  | { readonly token: "close" }
  /** Tokens supplied later, such as a branch's pattern. */
  | { readonly token: "slot"; readonly slot: number }
  /**
   * The start (`inside`) or end of a capture's reader inside a pattern string, whose text is
   * escaped once more, since the reader is read from the decoded pattern.
   */
  | { readonly token: "inString"; readonly inside: boolean };

export function text(spelling: string): Token {
  return { token: "text", text: spelling };
}

export function expr(ops: readonly Op[], level: Level): Token {
  return { token: "expr", ops, level };
}

export const OPEN: Token = { token: "open" };
export const STRING_START: Token = { token: "inString", inside: true };
export const STRING_END: Token = { token: "inString", inside: false };
export const CLOSE: Token = { token: "close" };

export type Kind = "field" | "local" | "param" | "type" | "index";

export interface Definition {
  /** `null` for an index, which is named when printed. */
  readonly name: string | null;
  readonly kind: Kind;
  readonly scope: number;
  /** The record a field belongs to. */
  readonly record: number;
  /** The record a field opens, when it is a record or an array of them. */
  own: number | null;
  readonly site: CallSite | null;
}

/** A handle of a result field that the builder returned, which `build()` checks. */
export interface Returned {
  readonly field: Field<HandleValue, HandleDepth, Presence>;
  /** The tags of the choice arms the field is defined in, outermost first. */
  readonly arms: readonly string[];
  readonly site: CallSite | null;
}

interface RecordNode {
  readonly parent: number | null;
  /** The field that opens this record, from its parent. */
  readonly segment: string;
  /** The body of a `type`, whose paths start at the record itself. */
  detached: boolean;
}

interface LexicalScope {
  readonly parent: number | null;
  readonly record: number;
  /** The tag of the choice arm that the scope is the block of. */
  readonly tag: string | null;
  readonly names: [string, number][];
}

/** A capture: its definition, the scalar it reads, and whether a pattern holds it yet. */
interface Capture {
  readonly definition: number;
  readonly scalar: readonly Token[];
  bound: boolean;
}

interface Pending {
  readonly reader: number;
  readonly scope: number;
  readonly site: CallSite | null;
}

let nextBuilder = 0;

export class State {
  readonly id: number;
  readonly tokens: Token[] = [];
  readonly slots: (readonly Token[] | null)[] = [];
  readonly definitions: Definition[] = [];
  readonly records: RecordNode[] = [{ parent: null, segment: "", detached: true }];
  readonly scopes: LexicalScope[] = [{ parent: null, record: 0, tag: null, names: [] }];
  /** The scopes whose callbacks are running, innermost last. */
  readonly open: number[] = [0];
  readonly issues: Issue[] = [];
  /** The handles of result fields the builder returned, which `build()` checks. */
  readonly returned: Returned[] = [];
  /** Readers begun and not finished. */
  pending: Pending[] = [];
  readonly captures: Capture[] = [];
  #nextReader = 0;

  constructor() {
    nextBuilder += 1;
    this.id = nextBuilder;
  }

  issue(
    kind: BuildErrorKind,
    reason: string,
    site: CallSite | null,
    other: CallSite | null = null,
  ): void {
    this.issues.push({ kind, reason, site, other });
  }

  /**
   * Records a scope problem unless `scope` is the innermost open scope and
   * no reader of it is half written.
   */
  checkOpen(scope: number, site: CallSite | null): void {
    if (this.open.at(-1) !== scope) {
      this.issue(
        "scope",
        "this statement goes to a block that is not the innermost open one",
        site,
      );
    }
    const begun = this.pending.findLast((pending) => pending.scope === scope);
    if (begun !== undefined) {
      this.issue(
        "scope",
        "this statement starts before the reader begun at the other call site is finished",
        site,
        begun.site,
      );
      this.pending = this.pending.filter((pending) => pending.scope !== scope);
    }
  }

  beginReader(site: CallSite | null, scope: number): number {
    this.#nextReader += 1;
    this.pending.push({ reader: this.#nextReader, scope, site });
    return this.#nextReader;
  }

  finishReader(reader: number): void {
    this.pending = this.pending.filter((pending) => pending.reader !== reader);
  }

  slot(): number {
    this.slots.push(null);
    return this.slots.length - 1;
  }

  fill(slot: number, tokens: readonly Token[], site: CallSite | null): void {
    if (this.slots[slot] !== null) {
      this.issue("scope", "this block already has its pattern", site);
    } else {
      this.slots[slot] = tokens;
    }
  }

  record(parent: number, segment: string): number {
    this.records.push({ parent, segment, detached: false });
    return this.records.length - 1;
  }

  /** The record of a type body: named from the enclosing block, with paths that start at itself. */
  detachedRecord(parent: number): number {
    const record = this.record(parent, "");
    this.#node(record).detached = true;
    return record;
  }

  /** The scope of a block, or of the choice arm `tag`. */
  scope(parent: number, record: number, tag: string | null = null): number {
    this.scopes.push({ parent, record, tag, names: [] });
    return this.scopes.length - 1;
  }

  /** The tags of the choice arms that `origin` is defined in, outermost first. */
  #arms(origin: Origin): string[] {
    const tags: string[] = [];
    let scope =
      origin.kind === "definition" && origin.builder === this.id
        ? this.definition(origin.definition).scope
        : null;
    while (scope !== null) {
      const { parent, tag } = this.#scope(scope);
      if (tag !== null) {
        tags.unshift(tag);
      }
      scope = parent;
    }
    return tags;
  }

  recordOf(scope: number): number {
    return this.#scope(scope).record;
  }

  define(scope: number, name: string | null, kind: Kind, site: CallSite | null): number {
    const record = this.recordOf(scope);
    this.definitions.push({ name, kind, scope, record, own: null, site });
    const definition = this.definitions.length - 1;
    if (name !== null) {
      this.#scope(scope).names.push([name, definition]);
    }
    return definition;
  }

  definition(index: number): Definition {
    const definition = this.definitions[index];
    if (definition === undefined) {
      throw new Error("a definition of this builder");
    }
    return definition;
  }

  /** Also makes `definition` visible by name in `scope`, as the fields of `line { ... }` are. */
  export(scope: number, definition: number): void {
    const name = this.definition(definition).name;
    if (name !== null) {
      this.#scope(scope).names.push([name, definition]);
    }
  }

  origin(definition: number): Origin {
    return { kind: "definition", builder: this.id, definition };
  }

  /**
   * The handle of the field at `path`, defined in `record`, kept for
   * `build()` to check when the field is part of the result.
   */
  returnedField<V extends HandleValue, D extends HandleDepth, P extends Presence>(
    record: number,
    path: readonly string[],
    origin: Origin,
    site: CallSite | null,
    shape: { readonly valueType: V; readonly depth: D; readonly presence: P },
  ): Field<V, D, P> {
    const field = new Field(path, origin, shape.valueType, shape.depth, shape.presence);
    if (this.#inResult(record)) {
      this.returned.push({ field, arms: this.#arms(origin), site });
    }
    return field;
  }

  /** Whether the fields of `record` are part of the result: neither in a type nor below `_`. */
  #inResult(record: number): boolean {
    let node = this.#node(record);
    while (node.parent !== null) {
      if (node.detached || node.segment === "_") {
        return false;
      }
      node = this.#node(node.parent);
    }
    return true;
  }

  /** The result path of a field defined in `record`. */
  path(record: number, name: string): string[] {
    const segments = [name];
    let node = this.#node(record);
    while (!node.detached) {
      segments.push(node.segment);
      if (node.parent === null) {
        break;
      }
      node = this.#node(node.parent);
    }
    return segments.toReversed();
  }

  #node(record: number): RecordNode {
    const node = this.records[record];
    if (node === undefined) {
      throw new Error("a record of this builder");
    }
    return node;
  }

  #scope(scope: number): LexicalScope {
    const found = this.scopes[scope];
    if (found === undefined) {
      throw new Error("a scope of this builder");
    }
    return found;
  }

  #lookup(scope: number, name: string): number | null {
    let current: number | null = scope;
    while (current !== null) {
      const found = this.#scope(current).names.findLast(([candidate]) => candidate === name);
      if (found !== undefined) {
        return found[1];
      }
      current = this.#scope(current).parent;
    }
    return null;
  }

  #ancestors(record: number): number[] {
    const chain = [record];
    let parent = this.#node(record).parent;
    while (parent !== null) {
      chain.push(parent);
      parent = this.#node(parent).parent;
    }
    return chain;
  }

  #definitionOf(origin: Origin, site: CallSite | null): number | Issue {
    if (origin.kind === "declared") {
      return {
        kind: "provenance",
        reason: `the declared field '${origin.path.join(".")}' is not a handle of this builder`,
        site,
        other: null,
      };
    }
    if (origin.builder !== this.id) {
      return {
        kind: "provenance",
        reason: "this handle belongs to another builder",
        site,
        other: null,
      };
    }
    return origin.definition;
  }

  /** The operation that names `origin` from `scope`. */
  #nameFrom(scope: number, origin: Origin, site: CallSite | null): Op | Issue {
    const definition = this.#definitionOf(origin, site);
    if (typeof definition !== "number") {
      return definition;
    }
    const target = this.definition(definition);
    if (target.name === null) {
      return this.#reaches(scope, target.scope)
        ? { op: "index", definition }
        : this.#unreachable(definition, site);
    }
    if (target.kind !== "field") {
      const found = this.#lookup(scope, target.name);
      if (found === definition) {
        return { op: "path", path: target.name };
      }
      return found === null
        ? this.#unreachable(definition, site)
        : this.#shadowed(target.name, found, site);
    }
    // Name a field from the nearest record that encloses both.
    const useChain = this.#ancestors(this.recordOf(scope));
    const targetChain = this.#ancestors(target.record);
    const common = targetChain.findIndex((record) => useChain.includes(record));
    const segments = targetChain
      .slice(0, common)
      .toReversed()
      .map((record) => this.#node(record).segment);
    segments.push(target.name);
    const path = segments.join(".");
    let expected = definition;
    if (common > 0) {
      // The field that opens the outermost record on the way down.
      const opener = this.#opener(targetChain[common - 1] ?? 0);
      if (opener === null) {
        return { op: "path", path };
      }
      expected = opener;
    }
    const first = segments[0] ?? target.name;
    const found = this.#lookup(scope, first);
    if (found === null) {
      return this.#unreachable(definition, site);
    }
    return found === expected || this.#sameField(found, expected)
      ? { op: "path", path }
      : this.#shadowed(first, found, site);
  }

  /** The field that opens `record`. */
  #opener(record: number): number | null {
    const index = this.definitions.findIndex((definition) => definition.own === record);
    return index === -1 ? null : index;
  }

  #sameField(left: number, right: number): boolean {
    const a = this.definition(left);
    const b = this.definition(right);
    return a.kind === "field" && a.name === b.name && a.record === b.record;
  }

  #reaches(scope: number, target: number): boolean {
    let current: number | null = scope;
    while (current !== null) {
      if (current === target) {
        return true;
      }
      current = this.#scope(current).parent;
    }
    return false;
  }

  #unreachable(definition: number, site: CallSite | null): Issue {
    const target = this.definition(definition);
    return {
      kind: "reference",
      reason: `'${target.name ?? "the index"}' is out of reach here; it is defined at the other call site`,
      site,
      other: target.site,
    };
  }

  #shadowed(name: string, found: number, site: CallSite | null): Issue {
    return {
      kind: "reference",
      reason: `'${name}' here names the definition at the other call site`,
      site,
      other: this.definition(found).site,
    };
  }

  /** The path from the record of `base` to the field `target`. */
  #memberPath(base: Origin | null, target: Origin, site: CallSite | null): string | Issue {
    if (target.kind === "declared") {
      const prefix = base?.kind === "declared" ? base.path : null;
      if (
        prefix !== null &&
        target.path.length > prefix.length &&
        prefix.every((name, index) => target.path[index] === name)
      ) {
        return target.path.slice(prefix.length).join(".");
      }
      return target.path.join(".");
    }
    const definition = this.#definitionOf(target, site);
    if (typeof definition !== "number") {
      return definition;
    }
    const targetDefinition = this.definition(definition);
    const chain = this.#ancestors(targetDefinition.record);
    let baseRecord: number | null = null;
    if (base?.kind === "definition") {
      const found = this.#definitionOf(base, site);
      if (typeof found !== "number") {
        return found;
      }
      baseRecord = this.definition(found).own;
    }
    const position = baseRecord === null ? -1 : chain.indexOf(baseRecord);
    const stop = position === -1 ? chain.length - 1 : position;
    const segments = chain
      .slice(0, stop)
      .toReversed()
      .map((record) => this.#node(record).segment);
    segments.push(targetDefinition.name ?? "_");
    return segments.join(".");
  }

  /**
   * `ops` with every handle named from `scope`. Problems become issues, and
   * their handles print as `_`.
   */
  resolve(scope: number, ops: readonly Op[], site: CallSite | null): Op[] {
    const bases: (Origin | null)[] = [];
    const resolved: Op[] = [];
    for (const op of ops) {
      const [pops, base] = operands(op);
      const operand =
        pops > 0 && bases.length >= pops ? (bases[bases.length - pops] ?? null) : null;
      bases.length = Math.max(0, bases.length - pops);
      let named = op;
      if (op.op === "ref") {
        named = this.#settled(this.#nameFrom(scope, op.origin, site));
      } else if (op.op === "memberOf") {
        const path = this.#memberPath(operand, op.origin, site);
        named = typeof path === "string" ? { op: "member", path } : this.#settled(path);
      }
      // An element keeps the base of its array.
      bases.push(named.op === "at" ? operand : base);
      resolved.push(named);
    }
    return resolved;
  }

  resolveTokens(scope: number, tokens: readonly Token[], site: CallSite | null): Token[] {
    return tokens.map((token) =>
      token.token === "expr" ? expr(this.resolve(scope, token.ops, site), token.level) : token,
    );
  }

  /** Binds the capture `origin` into a pattern: its name and scalar. */
  bindCapture(
    origin: Origin,
    site: CallSite | null,
  ): { readonly name: string; readonly scalar: readonly Token[] } | null {
    const definition = this.#definitionOf(origin, site);
    if (typeof definition !== "number") {
      this.issues.push(definition);
      return null;
    }
    const capture = this.captures.find((entry) => entry.definition === definition);
    if (capture === undefined) {
      this.issue("reference", "this handle is not a capture; make one with `capture`", site);
      return null;
    }
    if (capture.bound) {
      this.issue(
        "reference",
        "this capture is already bound in another pattern",
        site,
        this.definition(definition).site,
      );
      return null;
    }
    capture.bound = true;
    return { name: this.definition(definition).name ?? "_", scalar: capture.scalar };
  }

  #settled(named: Op | Issue): Op {
    if ("op" in named) {
      return named;
    }
    this.issues.push(named);
    return { op: "path", path: "_" };
  }
}

/** How many operands `op` pops, and the field it ranges over when it names one. */
function operands(op: Op): [number, Origin | null] {
  switch (op.op) {
    case "ref":
      return [0, op.origin];
    case "binder":
      return [0, op.domain];
    case "at":
    case "binary":
      return [2, null];
    case "memberOf":
      return [1, op.origin];
    case "unary":
    case "is":
    case "member":
    case "call":
      return [1, null];
    case "comprehension":
      return [op.filter ? 3 : 2, null];
    default:
      return [0, null];
  }
}
