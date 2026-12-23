"""Printing: tokens to text with call sites, and expressions with the
fewest parentheses their precedence needs."""

from __future__ import annotations

import math
import re
from typing import Any

from gecode_iris._error import CallSite
from gecode_iris.build._error import Issue
from gecode_iris.build._site import CallSites
from gecode_iris.build._state import ATOM, COUNT, EXPR, SUM, State, Token

_INDENT = "  "
_NAME = re.compile(r"[A-Za-z_][A-Za-z0-9_]*\Z")


def quoted(text: str) -> str:
    """``text`` as a string literal. Control characters, which a string
    cannot hold raw, become escapes."""
    out = ['"']
    for character in text:
        if character == '"':
            out.append('\\"')
        elif character == "\\":
            out.append("\\\\")
        elif character == "\n":
            out.append("\\n")
        elif character == "\r":
            out.append("\\r")
        elif character == "\t":
            out.append("\\t")
        elif ord(character) < 0x20:
            out.append(f"\\u{{{ord(character):x}}}")
        else:
            out.append(character)
    out.append('"')
    return "".join(out)


def float_magnitude(value: float) -> str | None:
    """The magnitude of a float as an Iris literal, or ``None`` when the
    float is not finite: the shortest spelling that reads back, as Rust
    writes it, such as ``1.0``, ``0.5``, ``1e300`` and ``1.5e-7``."""
    if not math.isfinite(value):
        return None
    text = repr(abs(value))
    mantissa, _, exponent = text.partition("e")
    if not exponent:
        return text
    mantissa = mantissa.removesuffix(".0")
    sign = "-" if exponent.startswith("-") else ""
    return f"{mantissa}e{sign}{exponent.lstrip('+-').lstrip('0') or '0'}"


def is_name(name: str) -> bool:
    """Whether ``name`` is an Iris name."""
    return _NAME.match(name) is not None


def name_problem(name: str) -> str | None:
    """Why ``name`` cannot be printed where a name is required, if it
    cannot: it is not an identifier, or it is ``_``."""
    if is_name(name) and name != "_":
        return None
    return f"{quoted(name)} is not a name; names are identifiers other than `_`"


class Rendered:
    __slots__ = ("issues", "sites", "text")

    def __init__(self, text: str, sites: CallSites, issues: list[Issue]) -> None:
        self.text = text
        self.sites = sites
        self.issues = issues


class _Names:
    """Fresh names for binders and indices: deterministic, and distinct from
    every name the spec uses."""

    def __init__(self, state: State, tokens: list[Token]) -> None:
        self.taken: set[str] = {
            definition.name for definition in state.definitions if definition.name is not None
        }
        self.binders: dict[int, str] = {}
        self.indices: dict[int, str] = {}
        for token in tokens:
            if token[0] != "expr":
                continue
            for op in token[1]:
                tag = op[0]
                if tag in ("path", "member"):
                    self.taken.update(op[1].split("."))
                elif tag == "name":
                    self.taken.add(op[1])
                elif tag == "comprehension" and op[3] is not None:
                    self.taken.add(op[3])
                    self.binders[op[2]] = op[3]

    def _fresh(self, base: str) -> str:
        name = base
        count = 1
        while name in self.taken:
            count += 1
            name = f"{base}{count}"
        self.taken.add(name)
        return name

    def binder(self, binder: int) -> str:
        if binder not in self.binders:
            self.binders[binder] = self._fresh("x")
        return self.binders[binder]

    def index(self, definition: int) -> str:
        if definition not in self.indices:
            self.indices[definition] = self._fresh("i")
        return self.indices[definition]


def _flatten(state: State) -> list[Token]:
    """The tokens with every slot replaced by its contents."""
    tokens: list[Token] = []
    for token in state.tokens:
        if token[0] == "slot":
            filled = state.slots[token[1]]
            if filled is not None:
                tokens.extend(filled)
        else:
            tokens.append(token)
    return tokens


def render(state: State) -> Rendered:
    """The text of ``state``, the call site of each statement, and the
    values that have no spelling."""
    tokens = _flatten(state)
    names = _Names(state, tokens)
    parts: list[str] = []
    length = 0
    """The length of the text so far, in UTF-8 bytes."""
    starts: list[int] = []
    sites: list[CallSite] = []
    issues: list[Issue] = []
    depth = 0
    site: CallSite | None = None
    last = ""
    in_string = False

    def add(piece: str) -> None:
        nonlocal length, last
        if piece:
            parts.append(piece)
            length += len(piece.encode())
            last = piece[-1]

    index = 0
    while index < len(tokens):
        token = tokens[index]
        tag = token[0]
        if tag == "statement":
            if length:
                add("\n" + _INDENT * depth)
            starts.append(length)
            sites.append(token[1])
            site = token[1]
        elif tag == "text":
            add(quoted(token[1])[1:-1] if in_string else token[1])
        elif tag == "expr":
            text, problems = expression(token[1], token[2], names)
            if site is not None:
                issues.extend(Issue("printable", problem, site) for problem in problems)
            add(quoted(text)[1:-1] if in_string else text)
        elif tag == "in_string":
            in_string = token[1]
        elif tag == "open":
            if last != " ":
                add(" ")
            if index + 1 < len(tokens) and tokens[index + 1][0] == "close":
                add("{}")
                index += 1
            else:
                add("{")
                depth += 1
        elif tag == "close":
            depth = max(depth - 1, 0)
            add("\n" + _INDENT * depth + "}")
        index += 1
    if length:
        add("\n")
    return Rendered("".join(parts), CallSites(starts, sites), issues)


_OR = 1
_COMPARISON = 3
_SUM = 4
_UNARY = 6
_ATOM = 7

_PRECEDENCE = {
    "||": 1,
    "&&": 2,
    "==": 3,
    "!=": 3,
    "<": 3,
    "<=": 3,
    ">": 3,
    ">=": 3,
    "+": 4,
    "-": 4,
    "*": 5,
    "/": 5,
    "%": 5,
}

_MINIMUM = {EXPR: _OR, SUM: _SUM, ATOM: _ATOM, COUNT: _ATOM}


def _wrap(item: tuple[str, int], minimum: int) -> str:
    text, precedence = item
    return f"({text})" if precedence < minimum else text


def _signed(negative: bool, magnitude: str) -> tuple[str, int]:
    return (f"-{magnitude}", _UNARY) if negative else (magnitude, _ATOM)


def _starts_with_key(text: str) -> bool:
    """Whether ``text`` is a path whose first name is ``key``."""
    rest = text.removeprefix("key")
    return rest != text and (rest == "" or rest[0] in ".[")


def _check_names(problems: list[str], *names: str) -> None:
    for name in names:
        problem = name_problem(name)
        if problem is not None:
            problems.append(problem)


def expression(ops: tuple[Any, ...], level: int, names: _Names) -> tuple[str, list[str]]:
    """Print postfix ``ops`` at ``level``, without recursion, with the
    problems of values that have no spelling."""
    stack: list[tuple[str, int]] = []
    problems: list[str] = []
    for op in ops:
        tag = op[0]
        if tag == "int":
            item = _signed(op[1] < 0, str(abs(op[1])))
        elif tag == "bigint":
            digits: str = op[1]
            negative = digits.startswith("-")
            magnitude = digits[1:] if negative else digits
            if not (magnitude and magnitude.isascii() and magnitude.isdigit()):
                problems.append(f"{quoted(digits)} is not a bigint; give decimal digits")
            item = _signed(negative, f"{magnitude}n")
        elif tag == "float":
            spelled = float_magnitude(op[1])
            if spelled is None:
                problems.append(f"{op[1]} has no spelling; floats must be finite")
                item = ("0.0", _ATOM)
            else:
                item = _signed(math.copysign(1.0, op[1]) < 0, spelled)
        elif tag == "str":
            item = (quoted(op[1]), _ATOM)
        elif tag == "bool":
            item = ("true" if op[1] else "false", _ATOM)
        elif tag == "ref":
            item = ("_", _ATOM)
        elif tag == "binder":
            item = (names.binder(op[1]), _ATOM)
        elif tag == "name":
            _check_names(problems, op[1])
            item = (op[1], _ATOM)
        elif tag == "path":
            item = (op[1], _ATOM)
        elif tag == "library":
            _check_names(problems, op[1], op[2])
            item = (f"{op[1]}.{op[2]}", _ATOM)
        elif tag == "index":
            item = (names.index(op[1]), _ATOM)
        elif tag == "unary":
            item = (f"{op[1]}{_wrap(stack.pop(), _UNARY)}", _UNARY)
        elif tag == "binary":
            right = stack.pop()
            left = stack.pop()
            precedence = _PRECEDENCE[op[1]]
            low, high = (_SUM, _SUM) if precedence == _COMPARISON else (precedence, precedence + 1)
            item = (f"{_wrap(left, low)} {op[1]} {_wrap(right, high)}", precedence)
        elif tag == "is":
            _check_names(problems, op[1])
            item = (f"{_wrap(stack.pop(), _SUM)} is {op[1]}", _COMPARISON)
        elif tag == "member":
            # A path of names, such as the one from a handle's member.
            _check_names(problems, *op[1].split("."))
            item = (f"{_wrap(stack.pop(), _ATOM)}.{op[1]}", _ATOM)
        elif tag == "member_of":
            item = (f"{_wrap(stack.pop(), _ATOM)}._", _ATOM)
        elif tag == "at":
            index = _wrap(stack.pop(), _OR)
            item = (f"{_wrap(stack.pop(), _ATOM)}[{index}]", _ATOM)
        elif tag == "call":
            item = (f"{op[1]}({_wrap(stack.pop(), _OR)})", _ATOM)
        elif tag == "comprehension":
            body = _wrap(stack.pop(), _OR)
            condition = f" where {_wrap(stack.pop(), _OR)}" if op[4] else ""
            domain = _wrap(stack.pop(), _OR)
            binder = names.binder(op[2])
            _check_names(problems, binder)
            item = (f"{op[1]}({binder} in {domain}{condition}: {body})", _ATOM)
        else:
            raise AssertionError(f"unknown operation {tag}")
        stack.append(item)
    text = _wrap(stack.pop(), _MINIMUM[level]) if stack else ""
    if level == COUNT and _starts_with_key(text):
        text = f"({text})"
    return text, problems
