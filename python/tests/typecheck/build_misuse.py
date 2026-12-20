"""Misuses the builder; pyright and mypy report an error on each marked line.

The type checkers read this file and never run it.
"""

from __future__ import annotations

import gecode_iris as iris
import gecode_iris.build as ib

data: iris.Data = iris.Spec.parse("n: int\n").read(b"1")
b = ib.SpecBuilder()
n = b.field("n").read(ib.int_)
w = b.field("w").read(ib.word)
row = b.field("row").each(n).read(ib.int_)

text: str = data[n]  # error: an int handle reads an int
count: int = data[row]  # error: an array handle reads a list
b.field("x").read(int)  # error: a reader is an Iris reader, not a Python class
b.field(3)  # error: the field's name is a str
b.let("x", n + w)  # error: arithmetic needs numbers
b.check(n > "a", "m")  # error: an int compares with numbers
b.check(n / 2 > 0, "m")  # error: Iris division is div()
b.check(n % 2 == 0, "m")  # error: the Iris remainder is rem()
b.field("xs").each("n")  # error: the count is an int expression
b.line([n])  # error: a pattern is a tuple, not a list
declared = iris.declared(("n",), iris.IntField[int])
b.let("y", declared)  # error: a declared handle is no builder expression
b.required(declared)  # error: no builder takes a declared handle
b.line(("n ", declared))  # error: no builder takes a declared handle
b.compute("y", n, as_=iris.IntField[int])  # error: as_ names a builder's handle type
builder_handle: ib.IntField[int] = declared  # error: a declared handle is no builder handle
b.compute("c", n, as_=int)  # error: as_ names a handle type
b.required(n + 1)  # error: required takes a handle
b.sections("END")  # error: sections take ib.until or ib.eof
b.field("m").read(ib.matrix(n, n, ib.word))  # error: matrix cells are numbers
with b.field("v").choice() as v, v.token("a") as a:
    maybe = a.field("x").read(ib.int_)
certain: int = data[maybe]  # error: a field of a choice branch may be absent
same: ib.IntField[int] = maybe  # error: a Maybe handle is not a Required one
with b.field("jobs").each(n).block() as job:
    cell = job.field("cell").read(ib.int_)
scalar: int = data[cell]  # error: a field below an array reads a list
fields: ib.FloatField[float] = b.field("i").read(ib.int_)  # error: an int handle
spec: iris.Spec = b.source()  # error: source() returns the text
