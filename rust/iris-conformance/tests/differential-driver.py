#!/usr/bin/env python3
"""A fake driver for differential tests; it never interprets an Iris spec.

It parses every spec, and reads one entry, `lines`, the number of lines of
the spec. With --skew it adds 1 when a spec line contains a colon, so it
disagrees with the plain driver exactly then. For version 1.0 it writes 1.0
documents and also accepts read_all, --selector and --library; with
--skew-library a library file that contains an equals sign adds 1. With
--exit N it exits N without output for every request but parse. With --sleep
SECONDS it waits that long before answering any request but parse. With --serve
it answers requests from standard input, as `differential --server` sends them;
--exit then ends the process at the first request that is not parse.
"""

import argparse
import contextlib
import io
import json
import sys
import time
from pathlib import Path


def answer(text: str) -> None:
    """Write bytes, so that Windows does not turn LF into CR LF."""
    sys.stdout.buffer.write(text.encode())


def document(operation: str, value: int) -> dict[str, object]:
    """The 1.0 document of a file with one instance, for `operation`."""
    if operation == "catalog":
        return {"iris": "1.0", "catalog": [{"index": 0, "rejection": None}]}
    schema: object = {"record": [["lines", "int"]]}
    data: object = {"lines": value}
    if operation == "read_all":
        schema, data = {"array": schema}, [data]
    return {"iris": "1.0", "schema": schema, "data": data}


def serve(options: list[str]) -> int:
    for line in sys.stdin.buffer:
        request = json.loads(line)
        written = io.TextIOWrapper(io.BytesIO(), encoding="utf-8")
        with contextlib.redirect_stdout(written):
            status = main([*options, *request])
        if status not in (0, 1):
            return status
        stdout = written.buffer.getvalue().decode()
        print(json.dumps({"status": status, "stdout": stdout, "stderr": ""}), flush=True)
    return 0


def main(arguments: list[str]) -> int:
    if "--serve" in arguments:
        arguments.remove("--serve")
        return serve(arguments)
    parser = argparse.ArgumentParser()
    parser.add_argument("--skew", action="store_true")
    parser.add_argument("--skew-library", action="store_true")
    parser.add_argument("--exit", type=int)
    parser.add_argument("--sleep", type=float)
    parser.add_argument("operation", choices=["parse", "read", "read_all", "catalog", "dzn"])
    parser.add_argument("spec", type=Path)
    parser.add_argument("input", type=Path, nargs="?")
    parser.add_argument("--params")
    parser.add_argument("--selector", type=json.loads)
    parser.add_argument("--library", type=Path, action="append", default=[])
    parser.add_argument("--version", required=True)
    parser.add_argument("--format", choices=["json", "dzn"])
    args = parser.parse_args(arguments)
    if args.operation == "parse":
        answer(json.dumps({"iris": args.version, "parsed": True}) + "\n")
        return 0
    if args.exit is not None:
        return args.exit
    if args.sleep is not None:
        time.sleep(args.sleep)
    lines = args.spec.read_bytes().splitlines()
    value = len(lines)
    if args.skew and any(b":" in line for line in lines):
        value += 1
    if args.skew_library and any(b"=" in path.read_bytes() for path in args.library):
        value += 1
    if args.operation == "dzn" or args.format == "dzn":
        answer(f"lines = {value};\n")
    elif args.version == "1.0":
        answer(json.dumps(document(args.operation, value)) + "\n")
    else:
        entry = {"name": "lines", "type": "int", "depth": 0, "value": value}
        answer(json.dumps({"iris": "0.1", "entries": [entry]}) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
