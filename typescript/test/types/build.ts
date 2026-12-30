// Type tests for the spec builder's declarations, checked by `npm run
// test:types` and never run. Each @ts-expect-error line must report an error.
import type { BigIntValue, Data, ModuleSource, RecordValue, Value } from "gecode-iris";
import {
  eof,
  float,
  floatLit,
  intLit,
  int,
  lit,
  matrix,
  oneOf,
  p,
  range,
  raw,
  spec,
  SpecBuilder,
  sum,
  ty,
  until,
  word,
  bigint,
  big,
  chars,
  type BuildError,
  type BuildErrorKind,
  type Expr,
  type Field,
  type Handle,
  type Index,
  type Local,
  type Param,
  type Scope,
  type ViewOf,
} from "gecode-iris/build";
import { spec as inlineSpec } from "gecode-iris/build/inline";
import { initialize, spec as manualSpec } from "gecode-iris/build/manual";

/** True when `T` is `any`. */
type IsAny<T> = 0 extends 1 & T ? true : false;

/**
 * True when each of `A` and `B` is assignable to the other and neither is
 * `any` unless both are, since `any` is assignable both ways to every type.
 */
type Equal<A, B> =
  IsAny<A> extends IsAny<B> ? ([A] extends [B] ? ([B] extends [A] ? true : false) : false) : false;

/** Compiles only when `A` and `B` are the same type. */
function same<A, B>(check: Equal<A, B>): void {
  void check;
}

/** `same` itself tells `any` and union members apart from the type. */
export function sameIsStrict(): void {
  // @ts-expect-error `any` is not `number`.
  same<any, number>(true);
  // @ts-expect-error `number | undefined` is not `number`.
  same<number | undefined, number>(true);
  same<number, number>(true);
}

/** The handles of the opening job shop, and what `data.get` gives for each. */
export function jobshop(data: Data): void {
  const b = new SpecBuilder();
  const n = b.field("n").read(range(1));
  const [jobs, [m, machine, duration]] = b
    .field("jobs")
    .each(n)
    .line()
    .block((job) => {
      same<typeof job, Scope<1, "required">>(true);
      const count = job.field("m").read(range(0));
      const [, cells] = job
        .field("steps")
        .each(count)
        .block(
          (step) =>
            [
              step.field("machine").read(range(0).below(count)),
              step.field("duration").read(range(0)),
            ] as const,
        );
      return [count, ...cells] as const;
    });
  same<typeof n, Field<"int", 0, "required">>(true);
  same<typeof jobs, Field<"record", 1, "required">>(true);
  same<typeof m, Field<"int", 1, "required">>(true);
  same<typeof machine, Field<"int", 2, "required">>(true);
  same<typeof duration, Field<"int", 2, "required">>(true);
  same<ViewOf<typeof n>, number>(true);
  same<ViewOf<typeof jobs>, RecordValue[]>(true);
  same<ViewOf<typeof duration>, number[][]>(true);
  const exact: bigint[][] = data.get(duration, { bigint: true });
  const plain: number[][] = data.get(duration);
  // @ts-expect-error -- a required handle has no absent positions
  same<ViewOf<typeof m>, (number | null)[]>(true);
  void [exact, plain];
}

/** Value types, depths and presence of each kind of statement. */
export function shapes(): void {
  const b = new SpecBuilder();
  same<ReturnType<typeof b.field>, ReturnType<Scope<0, "required">["field"]>>(true);
  const f = b.field("f").read(float());
  same<typeof f, Field<"float", 0, "required">>(true);
  const w = b.field("w").read(word());
  same<typeof w, Field<"string", 0, "required">>(true);
  const g = b.field("g").read(bigint());
  same<typeof g, Field<"bigint", 0, "required">>(true);
  same<ViewOf<typeof g>, number>(true);
  const label = b.field("label").read(oneOf(["a", "b"]).asIndicesFrom(1));
  same<typeof label, Field<"int", 0, "required">>(true);
  const grid = b.field("grid").read(matrix(2, 2, float()));
  same<typeof grid, Field<"floatMatrix", 0, "required">>(true);
  same<ViewOf<typeof grid>, number[][]>(true);
  const letters = b.field("letters").line().read(chars());
  same<typeof letters, Field<"string", 1, "required">>(true);
  const discarded = b.discard().read(int());
  same<typeof discarded, undefined>(true);
  const [r, i] = b.field("r").each(2).eachAs(3);
  same<typeof i, Index>(true);
  same<ReturnType<typeof r.read<"int", 0>>, Field<"int", 2, "required">>(true);
  r.read(int());
  const deep = b.field("deep").each(1).each(1).each(1).each(1).each(1).each(1).each(1).each(1);
  same<ReturnType<typeof deep.read<"int", 0>>, Field<"int", 8, "required">>(true);
  const open = deep.each(1).read(int());
  same<typeof open, Field<"int", null, "required">>(true);
  same<ViewOf<typeof open>, Value>(true);
  const row = b.defineType("Row", (read) => read.each(2).read(int()));
  const rows = b.field("rows").each(2).read(ty(row));
  same<typeof rows, Field<"int", 2, "required">>(true);
  const [shape, radius] = b.field("shape").choice((c) =>
    c.line("circle", (s) => {
      same<typeof s, Scope<0, "maybe">>(true);
      const capture = s.capture("r", int());
      s.pattern(p`circle ${capture}`);
      return capture;
    }),
  );
  same<typeof shape, Field<"record", 0, "required">>(true);
  same<typeof radius, Field<"int", 0, "maybe">>(true);
  same<ViewOf<typeof radius>, number | undefined>(true);
  same<ReturnType<typeof radius.dynamic>, Field<"dyn", 0, "maybe">>(true);
  same<ReturnType<typeof radius.anyDepth>, Field<"int", null, "maybe">>(true);
  // A default makes a section arm as present as the block of the sections.
  b.field("block").choice((c) =>
    c.line("full", (s) => {
      s.pattern(p`FULL`);
      s.sections(until("END"), (a) => {
        const cap = a.arm("cap", ["CAP"]).readOr(int(), 4);
        same<typeof cap, Field<"int", 0, "maybe">>(true);
        const weights = a.arm("weights", ["W"]).keyed(1, 2).readOr(int(), 1);
        same<typeof weights, Field<"int", 1, "maybe">>(true);
      });
    }),
  );
  const required = b.required(radius);
  same<typeof required, Field<"int", 0, "required">>(true);
  // @ts-expect-error -- `required` takes a maybe handle
  b.required(required);
  const arms = b.sections(eof(), (a) => {
    const size = a.arm("size", ["SIZE"]).optional().read(int());
    const notes = a.arm("note", ["NOTE"]).many().read(word());
    const weight = a.arm("w", ["W"]).readOr(int(), 0);
    const slots = a.arm("slot", ["SLOT"]).keyed(1, 3).read(int());
    const full = a.arm("full", ["FULL"]).keyed(1, 3).readOr(int(), 7);
    const tail = a.arm("tail", ["TAIL"]).after((read) => read.line().read(raw()));
    a.discard(["X"]).read(int());
    const armRow = a.arm("row", ["ROW"]).inline((read) => read.each(2).read(int()));
    const armRows = a
      .arm("rows", ["ROWS"])
      .keyed(1, 3)
      .inline((read) => read.each(2).read(int()));
    const armGrid = a.arm("grid", ["GRID"]).keyed(1, 3).read(chars());
    const nothing = a
      .discard(["Y"])
      .keyed(1, 3)
      .inline((read) => read.each(2).read(int()));
    same<typeof nothing, undefined>(true);
    return { size, notes, weight, slots, full, tail, armRow, armRows, armGrid };
  });
  same<typeof arms.armRow, Field<"int", 1, "required">>(true);
  same<typeof arms.armRows, Field<"int", 2, "maybe">>(true);
  same<typeof arms.armGrid, Field<"string", 2, "maybe">>(true);
  same<typeof arms.size, Field<"int", 0, "maybe">>(true);
  same<typeof arms.notes, Field<"string", 1, "required">>(true);
  same<typeof arms.weight, Field<"int", 0, "required">>(true);
  same<typeof arms.slots, Field<"int", 1, "maybe">>(true);
  same<ViewOf<typeof arms.slots>, (number | null)[] | undefined>(true);
  same<typeof arms.full, Field<"int", 1, "required">>(true);
  same<typeof arms.tail, Field<"string", 0, "required">>(true);
  const copy = b.compute("copy", rows, { depth: 2, presence: "required" });
  same<typeof copy, Field<"int", 2, "required">>(true);
  const later = b.compute("later", arms.size);
  same<typeof later, Field<"int", 0, "required">>(true);
  const local = b.let("twice", f.times(2));
  same<typeof local, Local<"float">>(true);
  const k = b.param("k", int());
  same<typeof k, Param<"int">>(true);
  const scale = b.paramOr("scale", float(), 1.5);
  same<typeof scale, Param<"float">>(true);
  b.instances((block) => {
    block.count(k);
    block.key(block.field("id").read(word()));
  });
}

/** Expressions are typed by their value type. */
export function expressions(): void {
  const b = new SpecBuilder();
  const x = b.field("x").read(int());
  const f = b.field("f").read(float());
  const s = b.field("s").read(word());
  const g = b.field("g").read(bigint());
  const xs = b.field("xs").each(x).read(int());
  same<ReturnType<typeof x.plus>, Expr<"int">>(true);
  same<ReturnType<typeof x.lt>, Expr<"bool">>(true);
  same<ReturnType<typeof sum<"int">>, Expr<"int">>(true);
  const fine: Expr<"bool"> = x.plus(1).lt(xs.at(0)).and(s.eq("a")).or(f.ge(1.5));
  const exact: Expr<"bigint"> = g.plus(big(1n)).plus(2n);
  const scaled: Expr<"float"> = floatLit(2).times(f);
  const lowest: Expr<"int"> = intLit(-9223372036854775808n);
  const loose: Expr<"bool"> = x.dynamic().eq(lit("a").dynamic());
  b.check(fine, "fine");
  b.check(true, "literal");
  // @ts-expect-error -- an int is never compared with a string
  x.lt(s);
  // @ts-expect-error -- an int is never compared with a string literal
  x.eq("a");
  // @ts-expect-error -- strings have no sum
  s.plus("b");
  // @ts-expect-error -- floats have no remainder
  f.rem(2);
  // @ts-expect-error -- bigints mix with bigints only
  g.plus(x);
  // @ts-expect-error -- `and` takes booleans
  x.and(true);
  // @ts-expect-error -- a check takes a condition
  b.check(x, "not a condition");
  // @ts-expect-error -- a range of ints has int ends
  range("a");
  // @ts-expect-error -- matrices hold numbers
  matrix(2, 2, word());
  // @ts-expect-error -- `subtract` applies to ints
  float().subtract(1);
  // @ts-expect-error -- a field is named by a string
  b.field(1);
  void [exact, scaled, lowest, loose];
}

/** `spec()` gives the spec and the handles, from every entry point. */
export async function entryPoints(data: Data, source: ModuleSource): Promise<void> {
  const [built, { n }] = spec((b) => ({ n: b.field("n").read(int()) }));
  const value: number = built.read("1").get(n);
  const [, inline] = inlineSpec((b) => b.field("n").read(int()));
  same<typeof inline, Field<"int", 0, "required">>(true);
  await initialize(source);
  const [, manual] = manualSpec((b) => b.field("n").read(word()));
  const text: string = data.get(manual);
  const kind: BuildErrorKind = "presence";
  const failure: BuildError | undefined = undefined;
  // @ts-expect-error -- `kind` is one of the documented kinds
  const unknown: BuildErrorKind = "type";
  const handle: Handle<"int", 0, "required"> = n;
  const exactValue: BigIntValue = data.get(["n"], { bigint: true });
  void [value, text, kind, failure, unknown, handle, exactValue];
}
