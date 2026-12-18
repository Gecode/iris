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
total = data["n"] + 1  # error: a value may be a str, a list or a dict
data[0]  # error: keys are field names or tuples
data[["row", 0]]  # error: a path is a tuple
data["row", 0.5]  # error: path steps are str or int
data.project("row", 0)  # error: a projection names fields
fields: list[str] = data.fields  # error: there is no fields attribute
code: int = iris.Error("text", "E", "m", None, None, None, None, "{}").code  # error: str
iris.Location("in.txt", "2", None)  # error: the line is int or None
error = iris.Error("t", "E", "m", None, None, None, None, "{}")
span: tuple[int, int] | None = error.input_span  # error: a range
