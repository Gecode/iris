"""Check the conformance case counts that documents state.

Counts the cases in conformance/cases/0.1 by the discovery rule of
conformance/README.md, the cases of each porting batch from the mapping table
of conformance/PORTING.md, the rule rows of conformance/COVERAGE.md, and the
1.0 format library in formats/. The 0.1 format library is archived at the
saved revision, so its counts are constants that the ledger
conformance/cases/1.0/from-0.1.toml confirms. Compares them with each count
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
DRAFT = ROOT / "conformance" / "cases" / "1.0"
LEDGER = DRAFT / "from-0.1.toml"
# The 0.1 format library of the saved revision, by operation as in OPERATIONS:
# 47 reads and 2 catalogs in thirteen formats.
ARCHIVED_FORMAT_CASES = (49, 0, 47, 2, 0)
ARCHIVED_FORMATS = 13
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
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
]


@dataclass(frozen=True)
class Case:
    path: Path
    operation: str
    output: str
    known_failures: int
    error: bool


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
        (directory / "error.json").exists(),
    )


def by_operation(cases: list[Case]) -> tuple[int, ...]:
    counts = Counter(case.operation for case in cases)
    return (len(cases), *(counts[operation] for operation in OPERATIONS))


def ported_batches() -> list[list[Case]]:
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
    batches: list[list[Case]] = [[] for _ in ranges]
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
            batches[batch].extend(
                read_case(CONFORMANCE / path)
                for path in expand(name)
                if (CONFORMANCE / path).is_dir()
            )
    return batches


def outcomes(cases: list[Case]) -> Counter[tuple[str, str]]:
    """The cases by outcome (`ok` or `error`) and operation."""
    return Counter(("error" if case.error else "ok", case.operation) for case in cases)


def coverage_rows() -> tuple[Counter[str], set[str]]:
    """The rule rows of conformance/COVERAGE.md by their last column, and the
    pinned case directories that those rows link."""
    text = (ROOT / "conformance" / "COVERAGE.md").read_text("utf-8")
    kinds: Counter[str] = Counter()
    linked: set[str] = set()
    for row, kind in re.findall(r"^(\|.*\| (Existing|New) \|)$", text, re.MULTILINE):
        kinds[kind] += 1
        linked.update(re.findall(r"\(cases/0\.1/pinned/([^/)]+)/?\)", row))
    return kinds, linked


def draft_parts() -> tuple[int, ...]:
    """The 1.0 draft cases: all, examples, opening failures, carried and new."""
    parts = Counter(
        path.relative_to(DRAFT).parts[0] for path in DRAFT.rglob("case.toml")
    )
    kinds = ("spec-examples", "read", "carried", "rules")
    return (sum(parts.values()), *(parts[kind] for kind in kinds))


def ledger_totals() -> tuple[int, ...]:
    """Sources, then the core sources rewritten in `carried/`, the format sources
    rewritten in `formats/`, and the individually and group-retired sources."""
    ledger = tomllib.loads(LEDGER.read_text("utf-8"))
    dispositions = Counter(
        (entry["disposition"], entry["source"].startswith("formats/"))
        for entry in ledger.get("case", [])
    )
    grouped = sum(
        len(discover(CONFORMANCE / group["source"]))
        for group in ledger.get("retired_group", [])
    )
    total = sum(dispositions.values()) + grouped
    retired = dispositions[("retired", False)] + dispositions[("retired", True)]
    return (
        total,
        dispositions[("rewritten", False)],
        dispositions[("rewritten", True)],
        retired,
        grouped,
    )


def coverage_1_0() -> tuple[int, int]:
    """The rule rows and rule sections of conformance/COVERAGE-1.0.md."""
    text = (ROOT / "conformance" / "COVERAGE-1.0.md").read_text("utf-8")
    sections = re.findall(r"^#{2,3} \[[^\]]+\]\([^)#]+#[^)]+\)$", text, re.MULTILINE)
    rows = re.findall(
        r"^\| (?!Rule \||Code \||`E-).*\| (?:Example|Format|Carried|New)[^|]* \|$",
        text,
        re.MULTILINE,
    )
    return (len(rows), len(sections))


def count(cases: list[Case], key: tuple[str, ...]) -> int:
    """The cases whose (outcome, operation) starts with `key`."""
    return sum(
        number
        for outcome, number in outcomes(cases).items()
        if outcome[: len(key)] == key
    )


def areas(cases: list[Case]) -> Counter[str]:
    return Counter(case.path.relative_to(CONFORMANCE).parts[0] for case in cases)


def expand(name: str) -> list[str]:
    """`name` with a `{a..b}` suffix range expanded."""
    match = re.fullmatch(r"(.*)\{(\d+)\.\.(\d+)\}", name)
    if not match:
        return [name]
    prefix, first, last = match.group(1), int(match.group(2)), int(match.group(3))
    return [f"{prefix}{index}" for index in range(first, last + 1)]


def archived_format_sources() -> list[str]:
    """The format cases of the saved revision that the ledger accounts for."""
    ledger = tomllib.loads(LEDGER.read_text("utf-8"))
    return [
        entry["source"]
        for entry in ledger.get("case", [])
        if entry["source"].startswith("formats/")
    ]


def archived_totals(conformance: list[Case]) -> tuple[int, ...]:
    """The 0.1 suite with its format library, by operation."""
    return tuple(
        a + b
        for a, b in zip(by_operation(conformance), ARCHIVED_FORMAT_CASES, strict=True)
    )


def claims() -> list[Claim]:
    conformance = discover(CONFORMANCE)
    live_formats = discover(FORMATS)
    totals = archived_totals(conformance)
    by_area = Counter(
        case.path.relative_to(CONFORMANCE).parts[0] for case in conformance
    )
    # The archived format cases have no known-failure annotations or dzn output.
    annotations = sum(case.known_failures for case in conformance)
    dzn_output = sum(case.output == "dzn" for case in conformance)
    batches = ported_batches()
    sizes = tuple(len(batch) for batch in batches)
    kinds, linked = coverage_rows()
    pinned = [case for case in conformance if case.path.parent.name == "pinned"]
    formats = sum(path.is_dir() for path in FORMATS.iterdir())
    number = r"([0-9][0-9,]*)"
    word = r"(\w+)"
    # Claims may wrap, so a space in a pattern matches any run of whitespace.
    full_count = (
        rf"{number} cases \({number} parse, {number} read, "
        rf"{number} catalog, {number} dzn\)"
    )
    # The breakdown of each porting batch: the pattern after "contains N
    # cases: ", and for each of its groups the (outcome, operation) prefix
    # of the cases it counts.
    breakdowns = [
        (
            (
                rf"{number} successful reads and {number} errors "
                rf"\({number} parse, {number} read\)"
            ),
            [("ok", "read"), ("error",), ("error", "parse"), ("error", "read")],
        ),
        (
            (
                rf"{number} successful reads, {word} successful catalogs, "
                rf"and {number} errors \({number} parse, {number} read\)"
            ),
            [
                ("ok", "read"),
                ("ok", "catalog"),
                ("error",),
                ("error", "parse"),
                ("error", "read"),
            ],
        ),
        (
            (
                rf"{number} successful reads, {word} successful dzn "
                rf"operations, and {number} errors \({number} parse, {number} read\)"
            ),
            [
                ("ok", "read"),
                ("ok", "dzn"),
                ("error",),
                ("error", "parse"),
                ("error", "read"),
            ],
        ),
        (
            (
                rf"{number} successful reads, {word} successful catalogs, "
                rf"{word} successful parses, and {number} errors "
                rf"\({number} parse, {number} read\)"
            ),
            [
                ("ok", "read"),
                ("ok", "catalog"),
                ("ok", "parse"),
                ("error",),
                ("error", "parse"),
                ("error", "read"),
            ],
        ),
    ]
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
            "docs/adr/0020-conformance-cases-and-error-codes-across-versions.md",
            rf"suite has {number} cases in `conformance/cases/0\.1`, and {word} "
            rf"formats in `formats/` have {number} more",
            (len(conformance), ARCHIVED_FORMATS, ARCHIVED_FORMAT_CASES[0]),
        ),
        Claim(
            "docs/adr/0020-conformance-cases-and-error-codes-across-versions.md",
            rf"Every one of the {number} 0\.1 cases",
            (totals[0],),
        ),
        Claim(
            "formats/README.md",
            rf"{word} formats with {number} conformance cases",
            (formats, len(live_formats)),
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
            for index, count in enumerate(sizes, start=1)
        ),
        *(
            Claim(
                "conformance/PORTING.md",
                rf"## Batch {index} review:[^#]*?contains {number} cases: {pattern}",
                (len(batch), *(count(batch, key) for key in keys)),
            )
            for index, (batch, (pattern, keys)) in enumerate(
                zip(batches, breakdowns, strict=True), start=1
            )
        ),
        Claim(
            "conformance/PORTING.md",
            rf"## Batch 4 review:[^#]*?By chapter area, {number} are in "
            rf"`expressions`, {number} in `params-instances`, {word} in "
            rf"`reader-specs`, and {word} in `work-budgets`",
            tuple(
                areas(batches[3])[area]
                for area in (
                    "expressions",
                    "params-instances",
                    "reader-specs",
                    "work-budgets",
                )
            ),
        ),
        Claim(
            "conformance/PORTING.md",
            rf"contribute {number}, {number}, {number}, and {number} cases, "
            rf"respectively: {number} ported cases, plus {number} smoke cases",
            (*sizes, sum(sizes), by_area["smoke"]),
        ),
        Claim(
            "conformance/README.md",
            rf"`cases/1\.0` holds {number} cases: {number} extracted examples, "
            rf"{word} opening failures in `read/`, {number} carried cases and "
            rf"{word} in `rules/`",
            draft_parts(),
        ),
        Claim(
            "conformance/README.md",
            rf"Of the {number} sources, {number} are rewritten as cases in "
            rf"`carried/`, {number} format cases are rewritten in `formats/`, "
            rf"{number} are retired one by one and {number} Specification "
            rf"examples",
            ledger_totals(),
        ),
        Claim(
            "conformance/COVERAGE-1.0.md",
            rf"It has {number} rule rows in {number} sections",
            coverage_1_0(),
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
            rf"There are {number} rule rows: {number} covered by existing "
            rf"cases and {number} by new runnable cases",
            (kinds["Existing"] + kinds["New"], kinds["Existing"], kinds["New"]),
        ),
        Claim(
            "conformance/COVERAGE.md",
            rf"including {word} additional NUL diagnostic cases beyond the "
            rf"individual appendix D rows",
            (sum(case.path.name not in linked for case in pinned),),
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


def ledger_problems() -> list[str]:
    """The ways in which the ledger disagrees with the archived constants."""
    sources = archived_format_sources()
    names = {source.split("/")[1] for source in sources}
    if (len(sources), len(names)) == (ARCHIVED_FORMAT_CASES[0], ARCHIVED_FORMATS):
        return []
    return [
        (
            f"{LEDGER.relative_to(ROOT)}: {len(sources)} format cases in {len(names)} "
            f"formats, but the archived library has {ARCHIVED_FORMAT_CASES[0]} in "
            f"{ARCHIVED_FORMATS}"
        )
    ]


def main() -> int:
    if sys.argv[1:] == ["--print"]:
        conformance = discover(CONFORMANCE)
        print("conformance/cases/0.1:", by_operation(conformance))
        print("with the archived formats:", archived_totals(conformance))
        print("formats (1.0):", by_operation(discover(FORMATS)))
        return 0
    problems = ledger_problems()
    problems += [problem for claim in claims() for problem in wrong_claims(claim)]
    for problem in problems:
        print(problem, file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
