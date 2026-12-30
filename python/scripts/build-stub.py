"""Write the type stub of ``gecode_iris.build``.

The stub gives each block, field statement, arm and choice a class per depth,
``Scope0`` to ``Scope8`` and ``ScopeN``, so that a handle's type says how many
lists ``data[handle]`` returns, and its type argument whether positions can be
absent. Those classes differ only in their depths, so this script writes them.

    uv run --no-sync python -I scripts/build-stub.py          # rewrite the stub
    uv run --no-sync python -I scripts/build-stub.py --check  # fail when it differs

Run it in ``python/`` with an interpreter that has ruff, which formats the
stub. ``tests/test_package.py`` runs the check when ruff is installed.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

STUB = Path(__file__).resolve().parent.parent / "python/gecode_iris/build/__init__.pyi"

DEEPEST = 8
"""The deepest static depth, as ``DEEPEST_STATIC`` of the views."""

# A handle kind: its class, the Python value it reads, its expression class
# and the reader that reads it, if any.
KINDS = [
    ("IntField", "int", "IntExpr", "IntReader"),
    ("BigIntField", "int", "BigIntExpr", "BigIntReader"),
    ("FloatField", "float", "FloatExpr", "FloatReader"),
    ("BoolField", "bool", "BoolExpr", None),
    ("StrField", "str", "StrExpr", "StrReader"),
    ("RecordField", "Record", "RecordExpr", "RecordReader"),
    ("MatrixField", "Matrix[int]", None, "MatrixReader[int]"),
    ("MatrixField", "Matrix[float]", None, "MatrixReader[float]"),
]
SCALARS = [
    kind for kind in KINDS if kind[0] in ("IntField", "BigIntField", "FloatField", "StrField")
]
OPERANDS = {
    "IntField": "_Int",
    "BigIntField": "_BigInt",
    "FloatField": "_Float",
    "StrField": "_Str",
}


def wrapped(value: str, depth: int, presence: str) -> str:
    """The type ``data[handle]`` gives: one list per array, with
    ``presence`` at each position."""
    text = value if presence == "NoReturn" else f"{value} | {presence}"
    for _ in range(depth):
        text = f"list[{text}]" if presence == "NoReturn" else f"list[{text}] | {presence}"
    return text


def suffix(depth: int | None) -> str:
    return "N" if depth is None or depth > DEEPEST else str(depth)


def handle(kind: str, value: str, depth: int | None, presence: str) -> str:
    if depth is None or depth > DEEPEST:
        return "DynField"
    return f"{kind}[{wrapped(value, depth, presence)}]"


def deeper(depth: int | None, arrays: int = 1) -> int | None:
    return None if depth is None or depth + arrays > DEEPEST else depth + arrays


def read_overloads(depth: int | None, presence: str, indent: str) -> list[str]:
    """The overloads of ``read``: each reader kind with 0, 1 or 2 arrays."""
    if depth is None:
        return [
            f"{indent}def read(self, reader: Reader) -> DynField:",
            f'{indent}    """Finish with a reader written without a block."""',
        ]
    lines: list[str] = []
    for kind, value, _, reader in KINDS:
        if reader is None:
            continue
        for arrays, shape in ((0, reader), (1, f"Array1[{reader}]"), (2, f"Array2[{reader}]")):
            result = handle(kind, value, deeper(depth, arrays), presence)
            lines.append(f"{indent}@overload")
            lines.append(f"{indent}def read(self, reader: {shape}) -> {result}: ...")
    lines.append(f"{indent}@overload")
    lines.append(f"{indent}def read(self, reader: DynReader) -> DynField:")
    lines.append(
        f'{indent}    """Finish with a reader written without a block: a scalar, a\n'
        f"{indent}    matrix, ``raw``, ``chars`` or a named reader. The handle reads\n"
        f'{indent}    the reader\'s value at this depth."""'
    )
    return lines


def scalar_overloads(
    method: str, parameters: str, depth: int | None, presence: str, indent: str, doc: str
) -> list[str]:
    """Overloads of a method that takes a scalar reader and returns a handle
    at ``depth``."""
    if depth is None:
        return [
            (
                f"{indent}def {method}(self, {parameters.format(reader='Reader', operand='Any')}) "
                "-> DynField:"
            ),
            f'{indent}    """{doc}"""',
        ]
    lines: list[str] = []
    for index, (kind, value, _, reader) in enumerate(SCALARS):
        params = parameters.format(reader=reader, operand=OPERANDS[kind])
        lines.append(f"{indent}@overload")
        result = handle(kind, value, depth, presence)
        if index == len(SCALARS) - 1:
            lines.append(f"{indent}def {method}(self, {params}) -> {result}:")
            lines.append(f'{indent}    """{doc}"""')
        else:
            lines.append(f"{indent}def {method}(self, {params}) -> {result}: ...")
    return lines


def scope_class(depth: int | None) -> list[str]:
    k = suffix(depth)
    o = "_O"
    below = "more than 8 arrays" if depth is None else f"{depth} arrays"
    lines = [
        f"class Scope{k}(Scope[_O]):",
        f'    """A block below {below}. A handle it returns reads',
        f'    ``{wrapped("T", depth or 0, "_O") if depth is not None else "Any"}``."""',
        "",
        f"    def __enter__(self) -> Scope{k}[_O]: ...",
        "    @property",
        f"    def record(self) -> {handle('RecordField', 'Record', depth, o)}:",
        '        """The handle of the field whose record this block reads."""',
        "",
        f"    def field(self, name: str) -> Read{k}[_O]:",
        '        """``name: reader``: a field, finished by its reader."""',
        "",
    ]
    if depth is None:
        lines += [
            "    @overload",
            "    def compute(self, name: str, value: _Value, *, as_: None = None) -> DynField: ...",
        ]
    else:
        for kind, value, expr, _ in KINDS:
            if expr is None:
                continue
            literal = {"IntExpr": " | int", "FloatExpr": " | float", "StrExpr": " | str"}
            operand = expr + literal.get(expr, "")
            if expr == "BoolExpr":
                operand = "BoolExpr | bool"
            lines.append("    @overload")
            lines.append(
                f"    def compute(self, name: str, value: {operand}, *, as_: None = None) "
                f"-> {handle(kind, value, depth, o)}: ..."
            )
        lines += [
            "    @overload",
            (
                "    def compute(self, name: str, value: DynExpr, *, as_: None = None) "
                "-> DynField: ..."
            ),
        ]
    lines += [
        "    @overload",
        "    def compute(self, name: str, value: _Value, *, as_: type[_F]) -> _F:",
        '        """``name = expr``: a computed field. Its handle has the depth and',
        "        presence of the block, unless ``as_`` gives its handle type, such as",
        "        ``ib.IntField[list[int]]`` for a copy of the projection ``xs.x``.",
        '        ``build()`` checks the handle against the reader spec\'s schema."""',
        "",
        f"    def line_block(self) -> Scope{k}[_O]:",
        '        """``line { ... }``: one line read by a block, entered with',
        '        ``with``, whose fields join this record."""',
        "",
    ]
    lines += scalar_overloads(
        "capture",
        "name: str, reader: {reader}",
        depth,
        o,
        "    ",
        "A capture for a pattern of this block: a field of its record that\n"
        "        the pattern reads with the scalar ``reader``.",
    )
    lines += [
        "",
        (f"    def sections(self, until: Until, *, skip_other: bool = False) -> Arms{k}[_O]:"),
        '        """``sections until ...``: sections in any order, each starting at',
        "        one of its arm's labels, written in a ``with`` block of arms.",
        '        ``skip_other`` skips sections whose label no arm has."""',
        "",
        "",
    ]
    return lines


def read_class(depth: int | None) -> list[str]:
    k = suffix(depth)
    n = suffix(deeper(depth))
    below = "more than 8 arrays" if depth is None else f"{depth} arrays"
    lines = [
        f"class Read{k}(Read[_O]):",
        f'    """A field statement below {below}."""',
        "",
        f"    def each(self, count: _Int) -> Read{n}[_O]:",
        '        """``[n] reader``: exactly ``n`` elements."""',
        "",
        f"    def each_as(self, count: _Int) -> tuple[Read{n}[_O], IntExpr]:",
        '        """``[n as i] reader``: exactly ``n`` elements, with the index ``i``,',
        '        an int expression, in reach of the element reader."""',
        "",
        "    def count(",
        (
            "        self, low: _Int | None = None, high: _Int | None = None, *, "
            "below: _Int | None = None"
        ),
        f"    ) -> Read{n}[_O]:",
        '        """``[low..high] reader``: as many elements as the range allows;',
        '        ``below`` is an exclusive end."""',
        "",
        f"    def open(self) -> Read{n}[_O]:",
        '        """``[] reader``: elements until the reader no longer applies."""',
        "",
        f"    def until_blank(self) -> Read{n}[_O]:",
        '        """``[until blank] reader``."""',
        "",
        f"    def until_blank_or_eof(self) -> Read{n}[_O]:",
        '        """``[until blank or eof] reader``."""',
        "",
        f"    def until(self, sentinel: str) -> Read{n}[_O]:",
        '        """``[until "END"] scalar``: scalars up to a sentinel token."""',
        "",
        f"    def until_number(self, sentinel: int) -> Read{n}[_O]:",
        '        """``[until -1] scalar``: scalars up to a sentinel number."""',
        "",
        f"    def until_bigint(self, sentinel: int | str) -> Read{n}[_O]:",
        '        """``[until 0n] scalar``, with a bigint sentinel."""',
        "",
        f"    def line(self) -> Read{k}[_O]:",
        '        """``line reader``: the reader reads one whole line."""',
        "",
    ]
    lines += read_overloads(depth, "_O", "    ")
    lines += [
        "",
        f"    def block(self) -> Scope{k}[_O]:",
        '        """``{ ... }``: a block of statements, one record, entered with',
        '        ``with``. Its ``record`` is the handle of this field."""',
        "",
        f"    def pattern(self) -> Scope{k}[_O]:",
        '        """``line "pattern"``: one line matched against a pattern, whose',
        "        captures are the fields of the record. Give the pattern with",
        '        ``pattern`` in the block."""',
        "",
        f"    def keyed(self, count: _Int, by: str, base: int) -> Scope{n}[_O]:",
        '        """``keyed n by NAME from b line { ... }``: ``n`` rows, placed by the',
        '        key field ``by`` counting from ``base``."""',
        "",
        f"    def choice(self) -> Choice{k}[_O]:",
        '        """``choice { ... }``: the first branch that matches, entered with',
        '        ``with``."""',
        "",
        "    def if_(",
        "        self,",
        "        condition: _Bool,",
        f"        then: Callable[[Read{k}[_O]], _A],",
        f"        otherwise: Callable[[Read{k}[_O]], _B],",
        "    ) -> tuple[_A, _B]:",
        '        """``if cond then A else B``. Each function finishes the same field',
        '        and returns its handle as that arm reads it."""',
        "",
        "",
    ]
    return lines


def arms_class(depth: int | None) -> list[str]:
    k = suffix(depth)
    return [
        f"class Arms{k}(Arms[_O]):",
        '    """The arms of a ``sections`` statement, entered with ``with``."""',
        "",
        f"    def __enter__(self) -> Arms{k}[_O]: ...",
        f"    def arm(self, name: str, *labels: str) -> Arm{k}[_O, _O]:",
        '        """``name: "LABEL" | "ALIAS" ...``: an arm, finished by its reader."""',
        "",
        "",
    ]


def arm_class(depth: int | None) -> list[str]:
    k = suffix(depth)
    n = suffix(deeper(depth))
    lines = [
        f"class Arm{k}(Arm[_O, _P]):",
        '    """One arm being written; ``_O`` is the presence of the block and',
        '    ``_P`` of the arm."""',
        "",
        f"    def optional(self) -> Arm{k}[_O, None]:",
        '        """``optional``: the section may be missing."""',
        "",
        f"    def many(self) -> Arm{n}[_O, _P]:",
        '        """``many``: any number of these sections, in order."""',
        "",
        f"    def required_when(self, condition: _Bool) -> Arm{k}[_O, None]:",
        '        """``required when cond``: the section must be present when ``cond``',
        '        holds, and may be missing otherwise."""',
        "",
    ]
    lines += read_overloads(depth, "_P", "    ")
    lines.append("")
    lines += scalar_overloads(
        "read_or",
        "reader: {reader}, default: {operand}",
        depth,
        "_O",
        "    ",
        '``name: "LABEL" scalar default value``: the value when the section\n        is missing.',
    )
    lines += [
        "",
        f"    def block(self) -> Scope{k}[_P]:",
        '        """``name: "LABEL" { ... }``, entered with ``with``; ``record`` is',
        '        the arm\'s handle."""',
        "",
        f"    def inline(self) -> Read{k}[_P]:",
        '        """``name: "LABEL" reader``, with a reader written with prefixes or a',
        "        block, such as ``[n] int``, a ``choice`` or an ``if``, returned to be",
        '        finished. It reads the rest of the label\'s line."""',
        "",
        f"    def after(self) -> Read{k}[_P]:",
        '        """``name: after "LABEL" reader``: the section\'s reader, returned to',
        '        be finished, starts after its label line."""',
        "",
        f"    def keyed(self, low: _Int, high: _Int) -> KeyedArm{n}[_O]:",
        '        """``name: "LABEL" keyed lo..hi of ...``: sections keyed by a number',
        '        in the label\'s line, one element per key."""',
        "",
        "",
    ]
    return lines


def keyed_class(depth: int | None) -> list[str]:
    k = suffix(depth)
    lines = [
        f"class KeyedArm{k}(KeyedArm[_O]):",
        '    """A keyed arm being written: a slot without a section is absent',
        '    unless the arm has a default."""',
        "",
    ]
    lines += read_overloads(depth, "None", "    ")
    lines.append("")
    lines += scalar_overloads(
        "read_or",
        "reader: {reader}, default: {operand}",
        depth,
        "_O",
        "    ",
        "``... of scalar default value``.",
    )
    lines += [
        "",
        f"    def block(self) -> Scope{k}[None]:",
        '        """``... of { ... }``, entered with ``with``."""',
        "",
        f"    def inline(self) -> Read{k}[None]:",
        '        """``... of reader``, with a reader written with prefixes or a block,',
        '        such as ``[n] int``, returned to be finished."""',
        "",
        "",
    ]
    return lines


def choice_class(depth: int | None) -> list[str]:
    k = suffix(depth)
    return [
        f"class Choice{k}(Choice[_O]):",
        '    """The branches of a ``choice``, entered with ``with``."""',
        "",
        f"    def __enter__(self) -> Choice{k}[_O]: ...",
        "    @property",
        f"    def record(self) -> {handle('RecordField', 'Record', depth, '_O')}:",
        '        """The handle of the variant field."""',
        "",
        f"    def token(self, tag: str) -> Scope{k}[None]:",
        '        """``"pattern" => tag { ... }``: a branch that matches one token,',
        '        entered with ``with``. Give the pattern with ``pattern``."""',
        "",
        f"    def line(self, tag: str) -> Scope{k}[None]:",
        '        """``line "pattern" => tag { ... }``: a branch that matches a whole',
        '        line."""',
        "",
        f"    def otherwise(self, tag: str) -> Scope{k}[None]:",
        '        """``otherwise => tag { ... }``: the branch when no other matches."""',
        "",
        "",
    ]


# The kinds whose presence ``required`` and ``maybe`` change, with one
# matrix kind for either cell type.
PRESENCE_KINDS = [kind for kind in KINDS if kind[0] != "MatrixField"] + [
    ("MatrixField", "Matrix[_C]", None, None)
]


def presence_overloads(function: str, source: str, target: str, doc: str) -> list[str]:
    """Overloads that change the presence of a handle of every kind and
    depth, deepest first."""
    lines: list[str] = []
    for kind, value, _, _ in PRESENCE_KINDS:
        for depth in range(DEEPEST, -1, -1):
            for given in source.split(","):
                lines.append("@overload")
                lines.append(
                    f"def {function}(field: {handle(kind, value, depth, given)}, /) "
                    f"-> {handle(kind, value, depth, target)}: ..."
                )
    lines.append("@overload")
    lines.append(f"def {function}(field: DynField, /) -> DynField:")
    lines.append(f'    """{doc}"""')
    return lines


def define_type_overloads() -> list[str]:
    lines: list[str] = []
    for kind, value, _, reader in KINDS:
        if reader is None:
            continue
        for arrays, shape in ((0, reader), (1, f"Array1[{reader}]"), (2, f"Array2[{reader}]")):
            lines.append("    @overload")
            lines.append(
                f"    def define_type(\n"
                f"        self, name: str, body: Callable[[Read0[NoReturn]], "
                f"{handle(kind, value, arrays, 'NoReturn')}]\n"
                f"    ) -> {shape}: ..."
            )
    lines += [
        "    @overload",
        "    def define_type(",
        "        self, name: str, body: Callable[[Read0[NoReturn]], Field[Any]]",
        "    ) -> DynReader:",
        '        """``type Name = reader``: a reader used by its name later. ``body``',
        "        gets the reader to finish and returns its handle, whose value type",
        "        and arrays the named reader keeps; a named reader of more arrays, or",
        '        of a value of no static type, gives ``DynField`` handles."""',
    ]
    return lines


def render() -> str:
    head, _, tail = TEMPLATE.partition("# @generated-classes\n")
    out = [head]
    for depth in [*range(DEEPEST + 1), None]:
        out += [line + "\n" for line in scope_class(depth)]
    for depth in [*range(DEEPEST + 1), None]:
        out += [line + "\n" for line in read_class(depth)]
    for depth in [*range(DEEPEST + 1), None]:
        out += [line + "\n" for line in arms_class(depth)]
    for depth in [*range(DEEPEST + 1), None]:
        out += [line + "\n" for line in arm_class(depth)]
    for depth in [*range(DEEPEST + 1), None]:
        out += [line + "\n" for line in keyed_class(depth)]
    for depth in [*range(DEEPEST + 1), None]:
        out += [line + "\n" for line in choice_class(depth)]
    out.append(tail)
    text = "".join(out)
    text = text.replace("# @define-type\n", "\n".join(define_type_overloads()) + "\n")
    text = text.replace(
        "# @required\n",
        "\n".join(
            "    " + line if line else line
            for line in _method_overloads(
                "required",
                "None",
                "NoReturn",
                "The same handle, asserted to be present whenever a read succeeds.\n"
                "        ``build()`` checks the assertion against the reader spec's schema.",
            )
        )
        + "\n",
    )
    text = text.replace(
        "# @maybe\n",
        "\n".join(
            presence_overloads(
                "maybe", "NoReturn,None", "None", "The same handle as possibly absent."
            )
        )
        + "\n",
    )
    return formatted(text)


def formatted(text: str) -> str:
    """``text`` as ``ruff format`` writes it."""
    result = subprocess.run(
        [sys.executable, "-m", "ruff", "format", "--stdin-filename", str(STUB), "-"],
        input=text,
        capture_output=True,
        text=True,
        check=True,
        cwd=STUB.parents[3],
    )
    return result.stdout


def _method_overloads(method: str, source: str, target: str, doc: str) -> list[str]:
    lines: list[str] = []
    for kind, value, _, _ in PRESENCE_KINDS:
        for depth in range(DEEPEST, -1, -1):
            lines.append("@overload")
            lines.append(
                f"def {method}(self, field: {handle(kind, value, depth, source)}, /) "
                f"-> {handle(kind, value, depth, target)}: ..."
            )
    lines.append("@overload")
    lines.append(f"def {method}(self, field: DynField, /) -> DynField:")
    lines.append(f'    """{doc}"""')
    return lines


TEMPLATE = (Path(__file__).resolve().parent / "build-stub.pyi.in").read_text()


def main() -> int:
    text = render()
    if sys.argv[1:] == ["--check"]:
        if STUB.read_text() != text:
            print(f"{STUB} is out of date; run {__file__}", file=sys.stderr)
            return 1
        return 0
    if sys.argv[1:]:
        print("usage: build-stub.py [--check]", file=sys.stderr)
        return 2
    STUB.write_text(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
