"""Conformance driver for the Python binding.

Speaks the protocol in conformance/README.md, "Four driver commands", through
the public ``gecode_iris`` API only, mirroring rust/iris-cli's iris-driver.
Run it with the interpreter of an environment where the package is installed;
``-I`` keeps the source tree off ``sys.path``:

    python -I tests/conformance_driver.py read SPEC INPUT --params '{"n": "3"}'
"""

from __future__ import annotations

import json
import sys
from dataclasses import dataclass
from pathlib import Path

import gecode_iris as iris

SUPPORTED_VERSION = iris.LANGUAGE_VERSION
PARSE_SUCCESS = f'{{"iris":"{SUPPORTED_VERSION}","parsed":true}}\n'
# A request for another language version is a caller error, answered before
# any source is opened, as rust/iris-driver answers it.
VERSION_REFUSAL = (
    json.dumps(
        {
            "iris": SUPPORTED_VERSION,
            "code": "E-CALL-VERSION",
            "class": "caller",
            "message": "unsupported language version",
            "spec_span": None,
            "input_span": None,
            "path": None,
            "instance": None,
            "context": [],
        },
        separators=(",", ":"),
    )
    + "\n"
)
INPUT_OPERATIONS = ("read", "read_all", "catalog", "dzn")
# The operations that take --selector.
SELECTING_OPERATIONS = ("read", "dzn")
INT64_MAX = 2**63 - 1

EXIT_SUCCESS = 0
EXIT_LANGUAGE_ERROR = 1
EXIT_MISUSE = 2
EXIT_HOST_FAILURE = 3


class Misuse(Exception):
    """The command line breaks the protocol."""


@dataclass(frozen=True)
class Request:
    operation: str
    spec: str
    # The input path; None exactly for parse.
    input: str | None
    params: dict[str, str]
    dzn: bool
    # The selector of Spec.read: an index or a key, at most one not None.
    index: int | None
    key: int | str | None
    # The language version the caller asks for.
    version: str
    # The paths of the library declarations, in registration order.
    libraries: tuple[str, ...] = ()


def main(args: list[str]) -> int:
    """Answer the request in ``args``."""
    try:
        request = parse_request(args)
    except Misuse as error:
        return report(EXIT_MISUSE, str(error))
    try:
        if request.version != SUPPORTED_VERSION:
            write(VERSION_REFUSAL)
            return EXIT_LANGUAGE_ERROR
        status, document = outcome(request)
        write(document)
    except NotImplementedError as error:
        return report(EXIT_MISUSE, str(error))
    except iris.ResourceStop as error:
        return report_stop("resource", str(error))
    except OSError as error:
        return report_stop("io", str(error))
    except Exception as error:  # noqa: BLE001 - the protocol maps every other failure to 3.
        return report(EXIT_HOST_FAILURE, f"{type(error).__name__}: {error}")
    return status


def outcome(request: Request) -> tuple[int, str]:
    """Return the exit status and its document; a language error is a result."""
    try:
        return EXIT_SUCCESS, success_document(request)
    except iris.Error as error:
        return EXIT_LANGUAGE_ERROR, error.to_json()


def success_document(request: Request) -> str:
    """Return the success document: parse JSON, data JSON or dzn text."""
    if request.operation == "catalog" and request.dzn:
        raise NotImplementedError("catalog data has no dzn form in Iris 1.0 (spec/1.0/data.md)")
    libraries = [iris.Library.parse(Path(path).read_bytes(), path) for path in request.libraries]
    spec = iris.Spec.load(request.spec, libraries=libraries)
    if request.input is None:
        return PARSE_SUCCESS
    if request.operation == "catalog":
        return spec.catalog(request.input, params=request.params).to_json()
    if request.operation == "read_all":
        return spec.read_all(request.input, params=request.params).to_json()
    data = spec.read(request.input, params=request.params, index=request.index, key=request.key)
    return data.to_dzn() if request.dzn else data.to_json()


def parse_request(args: list[str]) -> Request:
    if not args or args[0] not in ("parse", *INPUT_OPERATIONS):
        raise Misuse("expected parse, read, read_all, catalog, or dzn")
    operation, rest = args[0], args[1:]
    arity = 2 if operation in INPUT_OPERATIONS else 1
    paths = rest[:arity]
    if len(paths) < arity or any(path.startswith("--") for path in paths):
        expected = "a reader-spec path and an input path" if arity == 2 else "a reader-spec path"
        raise Misuse(f"{operation} requires {expected}")
    allowed = {"--params", "--version", "--library"} | (
        {"--format"} if operation == "catalog" else set()
    )
    if operation in SELECTING_OPERATIONS:
        allowed.add("--selector")
    options, libraries = parse_options(rest[arity:], allowed)

    params = parse_params(options.get("--params", "{}"))
    if operation == "parse" and params:
        raise Misuse("parse does not accept caller parameters")
    selector = parse_selector(options["--selector"]) if "--selector" in options else Selector()
    output = options.get("--format", "json")
    if output not in ("json", "dzn"):
        raise Misuse("expected catalog format json or dzn")
    return Request(
        operation=operation,
        spec=paths[0],
        input=paths[1] if arity == 2 else None,
        params=params,
        dzn=operation == "dzn" or output == "dzn",
        index=selector.index,
        key=selector.key,
        version=options.get("--version", SUPPORTED_VERSION),
        libraries=tuple(libraries),
    )


def parse_options(args: list[str], allowed: set[str]) -> tuple[dict[str, str], list[str]]:
    """Read ``--name value`` pairs, each allowed name at most once but
    ``--library``, whose values come back in order."""
    options: dict[str, str] = {}
    libraries: list[str] = []
    pairs = iter(args)
    for name in pairs:
        if name not in allowed:
            raise Misuse(f"unexpected argument {name}")
        if name in options:
            raise Misuse(f"duplicate option {name}")
        value = next(pairs, None)
        if value is None:
            raise Misuse(f"missing value for {name}")
        if name == "--library":
            libraries.append(value)
        else:
            options[name] = value
    return options, libraries


def parse_params(text: str) -> dict[str, str]:
    """Decode a JSON object of strings with unique names, as UTF-8 text."""
    try:
        params = json.loads(text, object_pairs_hook=unique_members)
    except ValueError as error:
        raise Misuse(f"invalid params: {error}") from None
    if not isinstance(params, dict):
        raise Misuse("invalid params: expected a string-to-string parameter object")
    for name, value in params.items():
        if not isinstance(value, str):
            raise Misuse(f"invalid params: parameter {name!r} is not a string")
        if not (is_utf8(name) and is_utf8(value)):
            raise Misuse("invalid params: parameters must be valid Unicode")
    return params


@dataclass(frozen=True)
class Selector:
    """The instance a read selects: by index, by key, or the only one."""

    index: int | None = None
    key: int | str | None = None


def parse_selector(text: str) -> Selector:
    """Decode a selector object with exactly one of ``index``, a nonnegative
    signed 64-bit int, ``key_int``, a signed 64-bit int, or ``key_string``, a
    string."""
    try:
        selector = json.loads(text, object_pairs_hook=unique_selector_members)
    except ValueError as error:
        raise Misuse(f"invalid selector: {error}") from None
    if not isinstance(selector, dict) or len(selector) != 1:
        raise Misuse("invalid selector: expected exactly one of index, key_int or key_string")
    ((name, value),) = selector.items()
    is_int = isinstance(value, int) and not isinstance(value, bool)
    if name == "index" and is_int and 0 <= value <= INT64_MAX:
        return Selector(index=value)
    if name == "key_int" and is_int and -INT64_MAX - 1 <= value <= INT64_MAX:
        return Selector(key=value)
    if name == "key_string" and isinstance(value, str) and is_utf8(value):
        return Selector(key=value)
    raise Misuse(f"invalid selector: {name!r} has the wrong type or range")


def unique_selector_members(members: list[tuple[str, object]]) -> dict[str, object]:
    result: dict[str, object] = {}
    for name, value in members:
        if name in result:
            raise Misuse("invalid selector: duplicate member")
        result[name] = value
    return result


def unique_members(members: list[tuple[str, object]]) -> dict[str, object]:
    result: dict[str, object] = {}
    for name, value in members:
        if name in result:
            raise Misuse("invalid params: duplicate parameter")
        result[name] = value
    return result


def is_utf8(text: str) -> bool:
    """JSON escapes can produce lone surrogates, which UTF-8 cannot encode."""
    try:
        text.encode("utf-8")
    except UnicodeEncodeError:
        return False
    return True


def write(document: str) -> None:
    """Write the whole document once, as UTF-8 bytes without newline translation."""
    sys.stdout.buffer.write(document.encode("utf-8"))
    sys.stdout.buffer.flush()


def report(status: int, message: str) -> int:
    print(f"conformance-driver: {message}", file=sys.stderr)
    return status


def report_stop(kind: str, message: str) -> int:
    """Report a resource stop or an I/O failure of the host with a stop document."""
    # JSON escapes keep a lone surrogate of a path out of the UTF-8 output.
    write(
        json.dumps({"iris": SUPPORTED_VERSION, "stop": {"kind": kind, "message": message}}) + "\n"
    )
    return report(EXIT_HOST_FAILURE, message)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
