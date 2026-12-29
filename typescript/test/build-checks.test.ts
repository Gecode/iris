// The builder's own checks: one per BuildError kind, each reported by
// `build()` with the call site that caused it. A port of
// rust/iris-build/tests/checks.rs, with the checks that TypeScript makes at
// run time where Rust's types rule a mistake out.
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  big,
  bigint,
  BuildError,
  charsOf,
  decimal,
  eof,
  Field,
  float,
  floatLit,
  int,
  intLit,
  library,
  lit,
  name,
  oneOf,
  over,
  p,
  range,
  raw,
  SpecBuilder,
  type BuildErrorKind,
} from "gecode-iris/build";
import { parseFrame } from "../dist/build/site.js";

/** The line of the code that calls this. */
function here(): number {
  const frame = new Error().stack?.split("\n")[2] ?? "";
  const line = parseFrame(frame)?.line;
  assert.ok(line !== undefined, frame);
  return line;
}

/** What `b.build()` throws, which must be a `BuildError`. */
function buildError(b: SpecBuilder): BuildError {
  let caught: unknown = null;
  try {
    b.build();
  } catch (error) {
    caught = error;
  }
  assert.ok(
    caught instanceof BuildError,
    caught instanceof Error ? caught.message : "build() succeeds",
  );
  return caught;
}

function kind(b: SpecBuilder): BuildErrorKind {
  return buildError(b).kind;
}

test("a statement on an outer block is a scope error", () => {
  const b = new SpecBuilder();
  b.field("r").block(() => {
    b.field("x").read(int());
  });
  assert.equal(kind(b), "scope");
});

test("a reader without its final part is a scope error", () => {
  const b = new SpecBuilder();
  b.field("x").each(1);
  assert.equal(kind(b), "scope");
});

test("a statement inside an unfinished reader is a scope error", () => {
  const b = new SpecBuilder();
  const pending = b.field("x");
  b.field("y").read(int());
  pending.read(int());
  assert.equal(kind(b), "scope");
});

test("a reader continued twice is a scope error", () => {
  const b = new SpecBuilder();
  const reader = b.field("x");
  reader.read(int());
  reader.read(int());
  const error = buildError(b);
  assert.equal(error.kind, "scope");
  assert.match(error.reason, /already continued/u);
});

test("a pattern reader without its pattern is a scope error", () => {
  const b = new SpecBuilder();
  b.field("h").pattern(() => {});
  assert.equal(kind(b), "scope");
});

test("a pattern in a block that takes none is a scope error", () => {
  const b = new SpecBuilder();
  b.pattern(p`x`);
  assert.equal(kind(b), "scope");
});

test("a handle of another builder is a provenance error", () => {
  const other = new SpecBuilder();
  const x = other.field("x").read(int());
  const b = new SpecBuilder();
  const line = here() + 1;
  b.compute("y", x.plus(1));
  const error = buildError(b);
  assert.equal(error.kind, "provenance");
  assert.equal(error.callSite?.line, line);
});

test("a declared field is not a builder handle", () => {
  const b = new SpecBuilder();
  const declared = Field.declared({
    path: ["x"],
    valueType: "int",
    depth: 0,
    presence: "required",
  });
  b.field("x").read(int());
  b.compute("y", declared.plus(1));
  assert.equal(kind(b), "provenance");
});

test("names and numbers without a spelling are printable errors", () => {
  const writes: ((b: SpecBuilder) => void)[] = [
    (b) => b.field("not a name").read(int()),
    (b) => b.field("_").read(int()),
    (b) => b.compute("x", floatLit(Number.NaN)),
    (b) => b.compute("x", floatLit(Number.POSITIVE_INFINITY)),
    (b) => b.compute("x", lit(1.5)),
    (b) => b.compute("x", lit(2 ** 60)),
    (b) => b.compute("x", intLit(2n ** 63n)),
    (b) => b.compute("x", intLit(0.5)),
    (b) => b.compute("x", big("12a")),
    (b) => b.field("x").untilBigint("0n] int\ny: [1").read(bigint()),
    (b) => b.field("x").read(decimal(0.5)),
    (b) =>
      b
        .field("x")
        .untilNumber(2 ** 60)
        .read(int()),
    (b) =>
      b
        .field("x")
        .untilNumber(2n ** 63n)
        .read(int()),
    (b) => b.field("x").read(oneOf(["a"]).asIndicesFrom(2 ** 60)),
    (b) => b.field("x").line().read(charsOf("ab").asIndicesFrom(0.5)),
    (b) => {
      b.field("rows").keyed(1, "id", 2 ** 60, (row) => {
        row.field("id").read(int());
      });
    },
    (b) => {
      const x = b.capture("x", int());
      const y = b.capture("y", int());
      b.line(p`${x}${y}`);
    },
  ];
  for (const write of writes) {
    const b = new SpecBuilder();
    write(b);
    assert.equal(kind(b), "printable", b.source());
  }
});

test("every name a method takes must be a name", () => {
  // No text can add statements to the spec.
  const uses: ((b: SpecBuilder, text: string) => void)[] = [
    (b, text) => b.check(lit(0).dynamic().ge(name(text)), "x"),
    (b, text) => b.check(lit(0).le(library(text, "max_int", "int")), "x"),
    (b, text) => b.check(lit(0).le(library("Gecode", text, "int")), "x"),
    (b, text) => {
      const xs = b.field("xs").each(2).read(int());
      b.check(
        over(xs)
          .named(text)
          .all((x) => x.gt(0)),
        "x",
      );
    },
    (b, text) => {
      const [shape] = b.field("shape").choice((c) => {
        c.token("circle", (s) => {
          s.pattern(p`circle`);
        });
      });
      b.check(shape.is(text), "x");
    },
    (b, text) => {
      const [shape] = b.field("shape").block((s) => {
        s.field("r").read(int());
      });
      b.check(shape.member(text).ge(lit(0).dynamic()), "x");
    },
    (b, text) => {
      b.field("rows").keyed(2, text, 1, (row) => {
        row.field("id").read(int());
      });
    },
  ];
  for (const [at, use] of uses.entries()) {
    for (const text of ['0 "m"\nextra: int\ncheck true', "_", "a b", ""]) {
      const b = new SpecBuilder();
      use(b, text);
      assert.equal(kind(b), "printable", `use ${at}: ${b.source()}`);
    }
    const b = new SpecBuilder();
    use(b, "id");
    try {
      b.build();
    } catch (error) {
      assert.ok(
        error instanceof BuildError && error.kind !== "printable",
        `use ${at}: ${String(error)}`,
      );
    }
  }
});

test("a shadowed name is a reference error naming both call sites", () => {
  const b = new SpecBuilder();
  const x = b.field("x").read(int());
  b.field("r").block((r) => {
    r.field("x").read(float());
    r.compute("y", x.plus(1));
  });
  const error = buildError(b);
  assert.equal(error.kind, "reference");
  assert.ok(error.otherCallSite !== null);
  assert.match(error.message, /other call site/u);
});

test("a field out of reach is a reference error", () => {
  const b = new SpecBuilder();
  const [r, i] = b.field("a").each(2).eachAs(2);
  r.read(int());
  b.compute("y", i.plus(1));
  assert.equal(kind(b), "reference");
});

test("captures must be bound exactly once", () => {
  const unbound = new SpecBuilder();
  unbound.capture("x", int());
  assert.equal(kind(unbound), "reference");
  const twice = new SpecBuilder();
  const x = twice.capture("x", int());
  twice.line(p`a ${x}`);
  twice.line(p`b ${x}`);
  assert.equal(kind(twice), "reference");
  const field = new SpecBuilder();
  const y = field.field("y").read(int());
  field.line(p`a ${y}`);
  assert.equal(kind(field), "reference");
});

test("a required field the schema leaves optional is a presence error", () => {
  const b = new SpecBuilder();
  const [, r] = b.field("shape").choice((c) => {
    const radius = c.line("circle", (s) => {
      const capture = s.capture("r", int());
      s.pattern(p`circle ${capture}`);
      return capture;
    });
    c.otherwise("other", (s) => {
      s.field("text").line().read(raw());
    });
    return radius;
  });
  const maybe: Field<"int", 0, "maybe"> = r;
  const line = here() + 1;
  b.required(maybe);
  const error = buildError(b);
  assert.equal(error.kind, "presence");
  assert.equal(error.callSite?.line, line);
});

test("a computed array given the depth of its block is a handle error", () => {
  const b = new SpecBuilder();
  const [, x] = b
    .field("xs")
    .each(2)
    .block((r) => r.field("x").read(int()));
  const line = here() + 1;
  const copy: Field<"int", 0, "required"> = b.compute("copy", x);
  assert.equal(copy.depth, 0);
  const error = buildError(b);
  assert.equal(error.kind, "handle");
  assert.match(error.message, /'copy'/u);
  assert.equal(error.callSite?.line, line);
});

test("an optional computed field given a required handle is a presence error", () => {
  const b = new SpecBuilder();
  const o = b.sections(eof(), (a) => a.arm("o", ["O"]).optional().read(int()));
  const line = here() + 1;
  const later: Field<"int", 0, "required"> = b.compute("later", o);
  assert.equal(later.presence, "required");
  const error = buildError(b);
  assert.equal(error.kind, "presence");
  assert.match(error.message, /'later'/u);
  assert.equal(error.callSite?.line, line);
});

test("a declared handle of another value type is a handle error", () => {
  const b = new SpecBuilder();
  b.field("n").read(int());
  const declared = Field.declared({
    path: ["n"],
    valueType: "float",
    depth: 0,
    presence: "maybe",
  });
  const line = here() + 1;
  b.required(declared);
  const error = buildError(b);
  assert.equal(error.kind, "handle");
  assert.equal(error.callSite?.line, line);
});

test("a required field the checks guarantee is accepted", () => {
  const b = new SpecBuilder();
  const [shape, r] = b.field("shape").choice((c) =>
    c.line("circle", (s) => {
      const capture = s.capture("r", int());
      s.pattern(p`circle ${capture}`);
      return capture;
    }),
  );
  b.check(shape.is("circle"), "a circle");
  const required = b.required(r);
  const data = b.build().read("circle 2\n", "input.txt");
  const value: number = data.get(required);
  assert.equal(value, 2);
});

test("text the language rejects is a language error with its line", () => {
  const b = new SpecBuilder();
  b.field("x").read(int());
  const line = here() + 1;
  b.field("x").read(range(0));
  const error = buildError(b);
  assert.equal(error.kind, "language");
  assert.ok(error.error !== null);
  assert.equal(error.cause, error.error);
  assert.equal(error.error.specSpan?.line, 2);
  assert.equal(error.emittedLine, "x: 0..");
  assert.equal(error.callSite?.line, line);
  assert.equal(error.text, "x: int\nx: 0..\n");
  assert.ok(error.message.startsWith(`${error.error.code}: `), error.message);
  assert.match(error.message, /\n {5}2 \| x: 0\.\.\ncall site: /u);
});

test("a handle that does not fit its own arm is a handle error", () => {
  // The other arm has the depth that the handle claims.
  const b = new SpecBuilder();
  let line = 0;
  b.field("t").choice((c) => {
    c.token("a", (s) => {
      s.pattern(p`a`);
      s.field("y").read(int());
    });
    c.token("b", (s) => {
      s.pattern(p`b`);
      const xs = s.field("xs").each(2).read(int());
      line = here() + 1;
      s.compute("y", xs, { depth: 0, presence: "maybe" });
    });
  });
  const error = buildError(b);
  assert.equal(error.kind, "handle");
  assert.equal(error.callSite?.line, line);
});
