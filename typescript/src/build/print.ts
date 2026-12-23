// Printing: tokens to text with call sites, and expressions with the fewest
// parentheses their precedence needs. The text is what `iris fmt` writes
// with no line limit.
import { CallSites, type CallSite } from "../call-sites.js";
import type { Issue } from "./error.js";
import type { BinaryOperator, Op } from "./expr.js";
import type { Level, State, Token } from "./state.js";
import { floatMagnitude, nameProblem, quoted, utf8Length } from "./text.js";

export interface Rendered {
  readonly text: string;
  readonly sites: CallSites;
  readonly issues: readonly Issue[];
}

const INDENT = "  ";

/** Fresh names for binders and indices: deterministic, and distinct from every name the spec uses. */
class Names {
  readonly #taken = new Set<string>();
  readonly #binders = new Map<number, string>();
  readonly #indices = new Map<number, string>();

  constructor(state: State, tokens: readonly Token[]) {
    for (const definition of state.definitions) {
      if (definition.name !== null) {
        this.#taken.add(definition.name);
      }
    }
    for (const token of tokens) {
      if (token.token !== "expr") {
        continue;
      }
      for (const op of token.ops) {
        if (op.op === "path" || op.op === "member") {
          for (const segment of op.path.split(".")) {
            this.#taken.add(segment);
          }
        } else if (op.op === "name") {
          this.#taken.add(op.name);
        } else if (op.op === "comprehension" && op.name !== null) {
          this.#taken.add(op.name);
          this.#binders.set(op.binder, op.name);
        }
      }
    }
  }

  #fresh(base: string): string {
    let name = base;
    let count = 1;
    while (this.#taken.has(name)) {
      count += 1;
      name = `${base}${count}`;
    }
    this.#taken.add(name);
    return name;
  }

  binder(id: number): string {
    const name = this.#binders.get(id) ?? this.#fresh("x");
    this.#binders.set(id, name);
    return name;
  }

  index(definition: number): string {
    const name = this.#indices.get(definition) ?? this.#fresh("i");
    this.#indices.set(definition, name);
    return name;
  }
}

/** The tokens with every slot replaced by its contents. */
function flatten(state: State): Token[] {
  const tokens: Token[] = [];
  for (const token of state.tokens) {
    if (token.token === "slot") {
      tokens.push(...(state.slots[token.slot] ?? []));
    } else {
      tokens.push(token);
    }
  }
  return tokens;
}

export function render(state: State): Rendered {
  const tokens = flatten(state);
  const names = new Names(state, tokens);
  let text = "";
  let bytes = 0;
  const starts: number[] = [];
  const sites: (CallSite | null)[] = [];
  const issues: Issue[] = [];
  let depth = 0;
  let site: CallSite | null = null;
  let inString = false;
  const append = (piece: string): void => {
    text += piece;
    bytes += utf8Length(piece);
  };
  for (let index = 0; index < tokens.length; index++) {
    const token = tokens[index];
    switch (token?.token) {
      case "statement":
        if (text !== "") {
          append(`\n${INDENT.repeat(depth)}`);
        }
        starts.push(bytes);
        sites.push(token.site);
        site = token.site;
        break;
      case "text":
        append(inString ? escaped(token.text) : token.text);
        break;
      case "expr": {
        const printed = expression(token.ops, token.level, names);
        for (const reason of printed.problems) {
          issues.push({ kind: "printable", reason, site, other: null });
        }
        append(inString ? escaped(printed.text) : printed.text);
        break;
      }
      case "inString":
        inString = token.inside;
        break;
      case "open":
        if (!text.endsWith(" ")) {
          append(" ");
        }
        if (tokens[index + 1]?.token === "close") {
          append("{}");
          index += 1;
        } else {
          append("{");
          depth += 1;
        }
        break;
      case "close":
        depth = Math.max(0, depth - 1);
        append(`\n${INDENT.repeat(depth)}}`);
        break;
      default:
        break;
    }
  }
  if (text !== "") {
    append("\n");
  }
  return { text, sites: new CallSites(starts, sites), issues };
}

/** `source` as it is written inside a string literal. */
function escaped(source: string): string {
  return quoted(source).slice(1, -1);
}

const OR = 1;
const COMPARISON = 3;
const SUM = 4;
const UNARY = 6;
const ATOM = 7;

const MINIMUM: Readonly<Record<Level, number>> = { expr: OR, sum: SUM, atom: ATOM, count: ATOM };

const PRECEDENCE: Readonly<Record<BinaryOperator, number>> = {
  "||": 1,
  "&&": 2,
  "==": 3,
  "!=": 3,
  "<": 3,
  "<=": 3,
  ">": 3,
  ">=": 3,
  "+": 4,
  "-": 4,
  "*": 5,
  "/": 5,
  "%": 5,
};

/** A printed operand and the precedence of its outermost operator. */
type Item = readonly [text: string, precedence: number];

interface Printed {
  readonly text: string;
  readonly problems: readonly string[];
}

function wrap([text, precedence]: Item, minimum: number): string {
  return precedence < minimum ? `(${text})` : text;
}

function signed(negative: boolean, magnitude: string): Item {
  return negative ? [`-${magnitude}`, UNARY] : [magnitude, ATOM];
}

const DIGITS = /^[0-9]+$/u;

/** Whether `value` is an int of Iris: a safe integer, or a bigint of 64 bits. */
function isInt(value: number | bigint): boolean {
  return typeof value === "bigint"
    ? BigInt.asIntN(64, value) === value
    : Number.isSafeInteger(value);
}

/** Records why each of `names` that is not a name cannot be printed. */
function checkNames(problems: string[], ...names: readonly string[]): void {
  for (const name of names) {
    const problem = nameProblem(name);
    if (problem !== null) {
      problems.push(problem);
    }
  }
}

/** Prints postfix `ops` at `level`, without recursion. */
function expression(ops: readonly Op[], level: Level, names: Names): Printed {
  const stack: Item[] = [];
  const problems: string[] = [];
  const pop = (): Item => stack.pop() ?? ["", ATOM];
  for (const op of ops) {
    let item: Item;
    switch (op.op) {
      case "int":
        if (!isInt(op.value)) {
          problems.push(`${op.value} is not an int; give a safe integer, or a bigint`);
        }
        item = signed(op.value < 0, String(op.value).replace("-", ""));
        break;
      case "bigint": {
        const negative = op.digits.startsWith("-");
        const magnitude = negative ? op.digits.slice(1) : op.digits;
        if (!DIGITS.test(magnitude)) {
          problems.push(`${JSON.stringify(op.digits)} is not a bigint; give decimal digits`);
        }
        item = signed(negative, `${magnitude}n`);
        break;
      }
      case "float": {
        const magnitude = floatMagnitude(op.value);
        if (magnitude === null) {
          problems.push(`${op.value} has no spelling; floats must be finite`);
          item = ["0.0", ATOM];
        } else {
          item = signed(op.value < 0 || Object.is(op.value, -0), magnitude);
        }
        break;
      }
      case "string":
        item = [quoted(op.value), ATOM];
        break;
      case "bool":
        item = [String(op.value), ATOM];
        break;
      case "ref":
        item = ["_", ATOM];
        break;
      case "binder":
        item = [names.binder(op.id), ATOM];
        break;
      case "name":
        checkNames(problems, op.name);
        item = [op.name, ATOM];
        break;
      case "library":
        checkNames(problems, op.namespace, op.name);
        item = [`${op.namespace}.${op.name}`, ATOM];
        break;
      case "path":
        item = [op.path, ATOM];
        break;
      case "index":
        item = [names.index(op.definition), ATOM];
        break;
      case "unary":
        item = [`${op.operator}${wrap(pop(), UNARY)}`, UNARY];
        break;
      case "binary": {
        const right = pop();
        const left = pop();
        const precedence = PRECEDENCE[op.operator];
        const [leftMinimum, rightMinimum] =
          precedence === COMPARISON ? [SUM, SUM] : [precedence, precedence + 1];
        item = [
          `${wrap(left, leftMinimum)} ${op.operator} ${wrap(right, rightMinimum)}`,
          precedence,
        ];
        break;
      }
      case "is":
        checkNames(problems, op.tag);
        item = [`${wrap(pop(), SUM)} is ${op.tag}`, COMPARISON];
        break;
      case "member":
        // A path of names, such as the one from a handle's member.
        checkNames(problems, ...op.path.split("."));
        item = [`${wrap(pop(), ATOM)}.${op.path}`, ATOM];
        break;
      case "memberOf":
        item = [`${wrap(pop(), ATOM)}._`, ATOM];
        break;
      case "at": {
        const index = wrap(pop(), OR);
        item = [`${wrap(pop(), ATOM)}[${index}]`, ATOM];
        break;
      }
      case "call":
        item = [`${op.name}(${wrap(pop(), OR)})`, ATOM];
        break;
      case "comprehension": {
        const body = wrap(pop(), OR);
        const condition = op.filter ? ` where ${wrap(pop(), OR)}` : "";
        const domain = wrap(pop(), OR);
        const name = names.binder(op.binder);
        checkNames(problems, name);
        item = [`${op.quantifier}(${name} in ${domain}${condition}: ${body})`, ATOM];
        break;
      }
    }
    stack.push(item);
  }
  const last = stack.pop();
  const text = last === undefined ? "" : wrap(last, MINIMUM[level]);
  return { text: level === "count" && startsWithKey(text) ? `(${text})` : text, problems };
}

/** Whether `text` is a path whose first name is `key`. */
function startsWithKey(text: string): boolean {
  return text === "key" || text.startsWith("key.") || text.startsWith("key[");
}
