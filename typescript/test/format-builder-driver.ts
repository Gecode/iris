// Conformance driver that reads with a format's hand-written builder.
//
// The first argument names a format directory under formats/, such as
// dimacs-cnf; the rest is the protocol of test/conformance-driver.ts:
//
//   node test/format-builder-driver.ts jobshop read SPEC INPUT --version 1.0
//
// The driver builds the spec with examples/build-dimacs-cnf.ts, through the
// function it exports under the format's name in lower camel case,
// dimacsCnf, and answers with that spec in place of the case's own, so the
// runner judges each case of the format against what the builder builds.
//
// The builder prints its own layout, so a spec span of its answer selects
// other bytes than in the format's file, which the case records. The driver
// also answers the request with the case's own spec, and takes the spans of
// that answer when the two answers agree everywhere else and each pair of
// spans selects the same text. Every error with a spec span must name a line
// of the builder's file as its call site. Otherwise the driver answers with
// the builder's spans unchanged, and the runner reports the difference.
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { IrisError, Library } from "gecode-iris";
import { SpecBuilder } from "gecode-iris/build";
import {
  EXIT_HOST_FAILURE,
  EXIT_MISUSE,
  failure,
  respond,
  write,
  type Answer,
} from "./conformance-driver.ts";

/** A format builder: writes the format's reader spec into `b`. */
type FormatBuilder = (b: SpecBuilder) => unknown;

/** An answer's text and the reader spec whose bytes its spec spans select. */
export interface SpannedAnswer {
  readonly answer: string;
  readonly source: Uint8Array;
}

/** The answer with the reference's spec spans, or the reason they do not apply. */
export interface Translation {
  readonly answer: string;
  /** Why the spans were left as they are, or `null` when they were translated. */
  readonly mismatch: string | null;
}

// A spec span of an answer: an object of numbers and an origin string or
// null, whose members come in any order. Matching the text keeps every digit
// of the data around it, which JSON.parse would round.
const SPEC_SPAN = /"spec_span":(\{(?:[^{}"]|"(?:[^"\\]|\\.)*")*\})/g;

/**
 * `built.answer` with each spec span replaced by the span at the same place
 * in `reference.answer`, when the two answers are equal outside their spec
 * spans and each pair of spans selects the same bytes of its reader spec.
 */
export function translateSpans(built: SpannedAnswer, reference: SpannedAnswer): Translation {
  const builtSpans = [...built.answer.matchAll(SPEC_SPAN)];
  const referenceSpans = [...reference.answer.matchAll(SPEC_SPAN)];
  const unchanged = (mismatch: string): Translation => ({ answer: built.answer, mismatch });
  const masked = (text: string): string => text.replaceAll(SPEC_SPAN, '"spec_span":{}');
  if (
    builtSpans.length !== referenceSpans.length ||
    masked(built.answer) !== masked(reference.answer)
  ) {
    return unchanged("the answers differ outside their spec spans");
  }
  for (const [index, span] of builtSpans.entries()) {
    const other = referenceSpans[index];
    const builtText = selected(built.source, span);
    const referenceText = other === undefined ? undefined : selected(reference.source, other);
    if (builtText === undefined || referenceText === undefined) {
      return unchanged(`spec span ${index} lies outside its reader spec`);
    }
    if (!builtText.equals(referenceText)) {
      return unchanged(
        `spec span ${index} selects ${JSON.stringify(builtText.toString())} in the built spec ` +
          `but ${JSON.stringify(referenceText.toString())} in the reader spec`,
      );
    }
  }
  let index = 0;
  const translated = built.answer.replaceAll(SPEC_SPAN, () => referenceSpans[index++]?.[0] ?? "");
  return { answer: translated, mismatch: null };
}

/** The bytes of `source` that a matched span selects, or `undefined` past its end. */
function selected(source: Uint8Array, span: RegExpMatchArray): Buffer | undefined {
  const parsed: unknown = JSON.parse(span[1] ?? "null");
  const start: unknown = Reflect.get(Object(parsed), "start");
  const end: unknown = Reflect.get(Object(parsed), "end");
  if (typeof start !== "number" || typeof end !== "number" || end > source.length) {
    return undefined;
  }
  return Buffer.from(source.subarray(start, end));
}

/** The function that the module at `file` exports as `name`, or the answer when there is none. */
async function formatBuilder(file: URL, name: string): Promise<FormatBuilder | Answer> {
  if (!existsSync(file)) {
    return failure(EXIT_MISUSE, `no format builder ${fileURLToPath(file)}`);
  }
  let module: unknown;
  try {
    module = await import(file.href);
  } catch (error) {
    return failure(EXIT_HOST_FAILURE, `${fileURLToPath(file)} does not load: ${String(error)}`);
  }
  const builder: unknown = Reflect.get(Object(module), name);
  return typeof builder === "function"
    ? (b: SpecBuilder): unknown => Reflect.apply(builder, undefined, [b])
    : failure(EXIT_MISUSE, `${fileURLToPath(file)} exports no function ${name}`);
}

/** Why an error with a spec span does not name a line of `file` as its call site, if one does not. */
function strayCallSite(errors: readonly IrisError[], file: string): string | undefined {
  for (const error of errors) {
    const span = error.specSpan;
    if (span === null) {
      continue;
    }
    const site = error.callSite?.file;
    const path = site?.startsWith("file:") === true ? fileURLToPath(site) : site;
    if (path !== file) {
      return `${error.code} at spec ${span.line}:${span.column} has the call site ${site ?? "none"}, not ${file}`;
    }
  }
  return undefined;
}

/** Answers `request` with the spec that `builder`, from `file`, builds. */
function builtAnswer(builder: FormatBuilder, file: string, request: readonly string[]): Answer {
  let source = new Uint8Array();
  const built = respond(request, (_path: string, libraries: readonly Library[]) => {
    const b = new SpecBuilder();
    builder(b);
    const spec = b.build({ libraries });
    source = Buffer.from(b.source());
    return spec;
  });
  const stray = strayCallSite(built.errors, file);
  if (stray !== undefined) {
    return failure(EXIT_HOST_FAILURE, stray);
  }
  if (built.stdout.search(SPEC_SPAN) < 0) {
    return built;
  }
  const reference = respond(request);
  if (reference.status !== built.status) {
    return { ...built, stderr: `${built.stderr}format-builder-driver: the statuses differ\n` };
  }
  const translation = translateSpans(
    { answer: built.stdout, source },
    { answer: reference.stdout, source: readFileSync(request[1] ?? "") },
  );
  return translation.mismatch === null
    ? { ...built, stdout: translation.answer }
    : { ...built, stderr: `${built.stderr}format-builder-driver: ${translation.mismatch}\n` };
}

if (import.meta.main) {
  const [format, ...request] = process.argv.slice(2);
  if (format === undefined) {
    write(failure(EXIT_MISUSE, "expected a format name"));
  } else {
    const file = new URL(`../examples/build-${format}.ts`, import.meta.url);
    const name = format.replaceAll(/-(\w)/g, (_, letter: string) => letter.toUpperCase());
    const builder = await formatBuilder(file, name);
    write(
      typeof builder === "function" ? builtAnswer(builder, fileURLToPath(file), request) : builder,
    );
  }
}
