"""Lower Iris 1.0 reader specs to item streams for a syntax-tree comparison.

Reads a JSON list of paths on stdin and writes, for each, either
{"items": [[line, item], ...]} or {"failure": message}. The streams ignore
layout, comments, separators, redundant parentheses, how numbers and strings
are spelled, line breaks written as escapes in the captures of a pattern, and
the names of comprehension variables and `as` indices.
"""

import json
import re
import sys
import threading
from collections.abc import Iterator
from pathlib import Path

from lark import Lark, Token, Tree, UnexpectedInput, UnexpectedToken

# Left-associative chains, which a parenthesized left operand continues.
CHAINS = {"expr", "conjunction", "sum", "product"}
DROPPED = {",", "_NL"}
# The roots, which stay nodes even around a single item.
ROOTS = {"start", "library_file"}
# The rules that Lark inlines when they have one child, which `None`
# placeholders of absent optional parts can keep as nodes.
INLINED = {
    "item",
    "stmt",
    "arm",
    "reader",
    "inline",
    "scalar",
    "library_literal",
    "expr",
    "conjunction",
    "comparison",
    "sum",
    "product",
    "unary",
    "atom",
}

# A name has its own token, and these words start the readers that are no scalars.
NO_NAMES = ("NAME", "RAW", "LINE", "CHARS", "KEYED", "MATRIX", "CHOICE", "IF")


class Breaks:
    """Drop each line break inside parentheses or brackets, where it is a blank."""

    always_accept = ("_NL",)

    def process(self, stream: Iterator[Token]) -> Iterator[Token]:
        depth = 0
        for token in stream:
            if token.type in ("LPAR", "LSQB"):
                depth += 1
            elif token.type in ("RPAR", "RSQB"):
                depth = max(0, depth - 1)
            if token.type != "_NL" or depth == 0:
                yield token


def main() -> None:
    paths: list[str] = json.load(sys.stdin)
    grammar = Lark.open(sys.argv[1], parser="lalr", keep_all_tokens=True, postlex=Breaks())
    json.dump([lower_path(grammar, path) for path in paths], sys.stdout)


def as_name(error: UnexpectedInput) -> bool:
    """Take a word that no rule can use at its place as a name, and go on.

    The lexer knows only the state before the word, where another rule may use
    it: after `required when n == 1` the word `at` is the name of an arm,
    although a check with this expression could go on with `at`. A word that
    starts a reader never names one, so it stays unexpected.
    """
    if not isinstance(error, UnexpectedToken) or not error.token.isidentifier():
        return False
    parser = error.interactive_parser
    if error.token.type in NO_NAMES or "NAME" not in parser.accepts():
        return False
    parser.feed_token(Token.new_borrow_pos("NAME", error.token, error.token))
    return True


def lower_path(grammar: Lark, path: str) -> dict[str, object]:
    try:
        source = Path(path).read_bytes().decode("utf-8")
        if "\0" in source:
            return {"failure": "NUL is forbidden in source"}
        tree = grammar.parse(source, on_error=as_name)
    except (UnexpectedInput, UnicodeError, OSError) as error:
        return {"failure": str(error)}
    items: list[list[object]] = []
    Lowering(items).node(tree, [])
    return {"items": items}


def unparenthesized(node: Tree | Token) -> Tree | Token:
    """The node inside redundant parentheses, and inside a rule that only
    `None` placeholders of its absent optional parts keep from inlining."""
    while isinstance(node, Tree):
        present = [child for child in node.children if child is not None]
        if node.data in ROOTS:
            break
        if len(present) == 1 and (isinstance(present[0], Tree) or node.data in INLINED):
            node = present[0]
        elif (
            node.data == "atom"
            and len(present) == 3
            and isinstance(present[0], Token)
            and present[0] == "("
        ):
            node = present[1]
        else:
            break
    return node


def first_line(node: Tree | Token) -> int:
    while isinstance(node, Tree):
        present = [child for child in node.children if child is not None]
        if not present:
            return 0
        node = present[0]
    return node.line or 0


def decoded(literal: str) -> str:
    text = literal[1:-1]
    out = []
    index = 0
    while index < len(text):
        character = text[index]
        if character != "\\":
            out.append(character)
            index += 1
            continue
        escape = text[index + 1]
        if escape == "u":
            end = text.index("}", index)
            out.append(chr(int(text[index + 3 : end], 16)))
            index = end + 1
            continue
        out.append({"n": "\n", "r": "\r", "t": "\t"}.get(escape, escape))
        index += 2
    return "".join(out)


def unbroken(pattern: str) -> str:
    """The pattern with each line break in a capture, where one can only stand
    between two tokens, as a blank. Doubled braces are literal text."""

    def blank(part: re.Match[str]) -> str:
        return re.sub(r"[ \t]*[\r\n][ \t\r\n]*", " ", part[0])

    return re.sub(r"\{\{|\{[^{}]*\}", blank, pattern)


class Lowering:
    def __init__(self, items: list[list[object]]) -> None:
        self.items = items

    def emit(self, line: int, item: str) -> None:
        self.items.append([line, item])

    def token(self, token: Token, scope: list[str]) -> None:
        kind = token.type
        if kind in DROPPED or token == ",":
            return
        line = token.line or 0
        if kind == "INT":
            self.emit(line, f"int {int(token)}")
        elif kind == "BIG":
            self.emit(line, f"bigint {int(token[:-1])}")
        elif kind == "FLOAT":
            self.emit(line, f"float {float(token).hex()}")
        elif kind == "STRING":
            self.emit(line, f"string {decoded(token)!r}")
        else:
            self.emit(line, f"token {token}")

    def children(self, node: Tree) -> list[Tree | Token]:
        # An absent optional part is `None`.
        children = [unparenthesized(child) for child in node.children if child is not None]
        if node.data in CHAINS and children:
            head = children[0]
            # `(a + b) - c` is `a + b - c`.
            if isinstance(head, Tree) and head.data == node.data:
                children = self.children(head) + children[1:]
        return children

    def node(self, node: Tree | Token, scope: list[str]) -> None:
        node = unparenthesized(node)
        if isinstance(node, Token):
            self.token(node, scope)
            return
        line = first_line(node)
        self.emit(line, f"open {node.data}")
        children = self.children(node)
        if node.data == "path":
            self.path(children, scope)
        elif node.data == "atom" and self.comprehension(children):
            self.bound(children, scope)
        elif node.data in ("reader", "inline") and self.indexed(children):
            self.indexed_reader(children, scope)
        else:
            before: list[str] = []
            for child in children:
                if (
                    isinstance(child, Token)
                    and child.type == "STRING"
                    and before in (["line"], ["line", "of"])
                ):
                    self.emit(child.line or 0, f"string {unbroken(decoded(child))!r}")
                else:
                    self.node(child, scope)
                before.append(str(child) if isinstance(child, Token) else "")
        self.emit(line, "close")

    def path(self, children: list[Tree | Token], scope: list[str]) -> None:
        head = children[0]
        assert isinstance(head, Token)
        if str(head) in scope:
            depth = len(scope) - 1 - scope[::-1].index(str(head))
            self.emit(head.line or 0, f"bound {depth}")
        else:
            self.token(head, scope)
        for child in children[1:]:
            self.node(child, scope)

    @staticmethod
    def comprehension(children: list[Tree | Token]) -> bool:
        return len(children) > 3 and isinstance(children[3], Token) and children[3] == "in"

    def bound(self, children: list[Tree | Token], scope: list[str]) -> None:
        # NAME "(" NAME "in" domain ["where" filter] ":" body ")"
        self.node(children[0], scope)
        self.emit(first_line(children[2]), "binder")
        self.node(children[4], scope)
        inner = scope + [str(children[2])]
        for child in children[5:]:
            self.node(child, inner)

    @staticmethod
    def indexed(children: list[Tree | Token]) -> bool:
        return (
            len(children) > 4
            and isinstance(children[0], Token)
            and children[0] == "["
            and isinstance(children[2], Token)
            and children[2] == "as"
        )

    def indexed_reader(self, children: list[Tree | Token], scope: list[str]) -> None:
        # "[" count "as" NAME "]" reader
        self.node(children[1], scope)
        self.emit(first_line(children[3]), "index")
        inner = scope + [str(children[3])]
        for child in children[4:]:
            self.node(child, inner)


def run() -> None:
    global failed
    main()
    failed = False


failed = True

if __name__ == "__main__":
    # Deep specs nest deeply: lower them on a thread with a large stack.
    sys.setrecursionlimit(1_000_000)
    # Windows accepts a stack below 256 MiB only.
    megabytes = 255 if sys.platform == "win32" else 512
    threading.stack_size(megabytes * 1024 * 1024)
    thread = threading.Thread(target=run)
    thread.start()
    thread.join()
    sys.exit(1 if failed else 0)
