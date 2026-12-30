"""The printed text of every production, with parentheses only where
precedence needs them. Every text is what ``iris fmt`` writes, and parses."""

import sys
import tempfile
import threading
from collections.abc import Callable
from pathlib import Path
from typing import Any

import gecode_iris.build as ib
from gecode_iris import Library, _native

Build = Callable[[ib.SpecBuilder], object]


def assert_formatted(text: str) -> None:
    """Check that ``text`` is what ``iris fmt`` writes with no line limit."""
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        (root / ".editorconfig").write_text("root = true\n[*]\nmax_line_length = 1000000\n")
        path = root / "builder.iris"
        path.write_text(text, encoding="utf-8")
        assert _native.run_cli(["iris", "fmt", str(path)]) == 0
        assert path.read_text(encoding="utf-8") == text


def assert_prints(build: Build, expected: str) -> None:
    b = ib.SpecBuilder()
    build(b)
    text = b.source()
    assert text == expected
    assert_formatted(text)
    b.build()


def test_the_opening_job_shop() -> None:
    def build(b: ib.SpecBuilder) -> None:
        n = b.field("n").read(ib.int_range(1))
        with b.field("jobs").each(n).line().block() as job:
            m = job.field("m").read(ib.int_range(0))
            with job.field("steps").each(m).block() as step:
                machine = step.field("machine").read(ib.int_range(0, below=m))
                step.field("duration").read(ib.int_range(0))
            job.check(ib.distinct(machine), "machine used twice")

    assert_prints(
        build,
        """n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
""",
    )


def test_settings_and_parameters() -> None:
    def build(b: ib.SpecBuilder) -> None:
        b.format("demo").comment("#", "%").stop("EOF").ignore_blank_lines().separators(",;")
        k = b.param("k", ib.int_)
        scale = b.param_or("scale", ib.float_, 1.5)
        x = b.field("x").read(ib.int_range(0, k))
        b.compute("y", ib.lit(2.0) * scale)
        b.check(x <= k, "too big")

    assert_prints(
        build,
        """format "demo"
comment "#" "%"
stop "EOF"
ignore blank lines
separators ",;"
param k: int
param scale: float = 1.5
x: 0..k
y = 2.0 * scale
check x <= k "too big"
""",
    )


def test_scalars() -> None:
    def build(b: ib.SpecBuilder) -> None:
        b.field("a").read(ib.int_.subtract(1))
        b.field("b").read(ib.int_range(below=5))
        b.field("c").read(ib.int_range(high=5))
        b.field("d").read(ib.int_range(-3, below=3))
        b.field("e").read(ib.bigint)
        b.field("f").read(ib.decimal(2))
        b.field("g").read(ib.decimal(2).le(500))
        b.field("h").read(ib.decimal(1).within(0, below=10))
        b.field("i").read(ib.word)
        b.field("j").read(ib.one_of("a", "b"))
        b.field("k").read(ib.one_of("x", "y").as_indices_from(1))
        b.field("l").line().read(ib.rest)

    assert_prints(
        build,
        """a: int subtract 1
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
""",
    )


def test_ranges_read_the_type_of_their_ends() -> None:
    def build(b: ib.SpecBuilder) -> None:
        lo = b.field("lo").read(ib.float_)
        b.field("x").read(ib.float_range(lo, 1.5))
        b.field("y").read(ib.float_range(below=0.0))
        b.field("z").read(ib.bigint_range(ib.big(1), below=ib.big(9)))

    assert_prints(build, "lo: float\nx: lo..1.5\ny: ..<0.0\nz: 1n..<9n\n")


def test_arrays_and_their_prefixes() -> None:
    def build(b: ib.SpecBuilder) -> None:
        n = b.field("n").read(ib.int_)
        r, i = b.field("a").each(n).each_as(n)
        r.read(ib.int_range(0, i))
        b.field("b").count(0).read(ib.int_)
        b.field("c").open().line().read(ib.raw)
        b.field("d").until_blank().line().read(ib.raw)
        b.field("e").until_blank_or_eof().line().read(ib.raw)
        b.field("f").until("END").read(ib.word)
        b.field("g").until_number(-1).read(ib.int_)
        b.field("h").until_bigint("0").read(ib.bigint)
        b.field("k").line().read(ib.chars)
        b.field("l").line().read(ib.chars_of("ab").as_indices_from(0))

    assert_prints(
        build,
        """n: int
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
""",
    )


def test_matrices_and_layouts() -> None:
    def build(b: ib.SpecBuilder) -> None:
        n = b.field("n").read(ib.int_)
        b.field("a").read(ib.matrix(n, n, ib.int_))
        b.field("b").read(ib.matrix(n, 2, ib.float_, strict=True))
        b.field("c").read(ib.matrix(n, n, ib.int_, wrapped=True))
        layout = b.field("layout").read(
            ib.layouts({"FULL": ib.Packing.FULL, "LOWER_ROW": ib.Packing.LOWER_DIAGONAL_BY_ROWS})
        )
        b.field("d").read(ib.matrix(n, n, ib.int_, layout=layout))

    assert_prints(
        build,
        """n: int
a: matrix[n, n] int
b: matrix[n, 2] float strict
c: matrix[n, n] int wrapped
layout: layouts {
  "FULL" => full
  "LOWER_ROW" => lower diagonal by rows
}
d: matrix[n, n] int layout layout
""",
    )


def test_line_statements_and_patterns() -> None:
    def build(b: ib.SpecBuilder) -> None:
        b.expect("p")
        b.skip_blank_lines()
        variables = b.capture("vars", ib.int_range(0))
        clauses = b.capture("clauses", ib.int_range(0))
        b.line(("p cnf ", variables, " ", clauses))
        t = b.capture("t", ib.int_)
        b.line(("size=", ib.discard_capture(ib.int_), "x", t, " {literal} ..."))
        with b.line_block() as line:
            line.expect("q")
            line.field("w").read(ib.int_)
        b.line_of("*")
        with b.field("h").pattern() as h:
            a = h.capture("a", ib.int_)
            h.pattern(("a=", a))

    assert_prints(
        build,
        """expect "p"
skip blank lines
line "p cnf {vars:0..} {clauses:0..}"
line "size={_:int}x{t:int} {{literal}} ..."
line {
  expect "q"
  w: int
}
line of "*"
h: line "a={a:int}"
""",
    )


def test_a_capture_reader_is_escaped_inside_its_pattern() -> None:
    def build(b: ib.SpecBuilder) -> None:
        x = b.capture("x", ib.one_of("a", "b\\c"))
        b.line((x, ' "', ib.discard_capture(ib.one_of("q"))))

    assert_prints(
        build,
        'line "{x:one of \\"a\\" | \\"b\\\\\\\\c\\"} \\"{_:one of \\"q\\"}"\n',
    )


def test_types_blocks_and_conditionals() -> None:
    def build(b: ib.SpecBuilder) -> None:
        size = b.define_type("Size", lambda r: r.read(ib.int_range(1, below=37)))
        row = b.define_type("Row", lambda r: r.each(3).read(ib.int_))
        flag = b.field("flag").read(size)
        b.field("r").read(row)
        with b.field("empty").block():
            pass
        b.discard().read(ib.int_)

        def branch(r: Any) -> Any:
            with r.block() as s:
                s.field("z").read(ib.word)
            return s.record

        b.field("v").if_(flag > 3, branch, branch)

    assert_prints(
        build,
        """type Size = 1..<37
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
""",
    )


def test_keyed_rows_and_choices() -> None:
    def build(b: ib.SpecBuilder) -> None:
        n = b.field("n").read(ib.int_)
        with b.field("rows").keyed(n, "id", 1) as row:
            row.field("id").read(ib.int_)
            row.field("value").read(ib.int_)
        with b.field("shape").choice() as c:
            with c.line("circle") as s:
                s.pattern("circle")
                s.field("r").read(ib.float_)
            with c.line("box") as s:
                w = s.capture("w", ib.int_)
                s.pattern(("box ", w))
            with c.otherwise("other") as s:
                s.field("text").line().read(ib.raw)

    assert_prints(
        build,
        """n: int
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
""",
    )


def test_sections_and_their_arms() -> None:
    def build(b: ib.SpecBuilder) -> None:
        n = b.field("n").read(ib.int_)
        with b.sections(ib.until("END"), skip_other=True) as a:
            a.arm("name", "NAME").read(ib.rest)
            a.arm("size", "SIZE", "DIM").optional().read(ib.int_)
            a.arm("note", "NOTE").many().read(ib.rest)
            a.arm("w", "W").read_or(ib.int_, 0)
            with a.arm("data", "DATA").required_when(n > 0).block() as d:
                d.field("values").each(n).read(ib.int_)
            a.arm("tail", "TAIL").after().line().read(ib.raw)
            a.arm("slot", "SLOT").keyed(1, n).read(ib.int_)
            a.arm("full", "FULL").keyed(1, n).read_or(ib.int_, 7)

    assert_prints(
        build,
        """n: int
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
""",
    )


def test_arms_that_read_the_rest_of_the_label_line() -> None:
    def build(b: ib.SpecBuilder) -> None:
        pair = b.define_type("Pair", lambda r: r.each(2).read(ib.int_))
        with b.sections(ib.eof()) as a:
            a.arm("size", "SIZE").inline().each(2).read(ib.int_)
            with a.arm("boxes", "BOX").many().inline().open().block() as s:
                s.field("w").read(ib.int_)
            with a.arm("move", "MOVE").optional().inline().choice() as c, c.token("go") as t:
                t.pattern("go")
            a.arm("grid", "GRID").read(ib.matrix(1, 2, ib.int_))
            a.arm("title", "TITLE").read(ib.raw)
            a.arm("slot", "SLOT").keyed(1, 2).read(pair)
            a.arm("row", "ROW").keyed(1, 2).inline().each(2).read(ib.int_)
            a.discard("SKIP").inline().each(2).read(ib.int_)
            a.discard("NOTE").many().after().line().read(ib.rest)
            a.discard("OLD").keyed(1, 2).read(ib.int_)
            a.discard("OLDER").keyed(1, 2).read_or(ib.int_, 0)
            a.discard("OLDEST").keyed(1, 2).inline().each(2).read(ib.int_)
            with a.discard("LAST").keyed(1, 2).block() as s:
                s.field("x").read(ib.int_)

    assert_prints(
        build,
        """type Pair = [2] int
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
""",
    )


def test_sections_until_the_end_of_the_input() -> None:
    def build(b: ib.SpecBuilder) -> None:
        with b.sections(ib.eof()) as a:
            a.arm("x", "X").read(ib.int_)

    assert_prints(build, 'sections until eof {\n  x: "X" int\n}\n')


def test_instances_with_a_count_and_a_key() -> None:
    def build(b: ib.SpecBuilder) -> None:
        n = b.field("n").read(ib.int_)
        with b.instances() as i:
            i.count(n)
            key = i.field("id").read(ib.word)
            i.key(key)
            i.field("x").read(ib.int_)

    assert_prints(build, "n: int\ninstances n key id {\n  id: word\n  x: int\n}\n")


def test_a_count_named_key_keeps_its_parentheses() -> None:
    def build(b: ib.SpecBuilder) -> None:
        key = b.field("key").read(ib.int_)
        with b.instances() as i:
            i.count(key)
            i.field("x").read(ib.int_)

    assert_prints(build, "key: int\ninstances (key) {\n  x: int\n}\n")


def test_expressions_print_the_parentheses_precedence_needs() -> None:
    def build(b: ib.SpecBuilder) -> None:
        x = b.field("x").read(ib.int_)
        y = b.field("y").read(ib.int_)
        f = b.field("f").read(ib.float_)
        xs = b.field("xs").each(x).read(ib.int_)
        b.compute("a", ib.rem((x + y) * (x - y), 3))
        b.compute("b", x - (y - 1))
        b.compute("c", -(x + 1))
        b.compute("d", (x < y) & ~((y == 2) | (x != 1)))
        b.compute("e", x + 1 >= y * 2)
        b.compute("g", ib.floor(f) + ib.ceil(f) + ib.round(ib.div(f, 2.0)))
        b.compute("h", ib.size(xs) + ib.sum(xs) + ib.min(xs) + ib.max(xs))
        grid = b.field("grid").each(x).each(x).read(ib.int_)
        b.compute("k", ib.present(x) & ib.distinct(ib.flatten(grid)))
        b.compute("l", xs.at(x - 1) + ib.lit(-(2**63)))
        b.compute("m", ib.big("-12") + ib.big(34))
        b.compute("o", ib.lit("text") == 'a"b')
        b.compute("p", ib.over(xs).filter(lambda v: v > 0).all(lambda v: v < x))
        b.compute("q", ib.over(xs).named("v").any(lambda v: v == y))
        b.compute("r", ib.over(xs).sum(lambda v: v * ib.over(xs).sum(lambda w: w)))
        b.let("s", x * 2)

    assert_prints(
        build,
        """x: int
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
l = xs[x - 1] + -9223372036854775808
m = -12n + 34n
o = "text" == "a\\"b"
p = all(x2 in xs where x2 > 0: x2 < x)
q = any(v in xs: v == y)
r = sum(x3 in xs: x3 * sum(x4 in xs: x4))
let s = x * 2
""",
    )


def test_records_tags_and_library_constants() -> None:
    b = ib.SpecBuilder()
    with b.field("shape").choice() as shape, shape.token("circle") as s:
        s.pattern("circle")
        r = s.field("r").read(ib.int_)
    b.check(shape.record.is_("circle"), "a circle")
    b.check(shape.record.get(r) >= 0, "positive")
    b.check(shape.record.member("r") >= ib.lit(0).dynamic(), "positive")
    b.check(ib.name("shape").is_("circle"), "named")
    b.check(ib.lit(1) <= ib.library("Gecode", "max_int", ib.IntExpr), "bounded")
    text = b.source()
    assert (
        text
        == """shape: choice {
  "circle" => circle {
    r: int
  }
}
check shape is circle "a circle"
check shape.r >= 0 "positive"
check shape.r >= 0 "positive"
check shape is circle "named"
check 1 <= Gecode.max_int "bounded"
"""
    )
    assert_formatted(text)
    b.build(libraries=[Library("Gecode", {"max_int": 2**31 - 1})])


def test_a_field_in_another_record_is_named_by_its_path() -> None:
    b = ib.SpecBuilder()
    with b.field("header").block() as h:
        x = h.field("x").read(ib.int_)
    with b.field("body").block() as body:
        body.compute("twice", x * 2)
    b.compute("again", x + 1)
    assert (
        b.source()
        == "header: {\n  x: int\n}\nbody: {\n  twice = header.x * 2\n}\nagain = header.x + 1\n"
    )
    b.build()


def test_deep_nesting_prints_without_recursion() -> None:
    """Nested ``with`` blocks recurse in the caller; the builder's printing
    does not."""

    def nest(scope: Any, depth: int) -> None:
        if depth == 0:
            scope.field("leaf").read(ib.int_)
        else:
            with scope.field("r").block() as inner:
                nest(inner, depth - 1)

    def run() -> None:
        b = ib.SpecBuilder()
        top = b.field("top").open()
        for _ in range(8):
            top = top.each(1)
        with top.block() as s:
            nest(s, 200)
        text = b.source()
        assert text.count("r: {") == 200
        assert_formatted(text)
        b.build()

    errors: list[BaseException] = []

    def guarded() -> None:
        try:
            run()
        except BaseException as error:  # noqa: BLE001 - reported below
            errors.append(error)

    limit = sys.getrecursionlimit()
    sys.setrecursionlimit(max(limit, 10_000))
    threading.stack_size(255 << 20)  # Windows refuses 256 MiB
    try:
        thread = threading.Thread(target=guarded)
        thread.start()
        thread.join()
    finally:
        threading.stack_size(0)
        sys.setrecursionlimit(limit)
    assert not errors, errors


def test_a_binder_over_a_projected_field_starts_its_paths_at_its_elements() -> None:
    def build(b: ib.SpecBuilder) -> None:
        n = b.field("n").read(ib.int_)
        with (
            b.field("jobs").each(n).block() as job,
            job.field("steps").each(n).block() as step,
        ):
            machine = step.field("machine").read(ib.int_)
        jobs, steps = job.record, step.record
        b.check(
            ib.over(jobs)
            .named("job")
            .all(lambda j: ib.over(j.get(steps)).named("step").all(lambda s: s.get(machine) < n)),
            "machine",
        )

    assert_prints(
        build,
        """n: int
jobs: [n] {
  steps: [n] {
    machine: int
  }
}
check all(job in jobs: all(step in job.steps: step.machine < n)) "machine"
""",
    )
