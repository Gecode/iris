// Line patterns, written with the `p` tagged template or `pattern(...parts)`.
import type { CallSite } from "../call-sites.js";
import type { HandleDepth, HandleValue, Presence } from "../handle.js";
import type { Origin } from "./expr.js";
import { Field } from "./field.js";
import type { Scalar } from "./reader.js";
import { STRING_END, STRING_START, text, type State, type Token } from "./state.js";
import { quoted } from "./text.js";

/** A capture that keeps nothing, `{_:T}`, made with `discardCapture`. */
export class Part {
  /** @internal The scalar it reads. */
  readonly scalar: readonly Token[];

  /** @internal */
  constructor(scalar: readonly Token[]) {
    this.scalar = scalar;
  }
}

/**
 * Anything a pattern can hold: literal text, a capture handle made with
 * `capture`, or a discarded capture.
 */
export type PatternPart = string | Field<HandleValue, HandleDepth, Presence> | Part;

/** `{_:T}`: a capture that checks its text and keeps nothing. */
export function discardCapture(scalar: Scalar<HandleValue>): Part {
  return new Part(scalar.tokens);
}

type Piece =
  | { readonly kind: "text"; readonly text: string }
  | { readonly kind: "capture"; readonly origin: Origin }
  | { readonly kind: "discard"; readonly scalar: readonly Token[] };

/**
 * A line pattern: literal text and captures. Literal braces are doubled
 * when printed, as Iris patterns write them.
 */
export class Pattern {
  readonly #pieces: Piece[] = [];

  /** Appends literal text. */
  text(literal: string): this {
    this.#pieces.push({ kind: "text", text: literal });
    return this;
  }

  /** Appends a part: text, a capture handle or a discarded capture. */
  part(part: PatternPart): this {
    if (typeof part === "string") {
      return this.text(part);
    }
    if (part instanceof Field) {
      this.#pieces.push({ kind: "capture", origin: part.origin });
    } else if (part instanceof Part) {
      this.#pieces.push({ kind: "discard", scalar: part.scalar });
    } else {
      throw new TypeError("a pattern part is a string, a capture handle or a discarded capture");
    }
    return this;
  }

  /** @internal The pattern as a string literal, binding its captures. Problems become issues. */
  tokens(state: State, scope: number, site: CallSite | null): Token[] {
    const tokens = [text('"')];
    let previousCapture = false;
    for (const piece of this.#pieces) {
      const capture = piece.kind !== "text";
      if (capture && previousCapture) {
        state.issue("printable", "a pattern cannot hold two adjacent captures", site);
      }
      previousCapture = capture;
      switch (piece.kind) {
        case "text":
          tokens.push(
            text(quoted(piece.text).slice(1, -1).replaceAll("{", "{{").replaceAll("}", "}}")),
          );
          break;
        case "capture": {
          const bound = state.bindCapture(piece.origin, site);
          if (bound === null) {
            tokens.push(text("{_:word}"));
          } else {
            tokens.push(
              text(`{${bound.name}:`),
              STRING_START,
              ...bound.scalar,
              STRING_END,
              text("}"),
            );
          }
          break;
        }
        case "discard":
          tokens.push(
            text("{_:"),
            STRING_START,
            ...state.resolveTokens(scope, piece.scalar, site),
            STRING_END,
            text("}"),
          );
          break;
      }
    }
    tokens.push(text('"'));
    return tokens;
  }
}

/** A pattern of `parts`, in order: `pattern("p cnf ", vars, " ", clauses)`. */
export function pattern(...parts: PatternPart[]): Pattern {
  const built = new Pattern();
  for (const part of parts) {
    built.part(part);
  }
  return built;
}

/** A pattern written as a template: ``p`p cnf ${vars} ${clauses}` ``. */
export function p(strings: TemplateStringsArray, ...parts: PatternPart[]): Pattern {
  const built = new Pattern();
  strings.forEach((literal, index) => {
    if (literal !== "") {
      built.text(literal);
    }
    const part = parts[index];
    if (part !== undefined) {
      built.part(part);
    }
  });
  return built;
}
