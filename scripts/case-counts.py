"""Check the conformance case counts that documents state.

Counts the cases in conformance/cases/0.1 and formats/ by the discovery rule
of conformance/README.md, and the cases of each porting batch from the
mapping table of conformance/PORTING.md. Compares them with each count
claim below.
Prints one line per wrong or missing claim and exits 1 if there is one.

Usage: python3 -I scripts/case-counts.py [--print]
"""

from __future__ import annotations

import re
import sys
import tomllib
from collections import Counter
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CONFORMANCE = ROOT / "conformance" / "cases" / "0.1"
FORMATS = ROOT / "formats"
CASE_MARKERS = ("spec.iris", "spec.bin", "case.toml")
OPERATIONS = ("parse", "read", "catalog", "dzn")
NUMBER_WORDS = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
]


@dataclass(frozen=True)
class Case:
    path: Path
    operation: str
    output: str
    known_failures: int


@dataclass(frozen=True)
class Claim:
    """A count that `pattern` states in `document`, compared with `expected`.

    Each group of `pattern` is one number; `expected` gives their values in
    order. `pattern` must match the document at least once.
    """

    document: str
    pattern: str
    expected: tuple[int, ...]


def discover(root: Path) -> list[Case]:
    """The cases under `root`, without descending into a case or a symlink."""
    cases = []
    pending = [root]
    while pending:
        directory = pending.pop()
        if any((directory / marker).exists() for marker in CASE_MARKERS):
            cases.append(read_case(directory))
            continue
        pending.extend(
            child
            for child in directory.iterdir()
            if child.is_dir() and not child.is_symlink()
        )
    return sorted(cases, key=lambda case: case.path)


def read_case(directory: Path) -> Case:
    metadata_file = directory / "case.toml"
    metadata = (
        tomllib.loads(metadata_file.read_text("utf-8"))
        if metadata_file.exists()
        else {}
    )
    operation = metadata.get("operation", "read")
    return Case(
        directory,
        operation,
        metadata.get("output", "dzn" if operation == "dzn" else "json"),
        len(metadata.get("known_failure", [])),
    )


def by_operation(cases: list[Case]) -> tuple[int, ...]:
    counts = Counter(case.operation for case in cases)
    return (len(cases), *(counts[operation] for operation in OPERATIONS))


def ported_batches() -> tuple[int, ...]:
    """The cases that each porting batch of conformance/PORTING.md maps.

    A batch is a heading `## Batch N review: lines A–B`. A mapping table row
    belongs to the batch whose range holds the row's first source line, and
    its case directories, with `{a..b}` expanded, count if they exist.
    """
    text = (ROOT / "conformance" / "PORTING.md").read_text("utf-8")
    ranges = [
        (int(first), int(last))
        for first, last in re.findall(
            r"^## Batch \d+ review: lines (\d+)–(\d+)", text, re.MULTILINE
        )
    ]
    counts = [0] * len(ranges)
    for row in re.findall(
        r"^\|[^|\n]*\| (\d+)[^|\n]*\|([^|\n]*)\|", text, re.MULTILINE
    ):
        line, directories = int(row[0]), row[1]
        batch = next(
            (
                index
                for index, (first, last) in enumerate(ranges)
                if first <= line <= last
            ),
            None,
        )
        if batch is None:
            continue
        for name in re.findall(r"`([^`]+)`", directories):
            counts[batch] += sum((CONFORMANCE / path).is_dir() for path in expand(name))
    return tuple(counts)


def expand(name: str) -> list[str]:
    """`name` with a `{a..b}` suffix range expanded."""
    match = re.fullmatch(r"(.*)\{(\d+)\.\.(\d+)\}", name)
    if not match:
        return [name]
    prefix, first, last = match.group(1), int(match.group(2)), int(match.group(3))
    return [f"{prefix}{index}" for index in range(first, last + 1)]


def claims() -> list[Claim]:
    conformance = discover(CONFORMANCE)
    every_case = conformance + discover(FORMATS)
    totals = by_operation(every_case)
    by_area = Counter(
        case.path.relative_to(CONFORMANCE).parts[0] for case in conformance
    )
    annotations = sum(case.known_failures for case in every_case)
    dzn_output = sum(case.output == "dzn" for case in every_case)
    batches = ported_batches()
    number = r"([0-9][0-9,]*)"
    word = r"(\w+)"
    # Claims may wrap, so a space in a pattern matches any run of whitespace.
    full_count = (
        rf"{number} cases \({number} parse, {number} read, "
        rf"{number} catalog, {number} dzn\)"
    )
    return [
        Claim("rust/README.md", full_count, totals),
        Claim("rust/iris-cli/README.md", full_count, totals),
        Claim("rust/iris-core/README.md", full_count, totals),
        Claim(
            "docs/1.0-critique.md",
            rf"`conformance/cases/0\.1`, {number} cases",
            (len(conformance),),
        ),
        Claim(
            "docs/adr/0019-reading-0-1-after-1-0.md",
            rf"suite has {number} cases in `conformance/cases/0\.1`",
            (len(conformance),),
        ),
        Claim(
            "rust/iris-cli/README.md",
            rf"compares all {number} dzn cases",
            (dzn_output,),
        ),
        *(
            Claim(
                "conformance/PORTING.md",
                rf"## Batch {index} review:[^#]*?contains {number} cases",
                (count,),
            )
            for index, count in enumerate(batches, start=1)
        ),
        Claim(
            "conformance/PORTING.md",
            rf"contribute {number}, {number}, {number}, and {number} cases, "
            rf"respectively: {number} ported cases, plus {number} smoke cases",
            (*batches, sum(batches), by_area["smoke"]),
        ),
        Claim(
            "conformance/README.md",
            rf"and {number} \[smoke cases\]",
            (by_area["smoke"],),
        ),
        Claim(
            "conformance/COVERAGE.md",
            rf"contains {number} case directories",
            (by_area["pinned"],),
        ),
        Claim(
            "conformance/COVERAGE.md",
            rf"suite has {word} known-failure annotations",
            (annotations,),
        ),
    ]


def as_number(text: str) -> int | None:
    if text in NUMBER_WORDS:
        return NUMBER_WORDS.index(text)
    digits = text.replace(",", "")
    return int(digits) if digits.isdigit() else None


def wrong_claims(claim: Claim) -> list[str]:
    text = (ROOT / claim.document).read_text("utf-8")
    matches = list(re.finditer(claim.pattern.replace(" ", r"\s+"), text))
    if not matches:
        return [f"{claim.document}: no count matches /{claim.pattern}/"]
    problems = []
    for match in matches:
        stated = tuple(as_number(group) for group in match.groups())
        if stated != claim.expected:
            line = text.count("\n", 0, match.start()) + 1
            expected = ", ".join(str(value) for value in claim.expected)
            problems.append(
                f"{claim.document}:{line}: '{match.group(0)}' does not match "
                f"the cases ({expected})"
            )
    return problems


def main() -> int:
    if sys.argv[1:] == ["--print"]:
        conformance = discover(CONFORMANCE)
        print("conformance/cases/0.1:", by_operation(conformance))
        print("with formats:", by_operation(conformance + discover(FORMATS)))
        return 0
    problems = [problem for claim in claims() for problem in wrong_claims(claim)]
    for problem in problems:
        print(problem, file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
