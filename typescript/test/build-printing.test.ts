// The printed text of every production, with parentheses only where
// precedence needs them. A port of rust/iris-build/tests/printing.rs and
// determinism.rs: each expected text is the Rust test's, which checks it with
// `iris fmt`, and every builder here also builds.
import assert from "node:assert/strict";
import { test } from "node:test";
import { Library } from "gecode-iris";
import {
  big,
  bigint,
  bigintRange,
  ceil,
  chars,
  charsOf,
  decimal,
  discardCapture,
  distinct,
  eof,
  flatten,
  float,
  floatLit,
  floatRange,
  floor,
  int,
  intLit,
  layouts,
  library,
  lit,
  matrix,
  max,
  min,
  name,
  oneOf,
  over,
  p,
  present,
  range,
  raw,
  rest,
  round,
  size,
  sum,
  ty,
  until,
  word,
  SpecBuilder,
  type HandleDepth,
  type Presence,
  type Scope,
} from "gecode-iris/build";

function assertPrints(write: (b: SpecBuilder) => void, expected: string): void {
  const b = new SpecBuilder();
  write(b);
  assert.equal(b.source(), expected);
  b.build();
}

test("the opening job shop", () => {
  assertPrints(
    (b) => {
      const n = b.field("n").read(range(1));
      b.field("jobs")
        .each(n)
        .line()
        .block((job) => {
          const m = job.field("m").read(range(0));
          const [, machine] = job
            .field("steps")
            .each(m)
            .block((step) => {
              const used = step.field("machine").read(range(0).below(m));
              step.field("duration").read(range(0));
              return used;
            });
          job.check(distinct(machine), "machine used twice");
        });
    },
    `n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
`,
  );
});

test("settings and parameters", () => {
  assertPrints(
    (b) => {
      b.format("demo").comment("#", "%").stop("EOF").ignoreBlankLines().separators(",;");
      const k = b.param("k", int());
      const scale = b.paramOr("scale", float(), 1.5);
      const x = b.field("x").read(range(0).to(k));
      b.compute("y", floatLit(2).times(scale));
      b.check(x.le(k), "too big");
    },
    `format "demo"
comment "#" "%"
stop "EOF"
ignore blank lines
separators ",;"
param k: int
param scale: float = 1.5
x: 0..k
y = 2.0 * scale
check x <= k "too big"
`,
  );
});

test("scalars", () => {
  assertPrints(
    (b) => {
      b.field("a").read(int().subtract(1));
      b.field("b").read(range().below(5));
      b.field("c").read(range().to(5));
      b.field("d").read(range(-3).below(3));
      b.field("e").read(bigint());
      b.field("f").read(decimal(2));
      b.field("g").read(decimal(2).le(500));
      b.field("h").read(decimal(1).within(range(0).below(10)));
      b.field("i").read(word());
      b.field("j").read(oneOf(["a", "b"]));
      b.field("k").read(oneOf(["x", "y"]).asIndicesFrom(1));
      b.field("l").line().read(rest());
    },
    `a: int subtract 1
b: ..<5
c: ..5
d: -3..<3
e: bigint
f: decimal places 2
g: decimal places 2 <= 500
h: decimal places 1 in 0..<10
i: word
j: one of "a" | "b"
k: one of "x" | "y" as indices from 1
l: line rest
`,
  );
});

test("ranges read the type of their ends", () => {
  assertPrints(
    (b) => {
      const lo = b.field("lo").read(float());
      b.field("x").read(floatRange(lo).to(1.5));
      b.field("y").read(floatRange().below(0));
      b.field("z").read(bigintRange(1n).below(9n));
    },
    `lo: float
x: lo..1.5
y: ..<0.0
z: 1n..<9n
`,
  );
});

test("arrays and their prefixes", () => {
  assertPrints(
    (b) => {
      const n = b.field("n").read(int());
      const [r, i] = b.field("a").each(n).eachAs(n);
      r.read(range(0).to(i));
      b.field("b").count(range(0)).read(int());
      b.field("c").open().line().read(raw());
      b.field("d").untilBlank().line().read(raw());
      b.field("e").untilBlankOrEof().line().read(raw());
      b.field("f").until("END").read(word());
      b.field("g").untilNumber(-1).read(int());
      b.field("h").untilBigint("0").read(bigint());
      b.field("k").line().read(chars());
      b.field("l").line().read(charsOf("ab").asIndicesFrom(0));
    },
    `n: int
a: [n] [n as i] 0..i
b: [0..] int
c: [] line raw
d: [until blank] line raw
e: [until blank or eof] line raw
f: [until "END"] word
g: [until -1] int
h: [until 0n] bigint
k: line chars
l: line chars "ab" as indices from 0
`,
  );
});

test("matrices and layouts", () => {
  assertPrints(
    (b) => {
      const n = b.field("n").read(int());
      b.field("a").read(matrix(n, n, int()));
      b.field("b").read(matrix(n, 2, float()).strict());
      b.field("c").read(matrix(n, n, int()).wrapped());
      const layout = b.field("layout").read(
        layouts([
          ["FULL", "full"],
          ["LOWER_ROW", "lower diagonal by rows"],
        ]),
      );
      b.field("d").read(matrix(n, n, int()).layout(layout));
    },
    `n: int
a: matrix[n, n] int
b: matrix[n, 2] float strict
c: matrix[n, n] int wrapped
layout: layouts {
  "FULL" => full
  "LOWER_ROW" => lower diagonal by rows
}
d: matrix[n, n] int layout layout
`,
  );
});

test("line statements and patterns", () => {
  assertPrints(
    (b) => {
      b.expect("p");
      b.skipBlankLines();
      const vars = b.capture("vars", range(0));
      const clauses = b.capture("clauses", range(0));
      b.line(p`p cnf ${vars} ${clauses}`);
      const t = b.capture("t", int());
      b.line(p`size=${discardCapture(int())}x${t} {literal} ...`);
      b.lineBlock((l) => {
        l.expect("q");
        l.field("w").read(int());
      });
      b.lineOf("*");
      b.field("h").pattern((h) => {
        const a = h.capture("a", int());
        h.pattern(p`a=${a}`);
      });
    },
    `expect "p"
skip blank lines
line "p cnf {vars:0..} {clauses:0..}"
line "size={_:int}x{t:int} {{literal}} ..."
line {
  expect "q"
  w: int
}
line of "*"
h: line "a={a:int}"
`,
  );
});

test("a capture reader is escaped inside its pattern", () => {
  assertPrints(
    (b) => {
      const x = b.capture("x", oneOf(["a", "b\\c"]));
      b.line(p`${x} "${discardCapture(oneOf(["q"]))}`);
    },
    String.raw`line "{x:one of \"a\" | \"b\\\\c\"} \"{_:one of \"q\"}"` + "\n",
  );
});

test("types, blocks and conditionals", () => {
  assertPrints(
    (b) => {
      const sized = b.defineType("Size", (r) => r.read(range(1).below(37)));
      const row = b.defineType("Row", (r) => r.each(3).read(int()));
      const flag = b.field("flag").read(sized.scalar());
      b.field("r").read(ty(row));
      b.field("empty").block(() => {});
      b.discard().read(int());
      b.field("v").if(
        flag.gt(3),
        (then) =>
          then.block((s) => {
            s.field("z").read(word());
          })[0],
        (otherwise) =>
          otherwise.block((s) => {
            s.field("z").read(word());
          })[0],
      );
    },
    `type Size = 1..<37
type Row = [3] int
flag: Size
r: Row
empty: {}
_: int
v: if flag > 3 then {
  z: word
} else {
  z: word
}
`,
  );
});

test("reader ints take bigints beyond the safe integers", () => {
  assertPrints(
    (b) => {
      b.field("g")
        .untilNumber(-(2n ** 63n))
        .read(int());
      b.field("k").read(oneOf(["x", "y"]).asIndicesFrom(2n ** 53n + 1n));
      b.field("l")
        .line()
        .read(charsOf("ab").asIndicesFrom(2n ** 53n + 1n));
      const n = b.field("n").read(int());
      b.field("rows").keyed(n, "id", 2n ** 53n + 1n, (row) => {
        row.field("id").read(int());
      });
    },
    `g: [until -9223372036854775808] int
k: one of "x" | "y" as indices from 9007199254740993
l: line chars "ab" as indices from 9007199254740993
n: int
rows: keyed n by id from 9007199254740993 line {
  id: int
}
`,
  );
});

test("keyed rows and choices", () => {
  assertPrints(
    (b) => {
      const n = b.field("n").read(int());
      b.field("rows").keyed(n, "id", 1, (row) => {
        row.field("id").read(int());
        row.field("value").read(int());
      });
      b.field("shape").choice((c) => {
        c.line("circle", (s) => {
          s.pattern(p`circle`);
          s.field("r").read(float());
        });
        c.line("box", (s) => {
          const w = s.capture("w", int());
          s.pattern(p`box ${w}`);
        });
        c.otherwise("other", (s) => {
          s.field("text").line().read(raw());
        });
      });
    },
    `n: int
rows: keyed n by id from 1 line {
  id: int
  value: int
}
shape: choice {
  line "circle" => circle {
    r: float
  }
  line "box {w:int}" => box {}
  otherwise => other {
    text: line raw
  }
}
`,
  );
});

test("sections and their arms", () => {
  assertPrints(
    (b) => {
      const n = b.field("n").read(int());
      b.sections(until("END"), { skipOther: true }, (a) => {
        a.arm("name", ["NAME"]).read(rest());
        a.arm("size", ["SIZE", "DIM"]).optional().read(int());
        a.arm("note", ["NOTE"]).many().read(rest());
        a.arm("w", ["W"]).readOr(int(), 0);
        a.arm("data", ["DATA"])
          .requiredWhen(n.gt(0))
          .block((d) => {
            d.field("values").each(n).read(int());
          });
        a.arm("tail", ["TAIL"]).after((r) => r.line().read(raw()));
        a.arm("slot", ["SLOT"]).keyed(1, n).read(int());
        a.arm("full", ["FULL"]).keyed(1, n).readOr(int(), 7);
      });
    },
    `n: int
sections until "END" skip other {
  name: "NAME" rest
  optional size: "SIZE" | "DIM" int
  many note: "NOTE" rest
  w: "W" int default 0
  required when n > 0 data: "DATA" {
    values: [n] int
  }
  tail: after "TAIL" line raw
  slot: "SLOT" keyed 1..n of int
  full: "FULL" keyed 1..n of int default 7
}
`,
  );
});

test("arms that read the rest of the label line", () => {
  assertPrints(
    (b) => {
      const pair = b.defineType("Pair", (r) => r.each(2).read(int()));
      b.sections(eof(), (a) => {
        a.arm("size", ["SIZE"]).inline((r) => r.each(2).read(int()));
        a.arm("boxes", ["BOX"])
          .many()
          .inline((r) => r.open().block((s) => s.field("w").read(int())));
        a.arm("move", ["MOVE"])
          .optional()
          .inline((r) =>
            r.choice((c) => {
              c.token("go", (s) => {
                s.pattern(p`go`);
              });
            }),
          );
        a.arm("grid", ["GRID"]).read(matrix(1, 2, int()));
        a.arm("title", ["TITLE"]).read(raw());
        a.arm("slot", ["SLOT"]).keyed(1, 2).read(ty(pair));
        a.arm("row", ["ROW"])
          .keyed(1, 2)
          .inline((r) => r.each(2).read(int()));
        a.discard(["SKIP"]).inline((r) => r.each(2).read(int()));
        a.discard(["NOTE"])
          .many()
          .after((r) => r.line().read(rest()));
        a.discard(["OLD"]).keyed(1, 2).read(int());
        a.discard(["OLDER"]).keyed(1, 2).readOr(int(), 0);
        a.discard(["OLDEST"])
          .keyed(1, 2)
          .inline((r) => r.each(2).read(int()));
        a.discard(["LAST"])
          .keyed(1, 2)
          .block((s) => s.field("x").read(int()));
      });
    },
    `type Pair = [2] int
sections until eof {
  size: "SIZE" [2] int
  many boxes: "BOX" [] {
    w: int
  }
  optional move: "MOVE" choice {
    "go" => go {}
  }
  grid: "GRID" matrix[1, 2] int
  title: "TITLE" raw
  slot: "SLOT" keyed 1..2 of Pair
  row: "ROW" keyed 1..2 of [2] int
  _: "SKIP" [2] int
  many _: after "NOTE" line rest
  _: "OLD" keyed 1..2 of int
  _: "OLDER" keyed 1..2 of int default 0
  _: "OLDEST" keyed 1..2 of [2] int
  _: "LAST" keyed 1..2 of {
    x: int
  }
}
`,
  );
});

test("sections until the end of the input", () => {
  assertPrints(
    (b) => {
      b.sections(eof(), (a) => {
        a.arm("x", ["X"]).read(int());
      });
    },
    `sections until eof {
  x: "X" int
}
`,
  );
});

test("instances with a count and a key", () => {
  assertPrints(
    (b) => {
      const n = b.field("n").read(int());
      b.instances((i) => {
        i.count(n);
        const id = i.field("id").read(word());
        i.key(id);
        i.field("x").read(int());
      });
    },
    `n: int
instances n key id {
  id: word
  x: int
}
`,
  );
});

test("a count named key keeps its parentheses", () => {
  assertPrints(
    (b) => {
      const key = b.field("key").read(int());
      b.instances((i) => {
        i.count(key);
        i.field("x").read(int());
      });
    },
    `key: int
instances (key) {
  x: int
}
`,
  );
});

test("expressions print the parentheses precedence needs", () => {
  assertPrints(
    (b) => {
      const x = b.field("x").read(int());
      const y = b.field("y").read(int());
      const f = b.field("f").read(float());
      const xs = b.field("xs").each(x).read(int());
      b.compute("a", x.plus(y).times(x.minus(y)).rem(3));
      b.compute("b", x.minus(y.minus(1)));
      b.compute("c", x.plus(1).neg());
      b.compute("d", x.lt(y).and(y.eq(2).or(x.ne(1)).not()));
      b.compute("e", x.plus(1).ge(y.times(2)));
      b.compute(
        "g",
        floor(f)
          .plus(ceil(f))
          .plus(round(f.div(2))),
      );
      b.compute("h", size(xs).plus(sum(xs)).plus(min(xs)).plus(max(xs)));
      const grid = b.field("grid").each(x).each(x).read(int());
      b.compute("k", present(x).and(distinct(flatten(grid))));
      b.compute("l", xs.at(x.minus(1)).plus(Number.MIN_SAFE_INTEGER));
      b.compute("m", big("-12").plus(big(34n)));
      b.compute("o", lit("text").eq('a"b'));
      b.compute(
        "p",
        over(xs)
          .filter((v) => v.gt(0))
          .all((v) => v.lt(x)),
      );
      b.compute(
        "q",
        over(xs)
          .named("v")
          .any((v) => v.eq(y)),
      );
      b.compute(
        "r",
        over(xs).sum((v) => v.times(over(xs).sum((w) => w))),
      );
      b.let("s", x.times(2));
    },
    `x: int
y: int
f: float
xs: [x] int
a = (x + y) * (x - y) % 3
b = x - (y - 1)
c = -(x + 1)
d = x < y && !(y == 2 || x != 1)
e = x + 1 >= y * 2
g = floor(f) + ceil(f) + round(f / 2.0)
h = size(xs) + sum(xs) + min(xs) + max(xs)
grid: [x] [x] int
k = present(x) && distinct(flatten(grid))
l = xs[x - 1] + -9007199254740991
m = -12n + 34n
o = "text" == "a\\"b"
p = all(x2 in xs where x2 > 0: x2 < x)
q = any(v in xs: v == y)
r = sum(x3 in xs: x3 * sum(x4 in xs: x4))
let s = x * 2
`,
  );
});

test("records, tags and library constants", () => {
  const b = new SpecBuilder();
  const [shape, r] = b.field("shape").choice((c) =>
    c.token("circle", (s) => {
      s.pattern(p`circle`);
      return s.field("r").read(int());
    }),
  );
  b.check(shape.is("circle"), "a circle");
  b.check(shape.get(r).ge(0), "positive");
  b.check(shape.member("r").ge(lit(0).dynamic()), "positive");
  b.check(name("shape").is("circle"), "named");
  b.check(lit(1).le(library("Gecode", "max_int", "int")), "bounded");
  assert.equal(
    b.source(),
    `shape: choice {
  "circle" => circle {
    r: int
  }
}
check shape is circle "a circle"
check shape.r >= 0 "positive"
check shape.r >= 0 "positive"
check shape is circle "named"
check 1 <= Gecode.max_int "bounded"
`,
  );
  const gecode = Library.fromConstants("Gecode", {
    max_int: { type: "int", value: 2147483647n },
  });
  b.build({ libraries: [gecode] });
});

test("int literals of 64 bits", () => {
  assertPrints(
    (b) => {
      b.compute("low", intLit(-9223372036854775808n));
      b.compute("high", intLit(9223372036854775807n).minus(intLit(7)));
    },
    `low = -9223372036854775808
high = 9223372036854775807 - 7
`,
  );
});

test("a field in another record is named by its path", () => {
  const b = new SpecBuilder();
  const [, x] = b.field("header").block((h) => h.field("x").read(int()));
  b.field("body").block((body) => {
    body.compute("twice", x.times(2));
  });
  b.compute("again", x.plus(1));
  assert.equal(
    b.source(),
    `header: {
  x: int
}
body: {
  twice = header.x * 2
}
again = header.x + 1
`,
  );
  b.build();
});

// Nested callbacks recurse in the caller; the builder's printing does not.
test("deep nesting prints without recursion", () => {
  const nest = (scope: Scope<HandleDepth, Presence>, depth: number): void => {
    if (depth === 0) {
      scope.field("leaf").read(int());
    } else {
      scope.field("r").block((inner) => nest(inner, depth - 1));
    }
  };
  const nested = (depth: number): SpecBuilder => {
    const b = new SpecBuilder();
    b.field("top")
      .open()
      .each(1)
      .each(1)
      .each(1)
      .each(1)
      .each(1)
      .each(1)
      .each(1)
      .each(1)
      .block((s) => nest(s, depth));
    return b;
  };
  const deepest = nested(200);
  assert.equal(deepest.source().split("r: {").length - 1, 200);
  deepest.build();
});

/** The program of rust/iris-build/tests/determinism.rs. */
function program(): string {
  const b = new SpecBuilder();
  const n = b.field("n").read(int());
  const xs = b.field("xs").each(n).read(int());
  const [r, i] = b.field("ys").eachAs(n);
  r.read(range(0).to(i));
  b.check(
    over(xs).all((a) =>
      over(xs)
        .sum((c) => a.times(c))
        .ge(0),
    ),
    "non-negative",
  );
  return b.source();
}

test("the same program prints the same text", () => {
  const first = program();
  assert.equal(program(), first);
  assert.ok(first.includes("all(x in xs: sum(x2 in xs: x * x2) >= 0)"), first);
  assert.ok(first.includes("[n as i]"), first);
});

test("a binder over a projected field starts its paths at its elements", () => {
  assertPrints(
    (b) => {
      const n = b.field("n").read(int());
      const [jobs, [steps, machine]] = b
        .field("jobs")
        .each(n)
        .block((job) =>
          job
            .field("steps")
            .each(n)
            .block((step) => step.field("machine").read(int())),
        );
      b.check(
        over(jobs)
          .named("job")
          .all((job) =>
            over(job.get(steps))
              .named("step")
              .all((step) => step.get(machine).lt(n)),
          ),
        "machine",
      );
    },
    `n: int
jobs: [n] {
  steps: [n] {
    machine: int
  }
}
check all(job in jobs: all(step in job.steps: step.machine < n)) "machine"
`,
  );
});
