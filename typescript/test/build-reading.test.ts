// Typed reads through the handles a builder returns: `data.get` gives each
// the type its value type, depth and presence promise. A port of
// rust/iris-build/tests/reading.rs, with the running example of
// docs/builders.md, the job shop format, compared with its conformance case.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import type { Data } from "gecode-iris";
import {
  bigint,
  chars,
  distinct,
  eof,
  Field,
  float,
  int,
  matrix,
  p,
  range,
  spec,
  SpecBuilder,
  ty,
  until,
  word,
} from "gecode-iris/build";

function read(b: SpecBuilder, input: string): Data {
  return b.build().read(input, "input.txt");
}

function throwsMismatch(run: () => unknown, detail: RegExp): void {
  assert.throws(run, (error: unknown) => {
    assert.ok(error instanceof TypeError);
    assert.match(error.message, /does not match its handle/u);
    assert.match(error.message, detail);
    return true;
  });
}

test("the opening job shop reads through typed handles", () => {
  const b = new SpecBuilder();
  const n = b.field("n").read(range(1));
  const [jobs, [steps, durations]] = b
    .field("jobs")
    .each(n)
    .line()
    .block((job) => {
      const m = job.field("m").read(range(0));
      const [, duration] = job
        .field("steps")
        .each(m)
        .block((step) => {
          step.field("machine").read(range(0).below(m));
          return step.field("duration").read(range(0));
        });
      return [m, duration] as const;
    });
  const data = read(b, "2\n2 0 4 1 3\n0\n");
  const count: number = data.get(n);
  const ms: number[] = data.get(steps);
  const times: number[][] = data.get(durations);
  assert.equal(count, 2);
  assert.deepEqual(ms, [2, 0]);
  assert.deepEqual(times, [[4, 3], []]);
  const records = data.get(jobs);
  assert.equal(records.length, 2);
  assert.equal(records[0]?.["m"], 2);
});

test("scalars of each value type", () => {
  const b = new SpecBuilder();
  const f = b.field("f").read(float());
  const w = b.field("w").read(word());
  const g = b.field("g").read(bigint());
  const n = b.field("n").read(int());
  const grid = b.field("grid").read(matrix(n, n, int()));
  const data = read(b, "1.5 abc 123456789012345678901234567890 2 1 2 3 4");
  const value: number = data.get(f);
  const text: string = data.get(w);
  const big: bigint = data.get(g, { bigint: true });
  const cells: number[][] = data.get(grid);
  assert.equal(value, 1.5);
  assert.equal(text, "abc");
  assert.equal(big, 123456789012345678901234567890n);
  assert.deepEqual(cells, [
    [1, 2],
    [3, 4],
  ]);
  assert.deepEqual(data.get(grid, { bigint: true }), [
    [1n, 2n],
    [3n, 4n],
  ]);
});

/** A choice of two shapes, each with a capture of its own. */
function shapes(
  b: SpecBuilder,
): readonly [Field<"record", 0, "required">, Field<"int", 0, "maybe">, Field<"int", 0, "maybe">] {
  const [shape, [radius, width]] = b.field("shape").choice((c) => {
    const r = c.line("circle", (s) => {
      const capture = s.capture("r", int());
      s.pattern(p`circle ${capture}`);
      return capture;
    });
    const w = c.line("square", (s) => {
      const capture = s.capture("w", int());
      s.pattern(p`square ${capture}`);
      return capture;
    });
    return [r, w] as const;
  });
  return [shape, radius, width];
}

test("a branch field is maybe and can be asserted", () => {
  const b = new SpecBuilder();
  const [shape, r, w] = shapes(b);
  b.check(shape.is("circle").or(shape.is("square")), "a shape");
  const data = read(b, "circle 3\n");
  const radius: number | undefined = data.get(r);
  assert.equal(radius, 3);
  assert.equal(data.get(w), undefined);
});

// The text that the next test builds. Each builder has the test, with the
// same text.
const SECTION_PRESENCE = `rows: [3] choice {
  line "FULL" => full {
    sections until "END" {
      cap: "CAP" int default 4
      optional name: "NAME" word
      required when cap > 4 why: "WHY" word
      many tags: "TAG" word
      weights: "W" keyed 1..2 of int default 1
      slots: "S" keyed 1..2 of int
      optional tail: after "TAIL" {
        sections until "DONE" {
          limit: "LIMIT" int default 9
        }
      }
    }
    inner: choice {
      line "DEEP" => deep {
        sections until "END" {
          level: "LEVEL" int default 2
        }
      }
      line "FLAT" => flat {}
    }
  }
  line "SHORT" => short {
    sections until "END" {
      cap: "CAP" int default 3
    }
  }
}
`;

test("a section arm in a choice arm is maybe with any modifier", () => {
  const b = new SpecBuilder();
  const [, rows] = b
    .field("rows")
    .each(3)
    .choice((c) => {
      const full = c.line("full", (s) => {
        s.pattern(p`FULL`);
        const arms = s.sections(until("END"), (a) => {
          const cap = a.arm("cap", ["CAP"]).readOr(int(), 4);
          const name = a.arm("name", ["NAME"]).optional().read(word());
          const why = a.arm("why", ["WHY"]).requiredWhen(cap.gt(4)).read(word());
          const tags = a.arm("tags", ["TAG"]).many().read(word());
          const weights = a.arm("weights", ["W"]).keyed(1, 2).readOr(int(), 1);
          const slots = a.arm("slots", ["S"]).keyed(1, 2).read(int());
          const [, limit] = a
            .arm("tail", ["TAIL"])
            .optional()
            .after((r) =>
              r.block((tail) =>
                tail.sections(until("DONE"), (parts) =>
                  parts.arm("limit", ["LIMIT"]).readOr(int(), 9),
                ),
              ),
            );
          return { cap, name, why, tags, weights, slots, limit };
        });
        const [, level] = s.field("inner").choice((inner) => {
          const deep = inner.line("deep", (d) => {
            d.pattern(p`DEEP`);
            return d.sections(until("END"), (a) => a.arm("level", ["LEVEL"]).readOr(int(), 2));
          });
          inner.line("flat", (f) => {
            f.pattern(p`FLAT`);
          });
          return deep;
        });
        return { ...arms, level };
      });
      c.line("short", (s) => {
        s.pattern(p`SHORT`);
        s.sections(until("END"), (a) => a.arm("cap", ["CAP"]).readOr(int(), 3));
      });
      return full;
    });
  // Every arm of `rows` has a cap.
  const cap = b.required(rows.cap);
  assert.equal(b.source(), SECTION_PRESENCE);
  const data = read(
    b,
    "FULL\nCAP 5\nWHY big\nTAG a\nW 2 7\nS 1 8\nTAIL\nDONE\nEND\nDEEP\nEND\n" +
      "SHORT\nEND\nFULL\nEND\nFLAT\n",
  );
  assert.deepEqual(data.get(cap), [5, 3, 4]);
  assert.deepEqual(data.get(rows.name), [null, null, null]);
  assert.deepEqual(data.get(rows.why), ["big", null, null]);
  assert.deepEqual(data.get(rows.tags), [["a"], null, []]);
  assert.deepEqual(data.get(rows.weights), [[1, 7], null, [1, 1]]);
  assert.deepEqual(data.get(rows.slots), [[8, null], null, [null, null]]);
  assert.deepEqual(data.get(rows.limit), [9, null, null]);
  assert.deepEqual(data.get(rows.level), [2, null, null]);
});

test("computed fields read through the handles their shapes give", () => {
  const b = new SpecBuilder();
  const [, x] = b
    .field("xs")
    .each(2)
    .block((r) => r.field("x").read(int()));
  const o = b.sections(eof(), (a) => a.arm("o", ["O"]).optional().read(int()));
  const copy = b.compute("copy", x, { depth: 1, presence: "required" });
  const later = b.compute("later", o, { depth: 0, presence: "maybe" });
  assert.equal(
    b.source(),
    'xs: [2] {\n  x: int\n}\nsections until eof {\n  optional o: "O" int\n}\ncopy = xs.x\nlater = o\n',
  );
  const both = read(b, "1 2\nO 7\n");
  const copied: number[] = both.get(copy);
  const value: number | undefined = both.get(later);
  assert.deepEqual(copied, [1, 2]);
  assert.equal(value, 7);
  assert.equal(read(b, "1 2\n").get(later), undefined);
});

test("a named type with arrays reads through a handle of their depth", () => {
  const b = new SpecBuilder();
  const row = b.defineType("Row", (r) => r.each(2).read(int()));
  const [, cells] = b
    .field("rows")
    .each(2)
    .block((r) => r.field("cells").read(ty(row)));
  const typed: Field<"int", 2, "required"> = cells;
  assert.deepEqual(read(b, "1 2\n3 4\n").get(typed), [
    [1, 2],
    [3, 4],
  ]);
});

test("a field of some arms reads through a handle that fits each of them", () => {
  const b = new SpecBuilder();
  const [, r, w] = shapes(b);
  const data = read(b, "square 4\n");
  assert.equal(data.get(r), undefined);
  assert.equal(data.get(w), 4);
  const required = Field.declared({
    path: ["shape", "r"],
    valueType: "int",
    depth: 0,
    presence: "required",
  });
  throwsMismatch(() => data.get(required), /can leave it absent/u);
  const asFloat = Field.declared({
    path: ["shape", "r"],
    valueType: "float",
    depth: 0,
    presence: "maybe",
  });
  throwsMismatch(() => data.get(asFloat), /holds/u);
});

test("arms that give a field different value types read through a dynamic handle", () => {
  const b = new SpecBuilder();
  const [, [ofA, ofB]] = b.field("t").choice((c) => {
    const first = c.token("a", (s) => {
      s.pattern(p`a`);
      const y = s.field("y").read(int());
      // The handle keeps the type of its own arm in expressions.
      s.check(y.gt(0), "positive");
      return y;
    });
    const second = c.token("b", (s) => {
      s.pattern(p`b`);
      const y = s.field("y").read(float());
      s.check(y.gt(0), "positive");
      return y;
    });
    return [first, second] as const;
  });
  assert.equal(
    b.source(),
    't: choice {\n  "a" => a {\n    y: int\n    check y > 0 "positive"\n  }\n' +
      '  "b" => b {\n    y: float\n    check y > 0.0 "positive"\n  }\n}\n',
  );
  const first = read(b, "a 3");
  const second = read(b, "b 2.5");
  for (const y of [ofA.dynamic(), ofB.dynamic()]) {
    assert.equal(first.get(y), 3);
    assert.equal(second.get(y), 2.5);
  }
  // Neither static type holds for both arms.
  throwsMismatch(() => first.get(ofA), /float values/u);
  throwsMismatch(() => second.get(ofB), /int values/u);
});

test("arms that give a field different depths read through a handle of any depth", () => {
  const b = new SpecBuilder();
  const [, [ofA, ofB]] = b
    .field("t")
    .each(2)
    .choice((c) => {
      const first = c.token("a", (s) => {
        s.pattern(p`a`);
        return s.field("y").read(int());
      });
      const second = c.token("b", (s) => {
        s.pattern(p`b`);
        return s.field("y").each(2).read(int());
      });
      return [first, second] as const;
    });
  const data = read(b, "b 5 6 a 3");
  for (const y of [ofA.anyDepth(), ofB.anyDepth()]) {
    assert.deepEqual(data.get(y), [[5, 6], 3]);
  }
  throwsMismatch(() => data.get(ofA), /depth/u);
});

test("a field below a record of one arm is absent where the other arm has a value", () => {
  const b = new SpecBuilder();
  const [, [y, z]] = b.field("t").choice((c) => {
    c.token("a", (s) => {
      s.pattern(p`a`);
      s.field("y").read(int());
    });
    return c.token("b", (s) => {
      s.pattern(p`b`);
      return s.field("y").block((r) => r.field("z").read(int()));
    });
  });
  const first = read(b, "a 3");
  const second = read(b, "b 4");
  assert.equal(first.get(z), undefined);
  assert.equal(second.get(z), 4);
  assert.equal(first.get(y.dynamic()), 3);
  assert.deepEqual(second.get(y.dynamic()), { z: 4 });
});

test("a field of an arm that a check rules out builds and reads", () => {
  const b = new SpecBuilder();
  const [t, y] = b.field("t").choice((c) => {
    c.token("a", (s) => {
      s.pattern(p`a`);
      s.field("y").read(float());
    });
    return c.token("b", (s) => {
      s.pattern(p`b`);
      return s.field("y").read(int());
    });
  });
  b.check(t.is("b"), "only b");
  const data = read(b, "b 4");
  assert.equal(data.get(b.required(y)), 4);
});

test("a mismatched handle is an access error", () => {
  const b = new SpecBuilder();
  const n = b.field("n").read(int());
  b.field("xs").each(n).read(int());
  const data = read(b, "2 5 6");
  throwsMismatch(
    () => data.get({ path: ["n"], valueType: "float", depth: 0, presence: "required" }),
    /holds/u,
  );
  throwsMismatch(
    () => data.get({ path: ["xs"], valueType: "int", depth: 0, presence: "required" }),
    /depth/u,
  );
  throwsMismatch(
    () => data.get({ path: ["n"], valueType: "string", depth: 0, presence: "required" }),
    /holds/u,
  );
  assert.deepEqual(
    data.get({ path: ["xs"], valueType: "dyn", depth: null, presence: "required" }),
    [5, 6],
  );
  const declared: number[] = data.get({
    path: ["xs"],
    valueType: "int",
    depth: 1,
    presence: "required",
  });
  assert.deepEqual(declared, [5, 6]);
});

test("let locals are absent from the result", () => {
  const b = new SpecBuilder();
  const n = b.field("n").read(int());
  const twice = b.let("twice", n.times(2));
  const more = b.compute("more", twice.plus(1));
  const built = b.build();
  assert.deepEqual(
    built.schema.fields.map(([fieldName]) => fieldName),
    ["n", "more"],
  );
  assert.equal(built.read("4").get(more), 9);
  assert.deepEqual(built.read("4").toObject(), { n: 4, more: 9 });
});

test("a discarded arm reads its section and keeps nothing", () => {
  const b = new SpecBuilder();
  const size = b.sections(eof(), (a) => {
    a.discard(["TYPE"]).read(word());
    a.discard(["NOTE"]).many().read(word());
    a.discard(["W"]).readOr(int(), 0);
    a.discard(["BOX"])
      .optional()
      .block((s) => {
        s.field("w").read(int());
      });
    return a.arm("size", ["SIZE"]).read(int());
  });
  assert.equal(
    b.source(),
    'sections until eof {\n  _: "TYPE" word\n  many _: "NOTE" word\n  _: "W" int default 0\n  optional _: "BOX" {\n    w: int\n  }\n  size: "SIZE" int\n}\n',
  );
  const data = read(b, "TYPE x\nNOTE a\nNOTE b\nBOX 3\nSIZE 4\n");
  assert.equal(data.get(size), 4);
  assert.deepEqual(
    data.schema.fields.map(([fieldName]) => fieldName),
    ["size"],
  );
});

test("arms that read the rest of the label line give their handles", () => {
  const b = new SpecBuilder();
  const [size, w, slot, row] = b.sections(eof(), (a) => {
    const sizes = a.arm("size", ["SIZE"]).inline((r) => r.each(2).read(int()));
    const [, widths] = a
      .arm("boxes", ["BOX"])
      .many()
      .inline((r) => r.open().block((s) => s.field("w").read(int())));
    a.discard(["SKIP"]).inline((r) => r.each(2).read(int()));
    a.discard(["OLD"]).keyed(1, 2).read(int());
    const slots = a.arm("slot", ["SLOT"]).keyed(1, 2).read(chars());
    const rows = a
      .arm("row", ["ROW"])
      .keyed(1, 2)
      .inline((r) => r.each(2).read(int()));
    return [sizes, widths, slots, rows] as const;
  });
  const data = read(b, "SIZE 3 4\nBOX 1 2\nBOX\nSKIP 1 2\nOLD 1 5\nSLOT 2 ab\nROW 1 7 8\n");
  assert.deepEqual(data.get(size), [3, 4]);
  assert.deepEqual(data.get(w), [[1, 2], []]);
  assert.deepEqual(data.get(slot), [null, [" ", "a", "b"]]);
  assert.deepEqual(data.get(row), [[7, 8], null]);
});

test("spec() returns the built spec with the handles its body gives", () => {
  const [built, { n, xs }] = spec((b) => {
    const count = b.field("n").read(int());
    return { n: count, xs: b.field("xs").each(count).read(int()) };
  });
  const data = built.read("2 5 6");
  assert.equal(data.get(n), 2);
  assert.deepEqual(data.get(xs), [5, 6]);
});

const JOBSHOP_CASE = new URL(
  "../../conformance/cases/1.0/spec-examples/formats--format-jobshop/",
  import.meta.url,
);

/** The running example of docs/builders.md: the job shop format of the Specification. */
test("the job shop format prints and reads as its conformance case", () => {
  const b = new SpecBuilder();
  b.comment("#", "+++");
  b.ignoreBlankLines();
  const handles = b.instances((i) => {
    const nJobs = i.capture("n_jobs", range(1));
    const nMachines = i.capture("n_machines", range(1));
    const name = i.sections(until(p`${nJobs} ${nMachines}`), { skipOther: true }, (a) =>
      a.arm("name", ["instance"]).optional().read(word()),
    );
    const [, [machines, durations]] = i
      .field("jobs")
      .each(nJobs)
      .line()
      .block((job) => {
        const [, steps] = job
          .field("steps")
          .each(nMachines)
          .block((step) => {
            return [
              step.field("machine").read(range(0).below(nMachines)),
              step.field("duration").read(range(0)),
            ] as const;
          });
        job.check(distinct(steps[0]), "a job uses a machine twice");
        return steps;
      });
    i.key(name);
    return { name, nJobs, nMachines, machine: machines, duration: durations };
  });
  const expected = readFileSync(new URL("spec.iris", JOBSHOP_CASE), "utf8");
  assert.equal(b.source(), expected);
  const built = b.build();
  const input = readFileSync(new URL("input.bin", JOBSHOP_CASE));
  const data = built.read(input, "input.bin");
  const expectedData: unknown = JSON.parse(
    readFileSync(new URL("expected.json", JOBSHOP_CASE), "utf8"),
  ).data;
  assert.deepEqual(data.toObject(), expectedData);
  const name: string | undefined = data.get(handles.name);
  const jobs: number = data.get(handles.nJobs);
  const machines: number = data.get(handles.nMachines);
  const machine: number[][] = data.get(handles.machine);
  const duration: number[][] = data.get(handles.duration);
  assert.deepEqual(
    { name, jobs, machines, machine, duration },
    {
      name: undefined,
      jobs: 3,
      machines: 3,
      machine: [
        [0, 2, 1],
        [1, 0, 2],
        [2, 1, 0],
      ],
      duration: [
        [3, 2, 4],
        [2, 1, 3],
        [4, 3, 2],
      ],
    },
  );
});
