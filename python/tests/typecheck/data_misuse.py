"""Misuses the API; pyright and mypy report an error on each marked line.

The type checkers read this file and never run it.
"""

from __future__ import annotations

import gecode_iris as iris

spec = iris.Spec.parse("n: int\nrow: [n] int\n")
data = spec.read(b"3 10 20 30")

iris.Spec.parse(3)  # error: the text is str or bytes
spec.read(b"1", params={"n": 3})  # error: parameter values are str
spec.read(b"1", origin=None, strict=True)  # error: no such keyword
total = data["n"] + 1  # error: a value may be a str or a view
data[0]  # error: a record's keys are field names or tuples
data[["row", 0]]  # error: a path is a tuple
data["row", 0.5]  # error: path steps are str or int
data.project("row", 0)  # error: a projection names fields
code: int = iris.Error("text", "E", "m", None, None, None, None, "{}").code  # error: str
iris.Location("in.txt", "2", None)  # error: the line is int or None
error = iris.Error("t", "E", "m", None, None, None, None, "{}")
span: tuple[int, int] | None = error.input_span  # error: a range
context: str = error.context  # error: the context is a tuple of witnesses
iris.Spec.parse("n: int", libraries=[("library A\nlet x = 1\n", "a")])  # error: Library objects
spec.read(b"1", max_work="100")  # error: the budget is an int
spec.read(b"1", cancellation=True)  # error: a CancellationToken
iris.Library("A", {"x": object()})  # error: constants are scalars
iris.Library("A", {"x": [1, 2]})  # error: constants are scalars
matrix: iris.Matrix[int] = data["row"]  # error: a value is not known to be a matrix
iris.narrow(data, "n", "float32")  # error: the target is an integer type
iris.narrow(data, "n", float)  # error: the target is an integer type
iris.fields(data["row"])  # error: fields takes a record
iris.tag(3)  # error: tag takes a record
iris.BigInt("12")  # error: the value is an int
iris.Schema("integer")  # error: no such kind
n = iris.declared(("n",), iris.IntField[int])
iris.declared("n", iris.IntField[int])  # error: the path is a tuple
iris.declared(("n",), int)  # error: the kind is a handle class
text: str = data[n]  # error: an int handle reads an int
n + 1  # error: a handle of the data API has no operators
less = n < 2  # error: a handle of the data API has no operators
same: iris.IntField[str] = n  # error: the value type is part of the handle type


def shape_of(view: iris.Matrix[int]) -> list[int]:
    return view.shape  # error: the shape is a tuple
