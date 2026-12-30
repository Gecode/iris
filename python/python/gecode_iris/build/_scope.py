"""Blocks and their statements, sections, choices and the builder itself."""

from __future__ import annotations

from collections.abc import Callable, Iterable, Sequence
from types import TracebackType
from typing import Any, Generic, TypeVar

from gecode_iris._error import CallSite, Error
from gecode_iris._handle import AccessError, check
from gecode_iris._native import Library, Spec
from gecode_iris.build._error import BuildError, Issue
from gecode_iris.build._expr import _of_kind, described, kind_of, operand
from gecode_iris.build._handle import Field, make, parse
from gecode_iris.build._pattern import check_pattern, pattern_tokens
from gecode_iris.build._print import name_problem, quoted, render
from gecode_iris.build._reader import (
    DiscardRead,
    Read,
    Reader,
    _Discard,
    _Inline,
    _Named,
    deeper,
    handle,
    named,
    read_class,
)
from gecode_iris.build._site import caller
from gecode_iris.build._state import ATOM, COUNT, EXPR, SUM, State, Token

_O = TypeVar("_O")
_P = TypeVar("_P")


def checked_name(state: State, name: str, site: CallSite) -> str:
    if not isinstance(name, str):
        raise TypeError(f"a name is a str, not {type(name).__name__}")
    problem = name_problem(name)
    if problem is not None:
        state.issue("printable", problem, site)
    return name


def _resolved(state: State, scope: int, tokens: Iterable[Token], site: CallSite) -> list[Token]:
    return [
        ("expr", state.resolve(scope, token[1], site), token[2]) if token[0] == "expr" else token
        for token in tokens
    ]


def _scalar(reader: object, what: str) -> Reader:
    if not isinstance(reader, Reader) or reader._arrays != 0 or reader._value == "record":
        raise TypeError(f"{what} takes a scalar reader, such as ib.int_")
    return reader


class Scope(Generic[_O]):
    """An open block: its statements become fields of one record. Its class
    names the arrays between the root and that record, and its type
    argument whether the record can be absent.

    A block from a reader is entered with ``with``; its statements go to it
    only inside, and ``record`` is the handle of the field it reads.
    """

    __slots__ = (
        "_depth",
        "_enter",
        "_exit",
        "_id",
        "_maybe",
        "_pattern",
        "_record",
        "_site",
        "_state",
    )

    def __init__(
        self,
        state: State,
        depth: int | None,
        maybe: bool,
        site: CallSite,
        enter: Callable[[Scope[Any]], None] | None = None,
        exit: Callable[[Scope[Any]], None] | None = None,
    ) -> None:
        self._state = state
        self._depth = depth
        self._maybe = maybe
        self._site = site
        self._enter = enter
        self._exit = exit
        self._id: int | None = None
        self._pattern: int | None = None
        self._record: Field[Any] | None = None

    def __repr__(self) -> str:
        return f"<{type(self).__name__}>"

    @classmethod
    def _opened(
        cls, read: Read[Any], tokens: Sequence[Token], slot: bool, block: bool, depth: int | None
    ) -> Scope[Any]:
        """The block a reader opens: entering it finishes the reader."""
        if read._target is None:
            read._take()

        def enter(scope: Scope[Any]) -> None:
            read._push(tokens)
            state = read._state
            if slot:
                scope._pattern = state.slot()
                state.tokens.append(("slot", scope._pattern))
            out, record = read._finish("record", True)
            assert record is not None
            scope._record = out
            scope._id = state.scope(read._scope, record)
            if block:
                state.tokens.append(("open",))

        def exit(scope: Scope[Any]) -> None:
            if block:
                scope._state.tokens.append(("close",))

        return scope_class(depth)(read._state, depth, read._maybe, read._site, enter, exit)

    def __enter__(self) -> Any:
        if self._enter is None or self._id is not None:
            raise RuntimeError("this block is open already; enter a block once")
        self._enter(self)
        assert self._id is not None
        self._state.open.append(self._id)
        return self

    def __exit__(
        self,
        kind: type[BaseException] | None,
        error: BaseException | None,
        traceback: TracebackType | None,
    ) -> None:
        state = self._state
        state.open.pop()
        if self._pattern is not None and state.slots[self._pattern] is None:
            state.issue(
                "scope",
                "this pattern reader needs its pattern; give it with `pattern`",
                self._site,
            )
        if self._exit is not None:
            self._exit(self)

    @property
    def _scope(self) -> int:
        if self._id is None:
            raise RuntimeError("enter this block with `with` before writing its statements")
        return self._id

    @property
    def record(self) -> Any:
        """The handle of the field whose record this block reads."""
        if self._record is None:
            raise AttributeError("this block reads no field of its own")
        return self._record

    def _statement(self, site: CallSite, tokens: Iterable[Token]) -> None:
        state = self._state
        scope = self._scope
        state.check_open(scope, site)
        state.tokens.append(("statement", site))
        state.tokens.extend(_resolved(state, scope, tokens, site))

    def field(self, name: str) -> Any:
        """``name: reader``: a field, finished by its reader."""
        site = caller()
        checked_name(self._state, name, site)
        return Read._begin(
            self._state, self._scope, _Named(name), site, f"{name}: ", self._depth, self._maybe
        )

    def discard(self) -> Any:
        """``_: reader``: a read whose value is not kept."""
        return DiscardRead._begin(self._state, self._scope, _Discard(), caller(), "_: ", None, True)

    def _define(self, name: str, kind: str, site: CallSite) -> Any:
        state = self._state
        return state.origin(state.define(self._scope, name, kind, site))

    def compute(self, name: str, value: object, *, as_: Any = None) -> Any:
        """``name = expr``: a computed field. Its handle has the depth and
        presence of the block, unless ``as_`` gives its handle type, such as
        ``ib.IntField[list[int]]`` for a copy of the projection ``xs.x``.
        ``build()`` checks the handle against the reader spec's schema."""
        site = caller()
        checked_name(self._state, name, site)
        kind = kind_of(value)
        if as_ is None:
            depth, maybe = self._depth, self._maybe
        else:
            _, kind, depth, maybe = parse(as_)
        self._statement(
            site, (("text", f"{name} = "), ("expr", operand(value, kind_of(value)), EXPR))
        )
        origin = self._define(name, "field", site)
        state = self._state
        record = state.scopes[self._scope].record
        return handle(state, record, state.path(record, name), origin, site, kind, depth, maybe)

    def let(self, name: str, value: object) -> Any:
        """``let name = expr``: a value for later expressions, absent from the
        result. It returns an expression, not a handle."""
        site = caller()
        checked_name(self._state, name, site)
        kind = kind_of(value)
        self._statement(site, (("text", f"let {name} = "), ("expr", operand(value, kind), EXPR)))
        return _of_kind(kind, (("ref", self._define(name, "local", site)),))

    def define_type(self, name: str, body: Callable[[Any], Any]) -> Any:
        """``type Name = reader``: a reader used by its name later. ``body``
        gets the reader to finish and returns its handle, whose value type
        and arrays the named reader keeps."""
        site = caller()
        state = self._state
        checked_name(state, name, site)
        scope = self._scope
        state.check_open(scope, site)
        state.tokens.append(("statement", site))
        state.tokens.append(("text", f"type {name} = "))
        record = state.detached_record(state.scopes[scope].record)
        reader = state.begin_reader(site, scope)
        target = _Inline((), ("declared", ()), record, record)
        result = body(read_class(0)(state, scope, scope, reader, site, target, 0, False))
        if not isinstance(result, Field):
            raise TypeError("the body of define_type returns the handle of its reader")
        self._define(name, "type", site)
        return named(name, result)

    def check(self, condition: object, message: str) -> None:
        """``check cond "message"``: fail the read with ``message`` unless
        ``cond`` holds."""
        self._statement(
            caller(),
            (
                ("text", "check "),
                ("expr", operand(condition, "bool"), EXPR),
                ("text", f" {quoted(message)}"),
            ),
        )

    def check_at(self, condition: object, at: object, message: str) -> None:
        """``check cond at path "message"``: as ``check``, reported at the
        field ``at``."""
        self._statement(
            caller(),
            (
                ("text", "check "),
                ("expr", operand(condition, "bool"), EXPR),
                ("text", " at "),
                ("expr", operand(at, kind_of(at)), ATOM),
                ("text", f" {quoted(message)}"),
            ),
        )

    def expect(self, text: str) -> None:
        """``expect "text"``: the next token is ``text``."""
        self._statement(caller(), (("text", f"expect {quoted(text)}"),))

    def skip_blank_lines(self) -> None:
        """``skip blank lines``."""
        self._statement(caller(), (("text", "skip blank lines"),))

    def line(self, pattern: object) -> None:
        """``line "pattern"``: one line, whose captures become fields of this
        record."""
        site = caller()
        parts = check_pattern(pattern)
        self._statement(site, (("text", "line "),))
        self._state.tokens.extend(pattern_tokens(parts, self._state, self._scope, site))

    def line_block(self) -> Any:
        """``line { ... }``: one line read by a block, entered with
        ``with``, whose fields join this record."""
        site = caller()
        outer = self
        first = 0

        def enter(scope: Scope[Any]) -> None:
            nonlocal first
            outer._statement(site, (("text", "line "), ("open",)))
            state = outer._state
            scope._id = state.scope(outer._scope, state.scopes[outer._scope].record)
            first = len(state.definitions)

        def exit(scope: Scope[Any]) -> None:
            state = outer._state
            for definition in range(first, len(state.definitions)):
                found = state.definitions[definition]
                if found.scope == scope._id and found.kind == "field":
                    state.export(outer._scope, definition)
            state.tokens.append(("close",))

        return scope_class(self._depth)(self._state, self._depth, self._maybe, site, enter, exit)

    def line_of(self, text: str) -> None:
        """``line of "*"``: a line of copies of one text."""
        self._statement(caller(), (("text", f"line of {quoted(text)}"),))

    def capture(self, name: str, reader: Reader) -> Any:
        """A capture for a pattern of this block: a field of its record that
        the pattern reads with the scalar ``reader``."""
        site = caller()
        state = self._state
        checked_name(state, name, site)
        scalar = _scalar(reader, "capture")
        tokens = _resolved(state, self._scope, scalar._tokens, site)
        definition = state.define(self._scope, name, "field", site)
        state.captures.append([definition, tokens, False])
        record = state.scopes[self._scope].record
        return handle(
            state,
            record,
            state.path(record, name),
            state.origin(definition),
            site,
            scalar._value,
            self._depth,
            self._maybe,
        )

    def pattern(self, pattern: object) -> None:
        """The pattern of a pattern reader or a choice branch."""
        site = caller()
        parts = check_pattern(pattern)
        state = self._state
        if self._pattern is None:
            state.issue(
                "scope", "this block takes no pattern; use `line` for a line statement", site
            )
            return
        state.fill(self._pattern, pattern_tokens(parts, state, self._scope, site), site)

    def required(self, field: Any) -> Any:
        """The same handle, asserted to be present whenever a read succeeds.
        ``build()`` checks the assertion against the reader spec's schema."""
        if not isinstance(field, Field):
            raise TypeError(f"required takes a builder's handle, not {described(field)}")
        state = self._state
        origin = field._origin
        record = 0
        if origin[0] == "definition" and origin[1] == state.id:
            record = state.definitions[origin[2]].record
        state.returned_handle(
            record, field._path, origin, caller(), field._value, field._depth, False
        )
        return make(field._path, origin, field._value, field._depth, False)

    def sections(self, until: Until, *, skip_other: bool = False) -> Any:
        """``sections until ...``: sections in any order, each starting at
        one of its arm's labels, written in a ``with`` block of arms."""
        if not isinstance(until, Until):
            raise TypeError("sections takes ib.until(pattern) or ib.eof()")
        return arms_class(self._depth)(self, until, skip_other, caller())


class Scope0(Scope[_O]):
    """A block at depth 0."""

    __slots__ = ()


class Scope1(Scope[_O]):
    """A block below 1 array."""

    __slots__ = ()


class Scope2(Scope[_O]):
    """A block below 2 arrays."""

    __slots__ = ()


class Scope3(Scope[_O]):
    """A block below 3 arrays."""

    __slots__ = ()


class Scope4(Scope[_O]):
    """A block below 4 arrays."""

    __slots__ = ()


class Scope5(Scope[_O]):
    """A block below 5 arrays."""

    __slots__ = ()


class Scope6(Scope[_O]):
    """A block below 6 arrays."""

    __slots__ = ()


class Scope7(Scope[_O]):
    """A block below 7 arrays."""

    __slots__ = ()


class Scope8(Scope[_O]):
    """A block below 8 arrays."""

    __slots__ = ()


class ScopeN(Scope[_O]):
    """A block below more than 8 arrays, whose handles are ``DynField``."""

    __slots__ = ()


_SCOPES: tuple[type[Scope[Any]], ...] = (
    Scope0,
    Scope1,
    Scope2,
    Scope3,
    Scope4,
    Scope5,
    Scope6,
    Scope7,
    Scope8,
)


def scope_class(depth: int | None) -> type[Scope[Any]]:
    return ScopeN if depth is None else _SCOPES[depth]


class Until:
    """Where ``sections`` stop: ``until eof``, or a line matching a pattern
    whose captures become fields after the arms."""

    __slots__ = ("_parts",)

    def __init__(self, parts: list[object] | None) -> None:
        self._parts = parts

    def __repr__(self) -> str:
        return "ib.eof()" if self._parts is None else "<Until>"


def eof() -> Until:
    """``until eof``."""
    return Until(None)


def until(pattern: object) -> Until:
    """``until "pattern"``."""
    return Until(check_pattern(pattern))


class Arms(Generic[_O]):
    """The arms of a ``sections`` statement, entered with ``with``."""

    __slots__ = ("_id", "_parent", "_site", "_skip_other", "_until")

    def __init__(self, parent: Scope[Any], until: Until, skip_other: bool, site: CallSite) -> None:
        self._parent = parent
        self._until = until
        self._skip_other = skip_other
        self._site = site
        self._id: int | None = None

    def __repr__(self) -> str:
        return f"<{type(self).__name__}>"

    def __enter__(self) -> Any:
        if self._id is not None:
            raise RuntimeError("these sections are open already; enter them once")
        parent = self._parent
        parent._statement(self._site, (("text", "sections until "),))
        state = parent._state
        if self._until._parts is None:
            state.tokens.append(("text", "eof"))
        else:
            state.tokens.extend(
                pattern_tokens(self._until._parts, state, parent._scope, self._site)
            )
        if self._skip_other:
            state.tokens.append(("text", " skip other"))
        state.tokens.append(("open",))
        self._id = state.scope(parent._scope, state.scopes[parent._scope].record)
        state.open.append(self._id)
        return self

    def __exit__(
        self,
        kind: type[BaseException] | None,
        error: BaseException | None,
        traceback: TracebackType | None,
    ) -> None:
        state = self._parent._state
        state.open.pop()
        state.tokens.append(("close",))

    @property
    def _scope(self) -> int:
        if self._id is None:
            raise RuntimeError("enter the sections with `with` before writing their arms")
        return self._id

    def arm(self, name: str, *labels: str) -> Any:
        """``name: "LABEL" | "ALIAS" ...``: an arm, finished by its reader."""
        site = caller()
        checked_name(self._parent._state, name, site)
        return arm_class(self._parent._depth)(
            self, name, labels, (), site, self._parent._depth, self._parent._maybe
        )

    def discard(self, *labels: str) -> DiscardArm:
        """``_: "LABEL" | "ALIAS" ...``: an arm whose value is not kept."""
        site = caller()
        return DiscardArm(
            Arm(self, "_", labels, (), site, self._parent._depth, self._parent._maybe)
        )

    def _begin(self, site: CallSite, tokens: Iterable[Token]) -> None:
        state = self._parent._state
        scope = self._scope
        state.check_open(scope, site)
        state.tokens.append(("statement", site))
        state.tokens.extend(_resolved(state, scope, tokens, site))

    def _define(self, name: str, opens: bool, site: CallSite) -> _Inline:
        """Define the field of an arm, and the record it opens."""
        state = self._parent._state
        definition = state.define(self._scope, name, "field", site)
        state.export(self._parent._scope, definition)
        parent = state.scopes[self._scope].record
        own = state.record(parent, name) if opens else None
        state.definitions[definition].own = own
        return _Inline(
            state.path(parent, name),
            state.origin(definition),
            own if own is not None else parent,
            parent,
        )

    def _field(
        self, name: str, value: str, opens: bool, site: CallSite, depth: int | None, maybe: bool
    ) -> tuple[Field[Any], int]:
        inline = self._define(name, opens, site)
        out = handle(
            self._parent._state,
            inline.parent,
            inline.path,
            inline.origin,
            site,
            value,
            depth,
            maybe,
        )
        return out, inline.record


class Arms0(Arms[_O]):
    __slots__ = ()


class Arms1(Arms[_O]):
    __slots__ = ()


class Arms2(Arms[_O]):
    __slots__ = ()


class Arms3(Arms[_O]):
    __slots__ = ()


class Arms4(Arms[_O]):
    __slots__ = ()


class Arms5(Arms[_O]):
    __slots__ = ()


class Arms6(Arms[_O]):
    __slots__ = ()


class Arms7(Arms[_O]):
    __slots__ = ()


class Arms8(Arms[_O]):
    __slots__ = ()


class ArmsN(Arms[_O]):
    __slots__ = ()


_ARMS: tuple[type[Arms[Any]], ...] = (
    Arms0,
    Arms1,
    Arms2,
    Arms3,
    Arms4,
    Arms5,
    Arms6,
    Arms7,
    Arms8,
)


def arms_class(depth: int | None) -> type[Arms[Any]]:
    return ArmsN if depth is None else _ARMS[depth]


class Arm(Generic[_O, _P]):
    """One arm being written. Its class names the depth of its field so
    far; ``_O`` is the presence of the block and ``_P`` of the arm."""

    __slots__ = ("_arms", "_depth", "_labels", "_maybe", "_modifier", "_name", "_site")

    def __init__(
        self,
        arms: Arms[Any],
        name: str,
        labels: Sequence[str],
        modifier: tuple[Token, ...],
        site: CallSite,
        depth: int | None,
        maybe: bool,
    ) -> None:
        self._arms = arms
        self._name = name
        self._labels = " | ".join(quoted(label) for label in labels)
        self._modifier = modifier
        self._site = site
        self._depth = depth
        self._maybe = maybe

    def __repr__(self) -> str:
        return f"<{type(self).__name__}>"

    def _modify(self, tokens: tuple[Token, ...], arrays: int, maybe: bool) -> Any:
        depth = deeper(self._depth, arrays)
        moved = arm_class(depth).__new__(arm_class(depth))
        moved._arms = self._arms
        moved._name = self._name
        moved._labels = self._labels
        moved._modifier = self._modifier + tokens
        moved._site = self._site
        moved._depth = depth
        moved._maybe = maybe
        return moved

    def optional(self) -> Any:
        """``optional``: the section may be missing."""
        return self._modify((("text", "optional "),), 0, True)

    def many(self) -> Any:
        """``many``: any number of these sections, in order."""
        return self._modify((("text", "many "),), 1, self._maybe)

    def required_when(self, condition: object) -> Any:
        """``required when cond``: the section must be present when ``cond``
        holds, and may be missing otherwise."""
        return self._modify(
            (
                ("text", "required when "),
                ("expr", operand(condition, "bool"), EXPR),
                ("text", " "),
            ),
            0,
            True,
        )

    def _head(self, after: bool) -> list[Token]:
        word = "after " if after else ""
        return [*self._modifier, ("text", f"{self._name}: {word}{self._labels} ")]

    @property
    def _outer(self) -> bool:
        """Whether the block of the sections can be absent."""
        return self._arms._parent._maybe

    def read(self, reader: Reader) -> Any:
        """``name: "LABEL" reader``."""
        if not isinstance(reader, Reader):
            raise TypeError(f"read takes a reader, not {type(reader).__name__}")
        self._arms._begin(self._site, [*self._head(False), *reader._tokens])
        depth = deeper(self._depth, reader._arrays)
        return self._arms._field(self._name, reader._value, False, self._site, depth, self._maybe)[
            0
        ]

    def read_or(self, reader: Reader, default: object) -> Any:
        """``name: "LABEL" scalar default value``: the value when the section
        is missing."""
        scalar = _scalar(reader, "read_or")
        self._arms._begin(
            self._site,
            [
                *self._head(False),
                *scalar._tokens,
                ("text", " default "),
                ("expr", operand(default, scalar._value), ATOM),
            ],
        )
        return self._arms._field(
            self._name, scalar._value, False, self._site, self._depth, self._outer
        )[0]

    def block(self) -> Any:
        """``name: "LABEL" { ... }``, entered with ``with``; ``record`` is
        the arm's handle."""
        return self._block(self._head(False), self._depth, self._maybe)

    def _block(self, head: list[Token], depth: int | None, maybe: bool) -> Scope[Any]:
        arms = self._arms

        def enter(scope: Scope[Any]) -> None:
            arms._begin(self._site, [*head, ("open",)])
            field, record = arms._field(self._name, "record", True, self._site, depth, maybe)
            scope._record = field
            scope._id = arms._parent._state.scope(arms._scope, record)

        def exit(scope: Scope[Any]) -> None:
            scope._state.tokens.append(("close",))

        return scope_class(depth)(arms._parent._state, depth, maybe, self._site, enter, exit)

    def inline(self) -> Any:
        """``name: "LABEL" reader``, with a reader written with prefixes or a
        block, such as ``[n] int``, a ``choice`` or an ``if``, returned to be
        finished. It reads the rest of the label's line."""
        return self._reader(self._head(False), self._depth, self._maybe)

    def after(self) -> Any:
        """``name: after "LABEL" reader``: the section's reader, returned to
        be finished, starts after its label line."""
        return self._reader(self._head(True), self._depth, self._maybe)

    def _reader(self, head: Iterable[Token], depth: int | None, maybe: bool) -> Any:
        arms = self._arms
        arms._begin(self._site, head)
        inline = arms._define(self._name, True, self._site)
        state = arms._parent._state
        reader = state.begin_reader(self._site, arms._scope)
        return read_class(depth)(
            state, arms._scope, arms._scope, reader, self._site, inline, depth, maybe
        )

    def keyed(self, low: object, high: object) -> KeyedArm[Any]:
        """``name: "LABEL" keyed lo..hi of ...``: sections keyed by a number
        in the label's line, one element per key."""
        tokens = (
            *self._head(False),
            ("text", "keyed "),
            ("expr", operand(low, "int"), SUM),
            ("text", ".."),
            ("expr", operand(high, "int"), SUM),
            ("text", " of "),
        )
        return keyed_class(deeper(self._depth, 1))(self, tokens)


class Arm0(Arm[_O, _P]):
    __slots__ = ()


class Arm1(Arm[_O, _P]):
    __slots__ = ()


class Arm2(Arm[_O, _P]):
    __slots__ = ()


class Arm3(Arm[_O, _P]):
    __slots__ = ()


class Arm4(Arm[_O, _P]):
    __slots__ = ()


class Arm5(Arm[_O, _P]):
    __slots__ = ()


class Arm6(Arm[_O, _P]):
    __slots__ = ()


class Arm7(Arm[_O, _P]):
    __slots__ = ()


class Arm8(Arm[_O, _P]):
    __slots__ = ()


class ArmN(Arm[_O, _P]):
    __slots__ = ()


_ARM: tuple[type[Arm[Any, Any]], ...] = (Arm0, Arm1, Arm2, Arm3, Arm4, Arm5, Arm6, Arm7, Arm8)


def arm_class(depth: int | None) -> type[Arm[Any, Any]]:
    return ArmN if depth is None else _ARM[depth]


class KeyedArm(Generic[_O]):
    """A keyed arm being written: a slot without a section is absent unless
    the arm has a default."""

    __slots__ = ("_arm", "_depth", "_tokens")

    def __init__(self, arm: Arm[Any, Any], tokens: tuple[Token, ...]) -> None:
        self._arm = arm
        self._tokens = tokens
        self._depth = deeper(arm._depth, 1)

    def __repr__(self) -> str:
        return f"<{type(self).__name__}>"

    def read(self, reader: Reader) -> Any:
        """``... of reader``, with a reader written without a block."""
        if not isinstance(reader, Reader):
            raise TypeError(f"a keyed arm takes a reader, not {type(reader).__name__}")
        arm = self._arm
        arm._arms._begin(arm._site, [*self._tokens, *reader._tokens])
        depth = deeper(self._depth, reader._arrays)
        return arm._arms._field(arm._name, reader._value, False, arm._site, depth, True)[0]

    def read_or(self, reader: Reader, default: object) -> Any:
        """``... of scalar default value``."""
        arm = self._arm
        scalar = _scalar(reader, "a keyed arm")
        arm._arms._begin(
            arm._site,
            [
                *self._tokens,
                *scalar._tokens,
                ("text", " default "),
                ("expr", operand(default, scalar._value), ATOM),
            ],
        )
        return arm._arms._field(
            arm._name, scalar._value, False, arm._site, self._depth, arm._outer
        )[0]

    def block(self) -> Any:
        """``... of { ... }``, entered with ``with``."""
        return self._arm._block(list(self._tokens), self._depth, True)

    def inline(self) -> Any:
        """``... of reader``, with a reader written with prefixes or a block,
        such as ``[n] int``, returned to be finished."""
        return self._arm._reader(self._tokens, self._depth, True)


class KeyedArm0(KeyedArm[_O]):
    __slots__ = ()


class KeyedArm1(KeyedArm[_O]):
    __slots__ = ()


class KeyedArm2(KeyedArm[_O]):
    __slots__ = ()


class KeyedArm3(KeyedArm[_O]):
    __slots__ = ()


class KeyedArm4(KeyedArm[_O]):
    __slots__ = ()


class KeyedArm5(KeyedArm[_O]):
    __slots__ = ()


class KeyedArm6(KeyedArm[_O]):
    __slots__ = ()


class KeyedArm7(KeyedArm[_O]):
    __slots__ = ()


class KeyedArm8(KeyedArm[_O]):
    __slots__ = ()


class KeyedArmN(KeyedArm[_O]):
    __slots__ = ()


_KEYED: tuple[type[KeyedArm[Any]], ...] = (
    KeyedArm0,
    KeyedArm1,
    KeyedArm2,
    KeyedArm3,
    KeyedArm4,
    KeyedArm5,
    KeyedArm6,
    KeyedArm7,
    KeyedArm8,
)


def keyed_class(depth: int | None) -> type[KeyedArm[Any]]:
    return KeyedArmN if depth is None else _KEYED[depth]


class DiscardArm:
    """An arm whose value is not kept, ``_: "LABEL" reader``. It defines no
    field, so its readers return no handle."""

    __slots__ = ("_arm",)

    def __init__(self, arm: Arm[Any, Any]) -> None:
        self._arm = arm

    def __repr__(self) -> str:
        return "<DiscardArm>"

    def optional(self) -> DiscardArm:
        """``optional``: the section may be missing."""
        return DiscardArm(self._arm.optional())

    def many(self) -> DiscardArm:
        """``many``: any number of these sections, in order."""
        return DiscardArm(self._arm.many())

    def required_when(self, condition: object) -> DiscardArm:
        """``required when cond``."""
        return DiscardArm(self._arm.required_when(condition))

    def read(self, reader: Reader) -> None:
        """``_: "LABEL" reader``."""
        _discard_read(self._arm, self._arm._head(False), reader)

    def read_or(self, reader: Reader, default: object) -> None:
        """``_: "LABEL" scalar default value``."""
        _discard_read_or(self._arm, self._arm._head(False), reader, default)

    def block(self) -> ScopeN[Any]:
        """``_: "LABEL" { ... }``, entered with ``with``."""
        return _discard_block(self._arm, self._arm._head(False))

    def inline(self) -> Any:
        """``_: "LABEL" reader``, with a reader written with prefixes or a
        block, returned to be finished."""
        return _discard_reader(self._arm, self._arm._head(False))

    def after(self) -> Any:
        """``_: after "LABEL" reader``: the section's reader, returned to be
        finished, starts after its label line."""
        return _discard_reader(self._arm, self._arm._head(True))

    def keyed(self, low: object, high: object) -> KeyedDiscardArm:
        """``_: "LABEL" keyed lo..hi of ...``."""
        return KeyedDiscardArm(self._arm.keyed(low, high))


class KeyedDiscardArm:
    """A keyed arm whose value is not kept, ``_: "LABEL" keyed lo..hi of
    ...``. Its readers return no handle."""

    __slots__ = ("_keyed",)

    def __init__(self, keyed: KeyedArm[Any]) -> None:
        self._keyed = keyed

    def __repr__(self) -> str:
        return "<KeyedDiscardArm>"

    def read(self, reader: Reader) -> None:
        """``... of reader``, with a reader written without a block."""
        _discard_read(self._keyed._arm, self._keyed._tokens, reader)

    def read_or(self, reader: Reader, default: object) -> None:
        """``... of scalar default value``."""
        _discard_read_or(self._keyed._arm, self._keyed._tokens, reader, default)

    def block(self) -> ScopeN[Any]:
        """``... of { ... }``, entered with ``with``."""
        return _discard_block(self._keyed._arm, self._keyed._tokens)

    def inline(self) -> Any:
        """``... of reader``, with a reader written with prefixes or a block,
        returned to be finished."""
        return _discard_reader(self._keyed._arm, self._keyed._tokens)


def _discard_read(arm: Arm[Any, Any], head: Iterable[Token], reader: Reader) -> None:
    if not isinstance(reader, Reader):
        raise TypeError(f"read takes a reader, not {type(reader).__name__}")
    arm._arms._begin(arm._site, [*head, *reader._tokens])


def _discard_read_or(
    arm: Arm[Any, Any], head: Iterable[Token], reader: Reader, default: object
) -> None:
    scalar = _scalar(reader, "read_or")
    arm._arms._begin(
        arm._site,
        [
            *head,
            *scalar._tokens,
            ("text", " default "),
            ("expr", operand(default, scalar._value), ATOM),
        ],
    )


def _discard_reader(arm: Arm[Any, Any], head: Iterable[Token]) -> Any:
    arms = arm._arms
    arms._begin(arm._site, head)
    state = arms._parent._state
    reader = state.begin_reader(arm._site, arms._scope)
    return DiscardRead(state, arms._scope, arms._scope, reader, arm._site, _Discard(), None, True)


def _discard_block(arm: Arm[Any, Any], head: Iterable[Token]) -> ScopeN[Any]:
    arms = arm._arms

    def enter(scope: Scope[Any]) -> None:
        arms._begin(arm._site, [*head, ("open",)])
        state = arms._parent._state
        record = state.record(state.scopes[arms._scope].record, "_")
        scope._id = state.scope(arms._scope, record)

    def exit(scope: Scope[Any]) -> None:
        scope._state.tokens.append(("close",))

    return ScopeN(arms._parent._state, None, True, arm._site, enter, exit)


class Choice(Generic[_O]):
    """The branches of a ``choice``, entered with ``with``. ``record`` is
    the handle of the variant field."""

    __slots__ = ("_depth", "_id", "_read", "_record", "_record_id", "_site", "_state")

    def __init__(self, read: Read[Any]) -> None:
        if read._target is None:
            read._take()
        self._read = read
        self._state = read._state
        self._site = read._site
        self._depth = read._depth
        self._id: int | None = None
        self._record: Field[Any] | None = None
        self._record_id = 0

    def __repr__(self) -> str:
        return f"<{type(self).__name__}>"

    def __enter__(self) -> Any:
        if self._id is not None:
            raise RuntimeError("this choice is open already; enter it once")
        read = self._read
        read._push((("text", "choice"),))
        out, record = read._finish("record", True)
        assert record is not None
        self._record = out
        self._record_id = record
        self._state.tokens.append(("open",))
        self._id = self._state.scope(read._scope, record)
        self._state.open.append(self._id)
        return self

    def __exit__(
        self,
        kind: type[BaseException] | None,
        error: BaseException | None,
        traceback: TracebackType | None,
    ) -> None:
        self._state.open.pop()
        self._state.tokens.append(("close",))

    @property
    def record(self) -> Any:
        """The handle of the variant field."""
        if self._record is None:
            raise RuntimeError("enter the choice with `with` first")
        return self._record

    def _branch(self, site: CallSite, line: bool | None, tag: str) -> Any:
        if self._id is None:
            raise RuntimeError("enter the choice with `with` before writing its branches")
        choice = self._id

        def enter(scope: Scope[Any]) -> None:
            state = self._state
            checked_name(state, tag, site)
            state.check_open(choice, site)
            state.tokens.append(("statement", site))
            if line is None:
                state.tokens.append(("text", "otherwise"))
            else:
                if line:
                    state.tokens.append(("text", "line "))
                scope._pattern = state.slot()
                state.tokens.append(("slot", scope._pattern))
            state.tokens.append(("text", f" => {tag}"))
            state.tokens.append(("open",))
            scope._id = state.scope(choice, self._record_id, tag)

        def exit(scope: Scope[Any]) -> None:
            scope._state.tokens.append(("close",))

        return scope_class(self._depth)(self._state, self._depth, True, site, enter, exit)

    def token(self, tag: str) -> Any:
        """``"pattern" => tag { ... }``: a branch that matches one token,
        entered with ``with``. Give the pattern with ``pattern``."""
        return self._branch(caller(), False, tag)

    def line(self, tag: str) -> Any:
        """``line "pattern" => tag { ... }``: a branch that matches a whole
        line."""
        return self._branch(caller(), True, tag)

    def otherwise(self, tag: str) -> Any:
        """``otherwise => tag { ... }``: the branch when no other matches."""
        return self._branch(caller(), None, tag)


class Choice0(Choice[_O]):
    __slots__ = ()


class Choice1(Choice[_O]):
    __slots__ = ()


class Choice2(Choice[_O]):
    __slots__ = ()


class Choice3(Choice[_O]):
    __slots__ = ()


class Choice4(Choice[_O]):
    __slots__ = ()


class Choice5(Choice[_O]):
    __slots__ = ()


class Choice6(Choice[_O]):
    __slots__ = ()


class Choice7(Choice[_O]):
    __slots__ = ()


class Choice8(Choice[_O]):
    __slots__ = ()


class ChoiceN(Choice[_O]):
    __slots__ = ()


_CHOICES: tuple[type[Choice[Any]], ...] = (
    Choice0,
    Choice1,
    Choice2,
    Choice3,
    Choice4,
    Choice5,
    Choice6,
    Choice7,
    Choice8,
)


def choice_class(depth: int | None) -> type[Choice[Any]]:
    return ChoiceN if depth is None else _CHOICES[depth]


class Instances(Scope0[Any]):
    """The block of ``instances``, entered with ``with``, whose fields
    belong to each instance."""

    __slots__ = ("_count", "_key")

    def __init__(self, builder: SpecBuilder, site: CallSite) -> None:
        def enter(scope: Scope[Any]) -> None:
            assert isinstance(scope, Instances)
            builder._statement(site, (("text", "instances"),))
            state = builder._state
            scope._count = state.slot()
            scope._key = state.slot()
            state.tokens.append(("slot", scope._count))
            state.tokens.append(("slot", scope._key))
            state.tokens.append(("open",))
            scope._id = state.scope(0, 0)

        def exit(scope: Scope[Any]) -> None:
            assert isinstance(scope, Instances)
            state = scope._state
            for slot in (scope._count, scope._key):
                if state.slots[slot] is None:
                    state.slots[slot] = []
            state.tokens.append(("close",))

        super().__init__(builder._state, 0, False, site, enter, exit)
        self._count = 0
        self._key = 0

    def count(self, count: object) -> None:
        """``instances n { ... }``: exactly ``n`` instances. A count that is a
        path whose first name is ``key`` prints in parentheses,
        ``instances (key)``, since a bare ``key`` there begins the key clause."""
        site = caller()
        ops = self._state.resolve(self._scope, operand(count, "int"), site)
        self._state.fill(self._count, [("text", " "), ("expr", ops, COUNT)], site)

    def key(self, key: object) -> None:
        """``instances key path { ... }``: instances selected by the field
        that the path ``key`` names."""
        site = caller()
        ops = self._state.resolve(self._scope, operand(key, kind_of(key)), site)
        self._state.fill(self._key, [("text", " key "), ("expr", ops, ATOM)], site)


class SpecBuilder(Scope0[Any]):
    """A reader spec being built. Its statements go to the root block; the
    settings are its own methods. Errors of the built spec name
    ``origin``."""

    __slots__ = ("_origin",)

    def __init__(self, origin: str = "builder") -> None:
        super().__init__(State(), 0, False, caller())
        self._id = 0
        self._origin = origin

    def __enter__(self) -> Any:
        raise RuntimeError("a SpecBuilder is open already; it needs no `with`")

    def _setting(self, site: CallSite, text: str) -> SpecBuilder:
        self._statement(site, (("text", text),))
        return self

    def format(self, name: str) -> SpecBuilder:
        """``format "name"``."""
        return self._setting(caller(), f"format {quoted(name)}")

    def comment(self, *prefixes: str) -> SpecBuilder:
        """``comment "#" "%"``: lines that start with one of ``prefixes`` are
        comments."""
        return self._setting(caller(), "comment " + " ".join(quoted(p) for p in prefixes))

    def stop(self, text: str) -> SpecBuilder:
        """``stop "text"``: reading stops at a line that is ``text``."""
        return self._setting(caller(), f"stop {quoted(text)}")

    def ignore_blank_lines(self) -> SpecBuilder:
        """``ignore blank lines``."""
        return self._setting(caller(), "ignore blank lines")

    def separators(self, characters: str) -> SpecBuilder:
        """``separators ",;"``: extra characters that separate tokens."""
        return self._setting(caller(), f"separators {quoted(characters)}")

    def _param(self, site: CallSite, name: str, reader: Reader, default: object) -> Any:
        checked_name(self._state, name, site)
        scalar = _scalar(reader, "param")
        tokens: list[Token] = [("text", f"param {name}: "), *scalar._tokens]
        if default is not None:
            tokens.append(("text", " = "))
            tokens.append(("expr", operand(default, scalar._value), EXPR))
        self._statement(site, tokens)
        return _of_kind(scalar._value, (("ref", self._define(name, "param", site)),))

    def param(self, name: str, reader: Reader) -> Any:
        """``param name: scalar``: a value the caller sets for each read, as
        an expression."""
        return self._param(caller(), name, reader, None)

    def param_or(self, name: str, reader: Reader, default: object) -> Any:
        """``param name: scalar = default``."""
        if default is None:
            raise TypeError("param_or takes a default; use param for none")
        return self._param(caller(), name, reader, default)

    def instances(self) -> Instances:
        """``instances { ... }``: the input holds instances, each read by the
        block, entered with ``with``. Set a count and a key with
        ``count`` and ``key``."""
        return Instances(self, caller())

    def source(self) -> str:
        """The text of the reader spec so far."""
        return render(self._state).text

    def build(self, *, libraries: Sequence[Library] = ()) -> Spec:
        """Check the builder, print the reader spec and parse it, with host
        ``libraries`` for qualified names. Raises ``BuildError`` at the call
        site of the first statement that failed."""
        state = self._state
        rendered = render(state)
        text = rendered.text
        issues: list[Issue] = [*state.issues, *rendered.issues]
        for definition, _, bound in state.captures:
            if not bound:
                found = state.definitions[definition]
                issues.append(
                    Issue("reference", f"the capture '{found.name}' is in no pattern", found.site)
                )
        issues.extend(
            Issue("scope", "this reader was left without its final part", site)
            for _, _, site in state.pending
        )
        if issues:
            raise BuildError.from_issue(issues[0], text)
        try:
            spec = Spec._parse_built(text, self._origin, rendered.sites, list(libraries))
        except Error as error:
            raise BuildError.from_error(error, text) from error
        schema = spec.schema
        for returned in state.returned:
            try:
                check(
                    schema,
                    returned.path,
                    returned.value,
                    returned.depth,
                    returned.maybe,
                    returned.arms,
                )
            except AccessError as error:
                raise BuildError.from_issue(
                    _mismatch(returned.path, error, returned.site), text
                ) from None
        return spec


def _mismatch(path: tuple[str, ...], error: AccessError, site: CallSite) -> Issue:
    dotted = ".".join(path)
    if error.reason == "absent":
        return Issue(
            "presence",
            f"'{dotted}' is not present on every successful read, so its handle is `Maybe`",
            site,
        )
    if error.reason == "depth":
        return Issue(
            "handle",
            f"the handle of '{dotted}' has another depth than the arrays its path crosses; "
            "give a computed field its depth with `compute(..., as_=...)`",
            site,
        )
    if error.reason == "value_type":
        return Issue(
            "handle", f"the handle of '{dotted}' has another value type than its field", site
        )
    return Issue("handle", f"the handle of '{dotted}' names no field of the result: {error}", site)


def maybe(field: Any) -> Any:
    """The same handle as possibly absent."""
    if not isinstance(field, Field):
        raise TypeError(f"maybe takes a builder's handle, not {described(field)}")
    return make(field._path, field._origin, field._value, field._depth, True)
