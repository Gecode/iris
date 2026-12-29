"""What a builder has recorded: the text as tokens, and the definitions,
records and lexical scopes that name its handles.

A token is a tuple whose first item names it: ``("statement", site)``
starts a statement, ``("text", text)`` is literal text, ``("expr", ops,
level)`` an expression printed at a precedence level, ``("open",)`` and
``("close",)`` a block, ``("slot", index)`` tokens supplied later, such
as a branch's pattern, and ``("in_string", inside)`` the start or end of a
capture's reader inside a pattern string, whose text is escaped once more,
since the reader is read from the decoded pattern.
"""

from __future__ import annotations

import itertools
from dataclasses import dataclass, field
from typing import Any

from gecode_iris._error import CallSite
from gecode_iris.build._error import BuildErrorKind, Issue
from gecode_iris.build._expr import Op, Ops

Token = tuple[Any, ...]

EXPR = 0
"""Print at any precedence."""
SUM = 1
"""Print as a sum or tighter: a comparison operand or a range bound."""
ATOM = 2
"""Print as an atom: a literal, a path, a call or a parenthesized
expression."""
COUNT = 3
"""Print as the count of ``instances``: an atom, but not a path whose first
name is ``key``, which would begin the key clause instead."""

_builders = itertools.count()


@dataclass
class Definition:
    name: str | None
    """``None`` for an index, which is named when printed."""
    kind: str
    """``field``, ``local``, ``param``, ``type`` or ``index``."""
    scope: int
    record: int
    """The record a field belongs to."""
    site: CallSite
    own: int | None = None
    """The record a field opens, when it is a record or an array of them."""


@dataclass
class RecordNode:
    parent: int | None
    segment: str
    """The field that opens this record, from its parent."""
    detached: bool = False
    """The body of a ``type``, whose paths start at the record itself."""


@dataclass
class LexicalScope:
    parent: int | None
    record: int
    names: list[tuple[str, int]] = field(default_factory=list[tuple[str, int]])
    tag: str | None = None
    """The tag of the choice arm that the scope is the block of."""


@dataclass
class Returned:
    """A handle of a result field that the builder returned, which
    ``build()`` checks against the schema."""

    path: tuple[str, ...]
    site: CallSite
    value: str
    depth: int | None
    maybe: bool
    arms: tuple[str, ...]
    """The tags of the choice arms the field is defined in, outermost
    first."""


class State:
    """Everything one builder records."""

    def __init__(self) -> None:
        self.id = next(_builders)
        self.tokens: list[Token] = []
        self.slots: list[list[Token] | None] = []
        self.definitions: list[Definition] = []
        self.records: list[RecordNode] = [RecordNode(None, "", detached=True)]
        self.scopes: list[LexicalScope] = [LexicalScope(None, 0)]
        self.open: list[int] = [0]
        self.issues: list[Issue] = []
        self.returned: list[Returned] = []
        self.pending: list[tuple[int, int, CallSite]] = []
        """Readers begun and not finished: their number, the scope that
        owns them and their call sites."""
        self.captures: list[list[Any]] = []
        """Captures by definition: the scalar they read, and whether a
        pattern holds them yet."""
        self._next_reader = 0

    def issue(
        self, kind: BuildErrorKind, message: str, site: CallSite, other: CallSite | None = None
    ) -> None:
        self.issues.append(Issue(kind, message, site, other))

    def check_open(self, scope: int, site: CallSite) -> None:
        """Record a scope problem unless ``scope`` is the innermost open
        scope and no reader of it is half written."""
        if self.open[-1] != scope:
            self.issue(
                "scope",
                "this statement goes to a block that is not the innermost open one",
                site,
            )
        for _, owner, begun in reversed(self.pending):
            if owner == scope:
                self.issue(
                    "scope",
                    "this statement starts before the reader begun at the other call "
                    "site is finished",
                    site,
                    begun,
                )
                self.pending = [entry for entry in self.pending if entry[1] != scope]
                break

    def begin_reader(self, site: CallSite, scope: int) -> int:
        self._next_reader += 1
        self.pending.append((self._next_reader, scope, site))
        return self._next_reader

    def finish_reader(self, reader: int) -> bool:
        """Finish ``reader``; ``False`` when it was finished already."""
        before = len(self.pending)
        self.pending = [entry for entry in self.pending if entry[0] != reader]
        return len(self.pending) != before

    def slot(self) -> int:
        self.slots.append(None)
        return len(self.slots) - 1

    def fill(self, slot: int, tokens: list[Token], site: CallSite) -> None:
        if self.slots[slot] is not None:
            self.issue("scope", "this block already has its pattern", site)
        else:
            self.slots[slot] = tokens

    def record(self, parent: int, segment: str) -> int:
        self.records.append(RecordNode(parent, segment))
        return len(self.records) - 1

    def detached_record(self, parent: int) -> int:
        """The record of a type body: named from the enclosing block, with
        paths that start at itself."""
        record = self.record(parent, "")
        self.records[record].detached = True
        return record

    def scope(self, parent: int, record: int, tag: str | None = None) -> int:
        """The scope of a block, or of the choice arm ``tag``."""
        self.scopes.append(LexicalScope(parent, record, tag=tag))
        return len(self.scopes) - 1

    def _arms(self, origin: Any) -> tuple[str, ...]:
        """The tags of the choice arms that ``origin`` is defined in,
        outermost first."""
        tags: list[str] = []
        scope: int | None = None
        if origin[0] == "definition" and origin[1] == self.id:
            scope = self.definitions[origin[2]].scope
        while scope is not None:
            tag = self.scopes[scope].tag
            if tag is not None:
                tags.append(tag)
            scope = self.scopes[scope].parent
        return tuple(reversed(tags))

    def define(self, scope: int, name: str | None, kind: str, site: CallSite) -> int:
        record = self.scopes[scope].record
        self.definitions.append(Definition(name, kind, scope, record, site))
        definition = len(self.definitions) - 1
        if name is not None:
            self.scopes[scope].names.append((name, definition))
        return definition

    def export(self, scope: int, definition: int) -> None:
        """Also make ``definition`` visible by name in ``scope``, as the
        fields of a ``line { ... }`` are in the enclosing block."""
        name = self.definitions[definition].name
        if name is not None:
            self.scopes[scope].names.append((name, definition))

    def origin(self, definition: int) -> tuple[str, int, int]:
        return ("definition", self.id, definition)

    def in_result(self, record: int) -> bool:
        """Whether the fields of ``record`` are part of the result: neither
        in the body of a type nor below a discarded read."""
        node = self.records[record]
        while node.parent is not None:
            if node.detached or node.segment == "_":
                return False
            node = self.records[node.parent]
        return True

    def returned_handle(
        self,
        record: int,
        path: tuple[str, ...],
        origin: Any,
        site: CallSite,
        value: str,
        depth: int | None,
        maybe: bool,
    ) -> None:
        """Keep the handle of the field at ``path``, defined in ``record``,
        for ``build()`` to check when the field is part of the result."""
        if self.in_result(record):
            self.returned.append(Returned(path, site, value, depth, maybe, self._arms(origin)))

    def path(self, record: int, name: str) -> tuple[str, ...]:
        """The result path of a field defined in ``record``."""
        segments = [name]
        node = record
        while not self.records[node].detached:
            segments.append(self.records[node].segment)
            parent = self.records[node].parent
            assert parent is not None, "the root is detached"
            node = parent
        return tuple(reversed(segments))

    def _lookup(self, scope: int | None, name: str) -> int | None:
        while scope is not None:
            for found, definition in reversed(self.scopes[scope].names):
                if found == name:
                    return definition
            scope = self.scopes[scope].parent
        return None

    def _ancestors(self, record: int) -> list[int]:
        chain = [record]
        parent = self.records[record].parent
        while parent is not None:
            chain.append(parent)
            parent = self.records[parent].parent
        return chain

    def _definition(self, origin: Any, site: CallSite) -> int:
        if origin[0] == "definition":
            if origin[1] == self.id:
                return int(origin[2])
            raise _Failed(Issue("provenance", "this handle belongs to another builder", site))
        raise _Failed(
            Issue(
                "provenance",
                f"the declared field '{'.'.join(origin[1])}' is not a handle of this builder",
                site,
            )
        )

    def _name_from(self, scope: int, origin: Any, site: CallSite) -> Op:
        """The operation that names ``origin`` from ``scope``."""
        definition = self._definition(origin, site)
        target = self.definitions[definition]
        if target.name is None:
            if self._reaches(scope, target.scope):
                return ("index", definition)
            raise _Failed(self._unreachable(definition, site))
        if target.kind != "field":
            found = self._lookup(scope, target.name)
            if found == definition:
                return ("path", target.name)
            if found is not None:
                raise _Failed(self._shadowed(target.name, found, site))
            raise _Failed(self._unreachable(definition, site))
        # Name a field from the nearest record that encloses both.
        use_chain = self._ancestors(self.scopes[scope].record)
        target_chain = self._ancestors(target.record)
        common = next(i for i, record in enumerate(target_chain) if record in use_chain)
        segments = [self.records[record].segment for record in reversed(target_chain[:common])]
        segments.append(target.name)
        first = segments[0]
        if common == 0:
            expected = definition
        else:
            opener = self._opener(target_chain[common - 1])
            if opener is None:
                return ("path", ".".join(segments))
            expected = opener
        found = self._lookup(scope, first)
        if found is not None and (found == expected or self._same_field(found, expected)):
            return ("path", ".".join(segments))
        if found is not None:
            raise _Failed(self._shadowed(first, found, site))
        raise _Failed(self._unreachable(definition, site))

    def _opener(self, record: int) -> int | None:
        """The field that opens ``record``."""
        for index, definition in enumerate(self.definitions):
            if definition.own == record:
                return index
        return None

    def _same_field(self, left: int, right: int) -> bool:
        a, b = self.definitions[left], self.definitions[right]
        return a.kind == "field" and a.name == b.name and a.record == b.record

    def _reaches(self, scope: int | None, target: int) -> bool:
        while scope is not None:
            if scope == target:
                return True
            scope = self.scopes[scope].parent
        return False

    def _unreachable(self, definition: int, site: CallSite) -> Issue:
        target = self.definitions[definition]
        return Issue(
            "reference",
            f"'{target.name or 'the index'}' is out of reach here; it is defined at the "
            "other call site",
            site,
            target.site,
        )

    def _shadowed(self, name: str, found: int, site: CallSite) -> Issue:
        return Issue(
            "reference",
            f"'{name}' here names the definition at the other call site",
            site,
            self.definitions[found].site,
        )

    def _member_path(self, base: Any, target: Any, site: CallSite) -> str:
        """The path from the record of ``base`` to the field ``target``."""
        if target[0] == "declared":
            path = target[1]
            if base is not None and base[0] == "declared":
                prefix = base[1]
                if path[: len(prefix)] == prefix and len(path) > len(prefix):
                    return ".".join(path[len(prefix) :])
            return ".".join(path)
        definition = self._definition(target, site)
        found = self.definitions[definition]
        chain = self._ancestors(found.record)
        base_record = None
        if base is not None and base[0] == "definition":
            base_record = self.definitions[self._definition(base, site)].own
        stop = chain.index(base_record) if base_record in chain else len(chain) - 1
        segments = [self.records[record].segment for record in reversed(chain[:stop])]
        segments.append(found.name or "_")
        return ".".join(segments)

    def resolve(self, scope: int, ops: Ops, site: CallSite) -> Ops:
        """``ops`` with every handle named from ``scope``. Problems become
        issues, and their handles print as ``_``."""
        bases: list[Any] = []
        resolved: list[Op] = []
        for op in ops:
            tag = op[0]
            base = None
            pops = 0
            if tag == "ref":
                base = op[1]
            elif tag == "binder":
                base = op[2]
            elif tag == "at":
                pops = 2
            elif tag == "member_of":
                pops, base = 1, op[1]
            elif tag in ("unary", "is", "member", "call"):
                pops = 1
            elif tag == "binary":
                pops = 2
            elif tag == "comprehension":
                pops = 3 if op[4] else 2
            operand = bases[len(bases) - pops] if 0 < pops <= len(bases) else None
            del bases[max(len(bases) - pops, 0) :]
            try:
                if tag == "ref":
                    op = self._name_from(scope, op[1], site)
                elif tag == "member_of":
                    op = ("member", self._member_path(operand, op[1], site))
            except _Failed as failed:
                self.issues.append(failed.issue)
                op = ("path", "_")
            # An element keeps the base of its array.
            bases.append(operand if tag == "at" else base)
            resolved.append(op)
        return tuple(resolved)

    def bind_capture(self, origin: Any, site: CallSite) -> tuple[str, list[Token]] | None:
        """Bind the capture ``origin`` into a pattern: its name and scalar."""
        try:
            definition = self._definition(origin, site)
        except _Failed as failed:
            self.issues.append(failed.issue)
            return None
        entry = next((entry for entry in self.captures if entry[0] == definition), None)
        if entry is None:
            self.issue("reference", "this handle is not a capture; make one with `capture`", site)
            return None
        if entry[2]:
            self.issue(
                "reference",
                "this capture is already bound in another pattern",
                site,
                self.definitions[definition].site,
            )
            return None
        entry[2] = True
        return self.definitions[definition].name or "_", list(entry[1])


class _Failed(Exception):
    def __init__(self, issue: Issue) -> None:
        super().__init__(issue.message)
        self.issue = issue
