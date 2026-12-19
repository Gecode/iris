"""Writes patterns as t-strings, which need Python 3.14; pyright and mypy accept it.

The type checkers read this file and never run it.
"""

from __future__ import annotations

from typing import assert_type

import gecode_iris as iris
import gecode_iris.build as ib


def patterns(data: iris.Data) -> None:
    b = ib.SpecBuilder()
    n = b.capture("n", ib.int_)
    name = b.capture("name", ib.word)
    b.line(t"jobs = {n} name = {name} seed {ib.discard_capture(ib.int_)}")
    with b.sections(ib.until(t"END {ib.discard_capture(ib.word)}")) as arms:
        arms.discard("NOTE").read(ib.rest)
    with b.field("pair").pattern() as pair:
        left = pair.capture("left", ib.float_)
        pair.pattern(t"({left})")
    assert_type(data[n], int)
    assert_type(data[name], str)
    assert_type(data[left], float)
