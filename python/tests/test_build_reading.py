"""Typed reads through the handles a builder returns."""

from typing import Any

import pytest

import gecode_iris as iris
import gecode_iris.build as ib


def read(b: ib.SpecBuilder, text: str) -> iris.Data:
    return b.build().read(text.encode(), origin="input.txt")


def test_the_opening_job_shop_reads_through_typed_handles() -> None:
    b = ib.SpecBuilder()
    n = b.field("n").read(ib.int_range(1))
    with b.field("jobs").each(n).line().block() as job:
        m = job.field("m").read(ib.int_range(0))
        with job.field("steps").each(m).block() as step:
            step.field("machine").read(ib.int_range(0, below=m))
            duration = step.field("duration").read(ib.int_range(0))
    data = read(b, "2\n2 0 4 1 3\n0\n")
    assert data[n] == 2
    assert data[m] == [2, 0]
    assert data[duration] == [[4, 3], []]
    jobs = data[job.record]
    assert len(jobs) == 2
    assert jobs[0].m == 2


def test_scalars_of_each_value_type() -> None:
    b = ib.SpecBuilder()
    f = b.field("f").read(ib.float_)
    w = b.field("w").read(ib.word)
    g = b.field("g").read(ib.bigint)
    n = b.field("n").read(ib.int_)
    grid = b.field("grid").read(ib.matrix(n, n, ib.int_))
    data = read(b, "1.5 abc 123456789012345678901234567890 2 1 2 3 4")
    assert data[f] == 1.5
    assert data[w] == "abc"
    assert data[g] == 123456789012345678901234567890
    matrix = data[grid]
    assert matrix.shape == (2, 2)
    assert matrix.to_list() == [[1, 2], [3, 4]]


def shapes(b: ib.SpecBuilder) -> tuple[ib.RecordField[Any], Any, Any]:
    """A choice of a circle with a radius and a square with a width."""
    with b.field("shape").choice() as shape:
        with shape.line("circle") as s:
            r = s.capture("r", ib.int_)
            s.pattern(("circle ", r))
        with shape.line("square") as s:
            w = s.capture("w", ib.int_)
            s.pattern(("square ", w))
    return shape.record, r, w


def test_a_branch_field_is_maybe_and_can_be_asserted() -> None:
    b = ib.SpecBuilder()
    shape, r, w = shapes(b)
    b.check(shape.is_("circle") | shape.is_("square"), "a shape")
    data = read(b, "circle 3\n")
    assert data[r] == 3
    assert data[w] is None


# The text that the next test builds. Each builder has the test, with the
# same text.
SECTION_PRESENCE = """\
rows: [3] choice {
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
"""


def test_a_section_arm_in_a_choice_arm_is_maybe_with_any_modifier() -> None:
    b = ib.SpecBuilder()
    with b.field("rows").each(3).choice() as c:
        with c.line("full") as s:
            s.pattern("FULL")
            with s.sections(ib.until("END")) as a:
                cap = a.arm("cap", "CAP").read_or(ib.int_, 4)
                name = a.arm("name", "NAME").optional().read(ib.word)
                why = a.arm("why", "WHY").required_when(cap > 4).read(ib.word)
                tags = a.arm("tags", "TAG").many().read(ib.word)
                weights = a.arm("weights", "W").keyed(1, 2).read_or(ib.int_, 1)
                slots = a.arm("slots", "S").keyed(1, 2).read(ib.int_)
                with (
                    a.arm("tail", "TAIL").optional().after().block() as tail,
                    tail.sections(ib.until("DONE")) as parts,
                ):
                    limit = parts.arm("limit", "LIMIT").read_or(ib.int_, 9)
            with s.field("inner").choice() as inner:
                with inner.line("deep") as deep:
                    deep.pattern("DEEP")
                    with deep.sections(ib.until("END")) as a:
                        level = a.arm("level", "LEVEL").read_or(ib.int_, 2)
                with inner.line("flat") as flat:
                    flat.pattern("FLAT")
        with c.line("short") as s:
            s.pattern("SHORT")
            with s.sections(ib.until("END")) as a:
                a.arm("cap", "CAP").read_or(ib.int_, 3)
    for field in (cap, name, why, tags, weights, slots, limit, level):
        assert field._maybe
    # Every arm of ``rows`` has a cap.
    cap = b.required(cap)
    assert b.source() == SECTION_PRESENCE
    data = read(
        b,
        "FULL\nCAP 5\nWHY big\nTAG a\nW 2 7\nS 1 8\nTAIL\nDONE\nEND\nDEEP\nEND\n"
        "SHORT\nEND\nFULL\nEND\nFLAT\n",
    )
    assert data[cap] == [5, 3, 4]
    assert data[name] == [None, None, None]
    assert data[why] == ["big", None, None]
    assert data[tags] == [["a"], None, []]
    assert data[weights] == [[1, 7], None, [1, 1]]
    assert data[slots] == [[8, None], None, [None, None]]
    assert data[limit] == [9, None, None]
    assert data[level] == [2, None, None]


def test_computed_fields_read_through_the_handles_compute_as_gives_them() -> None:
    b = ib.SpecBuilder()
    with b.field("xs").each(2).block() as r:
        x = r.field("x").read(ib.int_)
    with b.sections(ib.eof()) as a:
        o = a.arm("o", "O").optional().read(ib.int_)
    copy = b.compute("copy", x, as_=ib.IntField[list[int]])
    later = b.compute("later", o, as_=ib.IntField[int | None])
    assert b.source() == (
        'xs: [2] {\n  x: int\n}\nsections until eof {\n  optional o: "O" int\n}\n'
        "copy = xs.x\nlater = o\n"
    )
    data = read(b, "1 2\nO 7\n")
    assert data[copy] == [1, 2]
    assert data[later] == 7
    assert read(b, "1 2\n")[later] is None


def test_a_named_type_with_arrays_reads_through_a_handle_of_their_depth() -> None:
    b = ib.SpecBuilder()
    row = b.define_type("Row", lambda r: r.each(2).read(ib.int_))
    with b.field("rows").each(2).block() as r:
        cells = r.field("cells").read(row)
    assert cells._depth == 2
    assert read(b, "1 2\n3 4\n")[cells] == [[1, 2], [3, 4]]


def test_a_field_of_some_arms_reads_through_a_handle_that_fits_each_of_them() -> None:
    b = ib.SpecBuilder()
    _, r, w = shapes(b)
    data = read(b, "square 4\n")
    assert data[r] is None
    assert data[w] == 4
    with pytest.raises(KeyError, match="absent"):
        data[iris.declared(("shape", "r"), iris.IntField[int])]
    with pytest.raises(TypeError, match="value type"):
        data[iris.declared(("shape", "r"), iris.FloatField[float | None])]


def test_arms_that_give_a_field_different_value_types_read_through_a_dynamic_handle() -> None:
    b = ib.SpecBuilder()
    with b.field("t").choice() as t:
        with t.token("a") as s:
            s.pattern("a")
            of_a = s.field("y").read(ib.int_)
            # The handle keeps the type of its own arm in expressions.
            s.check(of_a > 0, "positive")
        with t.token("b") as s:
            s.pattern("b")
            of_b = s.field("y").read(ib.float_)
            s.check(of_b > 0.0, "positive")
    assert isinstance(of_a, ib.IntField)
    assert isinstance(of_b, ib.FloatField)
    assert b.source() == (
        't: choice {\n  "a" => a {\n    y: int\n    check y > 0 "positive"\n  }\n'
        '  "b" => b {\n    y: float\n    check y > 0.0 "positive"\n  }\n}\n'
    )
    first = read(b, "a 3")
    second = read(b, "b 2.5")
    for y in (of_a.dynamic(), of_b.dynamic()):
        assert first[y] == 3
        assert second[y] == 2.5
    # Neither static type holds for both arms.
    with pytest.raises(TypeError, match="value type"):
        first[of_a]
    with pytest.raises(TypeError, match="value type"):
        second[of_b]


def test_arms_that_give_a_field_different_depths_read_through_a_handle_of_any_depth() -> None:
    b = ib.SpecBuilder()
    with b.field("t").each(2).choice() as t:
        with t.token("a") as s:
            s.pattern("a")
            of_a = s.field("y").read(ib.int_)
        with t.token("b") as s:
            s.pattern("b")
            of_b = s.field("y").each(2).read(ib.int_)
    assert (of_a._depth, of_b._depth) == (1, 2)
    data = read(b, "b 5 6 a 3")
    for y in (of_a.dynamic(), of_b.dynamic()):
        assert data[y] == [[5, 6], 3]
    with pytest.raises(TypeError, match="depth"):
        data[of_a]


def test_a_field_below_a_record_of_one_arm_is_absent_where_the_other_arm_has_a_value() -> None:
    b = ib.SpecBuilder()
    with b.field("t").choice() as t:
        with t.token("a") as s:
            s.pattern("a")
            s.field("y").read(ib.int_)
        with t.token("b") as s:
            s.pattern("b")
            with s.field("y").block() as y:
                z = y.field("z").read(ib.int_)
    first = read(b, "a 3")
    second = read(b, "b 4")
    assert first[z] is None
    assert second[z] == 4
    assert first[y.record.dynamic()] == 3
    assert second[y.record.dynamic()].z == 4


def test_a_field_of_an_arm_that_a_check_rules_out_builds_and_reads() -> None:
    b = ib.SpecBuilder()
    with b.field("t").choice() as t:
        with t.token("a") as s:
            s.pattern("a")
            s.field("y").read(ib.float_)
        with t.token("b") as s:
            s.pattern("b")
            y = s.field("y").read(ib.int_)
    b.check(t.record.is_("b"), "only b")
    data = read(b, "b 4")
    assert data[b.required(y)] == 4


def test_a_mismatched_handle_is_an_access_error() -> None:
    b = ib.SpecBuilder()
    n = b.field("n").read(ib.int_)
    b.field("xs").each(n).read(ib.int_)
    data = read(b, "2 5 6")
    with pytest.raises(TypeError, match="value type"):
        data[iris.declared(("n",), iris.FloatField[float])]
    with pytest.raises(TypeError, match="depth"):
        data[iris.declared(("xs",), iris.IntField[int])]
    assert data[iris.declared(("xs",), iris.DynField)] == [5, 6]
    assert data[iris.declared(("xs",), iris.IntField[list[int]])] == [5, 6]


def test_reading_a_mismatched_handle_names_the_field() -> None:
    b = ib.SpecBuilder()
    b.field("n").read(ib.int_)
    data = read(b, "2")
    with pytest.raises(TypeError, match="field 'n' does not match its handle"):
        data[iris.declared(("n",), iris.StrField[str])]


def test_let_locals_are_absent_from_the_result() -> None:
    b = ib.SpecBuilder()
    n = b.field("n").read(ib.int_)
    twice = b.let("twice", n * 2)
    b.compute("more", twice + 1)
    spec = b.build()
    assert '"more"' in repr(spec.schema)
    assert '"twice"' not in repr(spec.schema)
    data = spec.read(b"4", origin="input.txt")
    assert data[iris.declared(("more",), iris.IntField[int])] == 9


def test_a_discarded_arm_reads_its_section_and_keeps_nothing() -> None:
    b = ib.SpecBuilder()
    with b.sections(ib.eof()) as a:
        a.discard("TYPE").read(ib.word)
        a.discard("NOTE").many().read(ib.word)
        a.discard("W").read_or(ib.int_, 0)
        with a.discard("BOX").optional().block() as s:
            s.field("w").read(ib.int_)
        size = a.arm("size", "SIZE").read(ib.int_)
    assert b.source() == (
        'sections until eof {\n  _: "TYPE" word\n  many _: "NOTE" word\n'
        '  _: "W" int default 0\n  optional _: "BOX" {\n    w: int\n  }\n'
        '  size: "SIZE" int\n}\n'
    )
    data = read(b, "TYPE x\nNOTE a\nNOTE b\nBOX 3\nSIZE 4\n")
    assert data[size] == 4
    assert repr(b.build().schema).endswith('{"record":[["size","int"]]}>')


def test_arms_that_read_the_rest_of_the_label_line_give_their_handles() -> None:
    b = ib.SpecBuilder()
    with b.sections(ib.eof()) as a:
        size = a.arm("size", "SIZE").inline().each(2).read(ib.int_)
        with a.arm("boxes", "BOX").many().inline().open().block() as s:
            w = s.field("w").read(ib.int_)
        a.discard("SKIP").inline().each(2).read(ib.int_)
        a.discard("OLD").keyed(1, 2).read(ib.int_)
        slot = a.arm("slot", "SLOT").keyed(1, 2).read(ib.chars)
        row = a.arm("row", "ROW").keyed(1, 2).inline().each(2).read(ib.int_)
    data = read(b, "SIZE 3 4\nBOX 1 2\nBOX\nSKIP 1 2\nOLD 1 5\nSLOT 2 ab\nROW 1 7 8\n")
    assert data[size] == [3, 4]
    assert data[w] == [[1, 2], []]
    assert data[slot] == [None, [" ", "a", "b"]]
    assert data[row] == [[7, 8], None]


def test_subnormal_and_underflowing_float_literals_build_and_read() -> None:
    b = ib.SpecBuilder()
    tiny = b.compute("tiny", ib.lit(5e-324))
    negative = b.compute("negative", ib.lit(-1e-310))
    assert b.source() == "tiny = 5e-324\nnegative = -1e-310\n"
    data = read(b, "")
    assert data[tiny] == 5e-324
    assert data[negative] == -1e-310
