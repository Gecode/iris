// What `build()` throws.
import { escapeControls, formatCallSite, type CallSite } from "../call-sites.js";
import type { IrisError } from "../errors.js";

/**
 * The check that failed. `language` means the emitted text failed in
 * `Spec.parse`; every other kind is a check of the builder's own:
 *
 * - `scope`: a statement went to a block that was not the innermost open
 *   one, or a reader was left without its final part.
 * - `provenance`: a handle came from another builder, or was written out.
 * - `printable`: a name, string, number or pattern has no spelling in Iris
 *   text.
 * - `reference`: a handle cannot be named where it is used: it is out of
 *   reach, its first name is shadowed, or a capture is unbound or bound
 *   twice.
 * - `presence`: a handle typed as required whose entry a read can leave
 *   absent.
 * - `handle`: a handle whose value type or depth differs from its entry in
 *   the result, such as a computed array given the depth of its block.
 */
export type BuildErrorKind =
  | "scope"
  | "provenance"
  | "printable"
  | "reference"
  | "presence"
  | "handle"
  | "language";

/** @internal A builder check that failed, kept until `build()`. */
export interface Issue {
  readonly kind: BuildErrorKind;
  readonly reason: string;
  readonly site: CallSite | null;
  /** Another call site the reason names, such as a shadowing definition. */
  readonly other: CallSite | null;
}

/**
 * Why a reader spec could not be built: the first failed builder check, or
 * the language error of the emitted text.
 *
 * `message` shows the language code, the reason, the line of emitted text
 * and the call sites.
 */
export class BuildError extends Error {
  override readonly name = "BuildError" as const;
  /** The check that failed. */
  readonly kind: BuildErrorKind;
  /**
   * The reason, without the call sites. For a `language` error it is the
   * language diagnostic, with its location and excerpt.
   */
  readonly reason: string;
  /**
   * The host code of the statement that failed. A statement records the
   * line that called it, so a helper needs `trackCaller` to pass on its own
   * caller.
   */
  readonly callSite: CallSite | null;
  /** A second call site the reason names, such as the definition that shadows a handle's name. */
  readonly otherCallSite: CallSite | null;
  /** The emitted text. */
  readonly text: string | null;
  /** The language error, when the emitted text was rejected; it is also the `cause`. */
  readonly error: IrisError | null;

  private constructor(issue: Issue, text: string | null, error: IrisError | null) {
    super(display(issue, text, error), error === null ? undefined : { cause: error });
    this.kind = issue.kind;
    this.reason = issue.reason;
    this.callSite = issue.site;
    this.otherCallSite = issue.other;
    this.text = text;
    this.error = error;
  }

  /** @internal A failed builder check, with the text emitted so far. */
  static fromIssue(issue: Issue, text: string): BuildError {
    return new BuildError(issue, text, null);
  }

  /** @internal The error for emitted text that the language rejected. */
  static fromError(error: IrisError, text: string): BuildError {
    let reason = error.diagnostic;
    if (error.callSite !== null) {
      reason = reason.replace(`\ncall site: ${formatCallSite(error.callSite)}`, "");
    }
    return new BuildError(
      { kind: "language", reason, site: error.callSite, other: null },
      text,
      error,
    );
  }

  /** The line of emitted text that the language error points at. */
  get emittedLine(): string | null {
    return emittedLine(this.text, this.error);
  }
}

function emittedLine(text: string | null, error: IrisError | null): string | null {
  const line = error?.specSpan?.line ?? null;
  if (text === null || line === null) {
    return null;
  }
  const lines = text.split("\n");
  if (text.endsWith("\n")) {
    lines.pop();
  }
  const found = lines[line - 1];
  return found === undefined ? null : found.replace(/\r$/u, "");
}

function display(issue: Issue, text: string | null, error: IrisError | null): string {
  const parts = [error === null ? "" : `${error.code}: `, issue.reason];
  const line = emittedLine(text, error);
  const number = error?.specSpan?.line ?? null;
  if (line !== null && number !== null) {
    parts.push(`\n${String(number).padStart(6)} | ${escapeControls(line)}`);
  }
  if (issue.site !== null) {
    parts.push(`\ncall site: ${formatCallSite(issue.site)}`);
  }
  if (issue.other !== null) {
    parts.push(`\nother call site: ${formatCallSite(issue.other)}`);
  }
  return parts.join("");
}
