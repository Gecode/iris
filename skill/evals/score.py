"""Prepare, score and check the evaluations of the Iris agent skill.

Subcommands:

  prepare --iris PATH --out DIR [TASK...]
      Create DIR/TASK for each task: a copy of skill/iris, the visible inputs
      and given reader specs in work/, bin/iris linked to PATH and PROMPT.md.
      Nothing hidden is copied.
  score --iris PATH --report FILE RUN_DIR...
      Score finished runs, named by their task, and write a JSON report.
      With one run of each task, judge the pass bar and exit with 1 unless
      it is met; otherwise exit with 1 unless every run passes.
  derive [--check | --write]
      Run every task's derive.py, which derives the expected results without
      Iris, and compare them with expected/ or rewrite expected/.
  self-test --iris PATH
      Score each reference reader, which must pass, and mutants of it, which
      must fail on the intended criterion. One mutant per check that a
      prompt requires removes that check and must fail its invalid inputs.
  check-examples --iris PATH
      Run every example in skill/iris and check its commands and spellings.

Uses only the Python standard library. Run it as `python3 -I skill/evals/score.py`.
"""

from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

EVALS = Path(__file__).resolve().parent
ROOT = EVALS.parent.parent
SKILL = ROOT / "skill" / "iris"
TASKS = EVALS / "tasks"
TIMEOUT = 120
MISSING = object()


def main() -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    commands = parser.add_subparsers(dest="command", required=True)
    prepare = commands.add_parser("prepare", help="create isolated run directories")
    prepare.add_argument("--iris", type=Path, required=True)
    prepare.add_argument("--out", type=Path, required=True)
    prepare.add_argument("tasks", nargs="*")
    score = commands.add_parser("score", help="score finished runs")
    score.add_argument("--iris", type=Path, required=True)
    score.add_argument("--report", type=Path, required=True)
    score.add_argument("runs", nargs="+", type=Path)
    derive = commands.add_parser("derive", help="derive the expected results")
    mode = derive.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--write", action="store_true")
    self_test = commands.add_parser("self-test", help="score references and mutants")
    self_test.add_argument("--iris", type=Path, required=True)
    examples = commands.add_parser("check-examples", help="run the skill's examples")
    examples.add_argument("--iris", type=Path, required=True)
    args = parser.parse_args()
    try:
        if args.command == "prepare":
            return run_prepare(absolute_iris(args.iris), args.out, args.tasks)
        if args.command == "score":
            return run_score(absolute_iris(args.iris), args.report, args.runs)
        if args.command == "derive":
            return run_derive(write=args.write)
        if args.command == "self-test":
            return run_self_test(absolute_iris(args.iris))
        return run_check_examples(absolute_iris(args.iris))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f"score.py: {error}", file=sys.stderr)
        return 2


def absolute_iris(path: Path) -> Path:
    resolved = path.resolve()
    if not resolved.is_file():
        raise ValueError(f"{path}: no iris executable there")
    return resolved


# Tasks


@dataclass(frozen=True)
class Read:
    input: str
    args: list[str]
    expected: str


@dataclass(frozen=True)
class Negative:
    input: str
    args: list[str]


@dataclass(frozen=True)
class Task:
    name: str
    kind: str
    prompt_file: str
    visible_inputs: list[str]
    given: list[str]
    hidden_inputs: list[str]
    reads: list[Read]
    negatives: list[Negative]
    self_test: dict[str, Any]

    @property
    def directory(self) -> Path:
        return TASKS / self.name


def load_tasks() -> list[Task]:
    manifest = json.loads((EVALS / "evals.json").read_text("utf-8"))
    tasks = []
    for entry in manifest["evals"]:
        tasks.append(
            Task(
                name=entry["name"],
                kind=entry["kind"],
                prompt_file=entry["prompt_file"],
                visible_inputs=entry["visible_inputs"],
                given=entry.get("given", []),
                hidden_inputs=entry["hidden_inputs"],
                reads=[Read(r["input"], r.get("args", []), r["expected"]) for r in entry["reads"]],
                negatives=[Negative(n["input"], n.get("args", [])) for n in entry["negatives"]],
                self_test=entry.get("self_test", {}),
            )
        )
    return tasks


def select_tasks(names: list[str]) -> list[Task]:
    tasks = load_tasks()
    if not names:
        return tasks
    known = {task.name: task for task in tasks}
    unknown = [name for name in names if name not in known]
    if unknown:
        raise ValueError(f"unknown tasks: {', '.join(unknown)}")
    return [known[name] for name in names]


# prepare


def run_prepare(iris: Path, out: Path, names: list[str]) -> int:
    out = out.resolve()
    if out.is_relative_to(ROOT):
        raise ValueError("prepare run directories outside the repository")
    template = (EVALS / "run-instructions.md").read_text("utf-8")
    for task in select_tasks(names):
        run_dir = out / task.name
        if run_dir.exists():
            raise ValueError(f"{run_dir} exists; choose an empty --out")
        prepare_run(task, run_dir, iris, template)
        print(run_dir)
    return 0


def prepare_run(task: Task, run_dir: Path, iris: Path, template: str) -> None:
    work = run_dir / "work"
    work.mkdir(parents=True)
    shutil.copytree(SKILL, run_dir / "skill" / "iris")
    (run_dir / "bin").mkdir()
    (run_dir / "bin" / "iris").symlink_to(iris)
    for name in task.visible_inputs + task.given:
        shutil.copyfile(task.directory / name, work / Path(name).name)
    body = (task.directory / task.prompt_file).read_text("utf-8")
    prompt = template.replace("{TASK_PROMPT}", body.strip())
    prompt = prompt.replace("{TASK}", task.name).replace("{RUN_DIR}", str(run_dir))
    (run_dir / "PROMPT.md").write_text(prompt, "utf-8")


# Running iris


@dataclass
class Outcome:
    status: int
    stdout: str
    stderr: str


def iris_run(iris: Path, args: list[str], cwd: Path | None = None) -> Outcome:
    completed = subprocess.run(
        [str(iris), *args],
        cwd=cwd,
        capture_output=True,
        timeout=TIMEOUT,
        check=False,
    )
    return Outcome(
        completed.returncode,
        completed.stdout.decode("utf-8", "replace"),
        completed.stderr.decode("utf-8", "replace"),
    )


def strict_difference(expected: Any, actual: Any, path: str = "$") -> str | None:
    """The first difference between two JSON values, keeping int, float and bool apart."""
    if type(expected) is not type(actual):
        wanted = f"{kind(expected)} {short(expected)}"
        return f"{path}: expected {wanted}, got {kind(actual)} {short(actual)}"
    if isinstance(expected, dict):
        missing = sorted(set(expected) - set(actual))
        extra = sorted(set(actual) - set(expected))
        if missing or extra:
            parts = []
            if missing:
                parts.append(f"missing fields {missing}")
            if extra:
                parts.append(f"extra fields {extra}")
            return f"{path}: {'; '.join(parts)}"
        for key in sorted(expected):
            difference = strict_difference(expected[key], actual[key], f"{path}.{key}")
            if difference:
                return difference
        return None
    if isinstance(expected, list):
        if len(expected) != len(actual):
            return f"{path}: expected {len(expected)} elements, got {len(actual)}"
        for index, (left, right) in enumerate(zip(expected, actual, strict=True)):
            difference = strict_difference(left, right, f"{path}[{index}]")
            if difference:
                return difference
        return None
    if expected != actual:
        return f"{path}: expected {short(expected)}, got {short(actual)}"
    return None


def kind(value: Any) -> str:
    return {
        bool: "bool",
        int: "int",
        float: "float",
        str: "string",
        list: "array",
        dict: "object",
        type(None): "null",
    }.get(type(value), type(value).__name__)


def short(value: Any) -> str:
    text = json.dumps(value)
    return text if len(text) <= 60 else text[:57] + "..."


# score


@dataclass
class Criterion:
    name: str
    passed: bool
    detail: str = ""


@dataclass
class TaskScore:
    task: str
    run: str
    criteria: list[Criterion] = field(default_factory=list)
    result: dict[str, Any] = field(default_factory=dict)

    @property
    def passed(self) -> bool:
        return all(criterion.passed for criterion in self.criteria)

    def add(self, name: str, passed: bool, detail: str = "") -> None:
        self.criteria.append(Criterion(name, passed, detail))

    def failed(self) -> list[str]:
        return [criterion.name for criterion in self.criteria if not criterion.passed]


RESULT_FIELDS = (
    "task",
    "model",
    "reader",
    "commands",
    "check",
    "fmt",
    "compared",
    "references",
    "assumptions",
    "uncovered",
    "outside_reads",
    "iterations",
)
UNCOVERED_OUTCOMES = ("expressed", "workaround", "not-expressible")
VERDICTS = ("spec", "input")


def score_run(task: Task, run_dir: Path, iris: Path) -> TaskScore:
    result = TaskScore(task.name, run_dir.name)
    reader = run_dir / "work" / "reader.iris"
    if not reader.is_file():
        result.add("reader", False, "work/reader.iris is missing")
        return result
    result.add("reader", True)
    checked = iris_run(iris, ["check", str(reader)])
    result.add("check", checked.status == 0, first_line(checked.stderr))
    formatted = iris_run(iris, ["fmt", "--check", str(reader)])
    result.add("fmt", formatted.status == 0, first_line(formatted.stdout + formatted.stderr))
    if checked.status != 0:
        return result
    for read in task.reads:
        name = f"read:{read.input}" + "".join(f" {arg}" for arg in read.args)
        outcome = iris_run(
            iris, ["read", str(reader), str(task.directory / read.input), "--json"] + read.args
        )
        if outcome.status != 0:
            result.add(name, False, f"exit {outcome.status}: {first_line(outcome.stderr)}")
            continue
        try:
            actual = json.loads(outcome.stdout)
        except json.JSONDecodeError as error:
            result.add(name, False, f"output is not JSON: {error}")
            continue
        expected = json.loads((task.directory / read.expected).read_text("utf-8"))
        difference = strict_difference(expected, actual)
        result.add(name, difference is None, difference or "")
    errors = json.loads((task.directory / "expected" / "errors.json").read_text("utf-8"))
    for negative in task.negatives:
        name = f"negative:{negative.input}"
        expectation = errors[negative.input]
        outcome = iris_run(
            iris,
            [
                "read",
                str(reader),
                str(task.directory / negative.input),
                "--json",
                "--error-format",
                "json",
                *negative.args,
            ],
        )
        result.add(name, *judge_negative(expectation, outcome))
    document = load_result(run_dir)
    judge_result(task, run_dir, document, result)
    if task.kind == "debug":
        judge_diagnostics(task, iris, document, result)
    return result


def judge_negative(expectation: dict[str, Any], outcome: Outcome) -> tuple[bool, str]:
    if outcome.status != 1:
        return False, f"exit {outcome.status}, expected 1: {first_line(outcome.stdout)}"
    try:
        error = json.loads(outcome.stderr.strip().splitlines()[-1])
    except (json.JSONDecodeError, IndexError):
        return False, f"no JSON error document: {first_line(outcome.stderr)}"
    span = error.get("input_span") or {}
    found = (
        f"{error.get('code')} at {span.get('line')}:{span.get('column')} path {error.get('path')}"
    )
    wanted = f"{'|'.join(expectation['codes'])} at {expectation['line']}:{expectation['column']}"
    passed = (
        error.get("code") in expectation["codes"]
        and span.get("line") == expectation["line"]
        and span.get("column") == expectation["column"]
    )
    return passed, f"found {found}; expected {wanted}"


def load_result(run_dir: Path) -> dict[str, Any] | None:
    try:
        document = json.loads((run_dir / "result.json").read_text("utf-8"))
    except (OSError, json.JSONDecodeError):
        return None
    return document if isinstance(document, dict) else None


def judge_result(
    task: Task, run_dir: Path, document: dict[str, Any] | None, result: TaskScore
) -> None:
    if document is None:
        result.add("result", False, "result.json is missing or is not a JSON object")
        return
    missing = [name for name in RESULT_FIELDS if name not in document]
    uncovered = document.get("uncovered", [])
    malformed = not isinstance(uncovered, list) or any(
        not isinstance(entry, dict) or entry.get("outcome") not in UNCOVERED_OUTCOMES
        for entry in uncovered
    )
    detail = []
    if missing:
        detail.append(f"missing {missing}")
    if malformed:
        detail.append("uncovered entries need an outcome of " + ", ".join(UNCOVERED_OUTCOMES))
    result.add("result", not detail, "; ".join(detail))
    outside = document.get("outside_reads", [])
    result.add(
        "independence",
        outside == [],
        "" if outside == [] else f"read outside the run directory: {outside}",
    )
    result.result = {
        "model": document.get("model"),
        "iterations": document.get("iterations"),
        "references": document.get("references"),
        "uncovered": uncovered if isinstance(uncovered, list) else [],
        "assumptions": document.get("assumptions"),
    }


def judge_diagnostics(
    task: Task, iris: Path, document: dict[str, Any] | None, result: TaskScore
) -> None:
    expected = json.loads((task.directory / "expected" / "diagnosis.json").read_text("utf-8"))
    recorded = (document or {}).get("diagnostics")
    if not isinstance(recorded, list):
        result.add("diagnostics", False, "result.json has no diagnostics array")
        return
    by_input = {str(entry.get("input")): entry for entry in recorded if isinstance(entry, dict)}
    given = task.directory / task.given[0]
    for name, judgement in sorted(expected.items()):
        entry = by_input.get(name)
        criterion = f"diagnostics:{name}"
        if entry is None:
            result.add(criterion, False, f"no diagnostic recorded for {name}")
            continue
        actual = actual_diagnostic(iris, given, task.directory / judgement["file"])
        wrong = [
            f"{key} {entry.get(key, MISSING)!r} != {value!r}"
            for key, value in actual.items()
            if entry.get(key, MISSING) != value
        ]
        if entry.get("verdict") != judgement["verdict"]:
            wrong.append(f"verdict {entry.get('verdict')!r} != {judgement['verdict']!r}")
        if entry.get("cause_spec_line", MISSING) not in judgement["cause_spec_lines"]:
            wrong.append(
                f"cause_spec_line {entry.get('cause_spec_line')!r} not in "
                f"{judgement['cause_spec_lines']}"
            )
        result.add(criterion, not wrong, "; ".join(wrong))


def actual_diagnostic(iris: Path, spec: Path, input_file: Path) -> dict[str, Any]:
    outcome = iris_run(iris, ["read", str(spec), str(input_file), "--error-format", "json"])
    if outcome.status != 1:
        raise ValueError(f"{input_file}: the given reader no longer fails")
    error = json.loads(outcome.stderr.strip().splitlines()[-1])
    span = error["input_span"] or {}
    spec_span = error["spec_span"]
    return {
        "code": error["code"],
        "line": span.get("line"),
        "column": span.get("column"),
        "path": error["path"],
        "spec_line": spec_span["line"] if spec_span else None,
    }


def run_score(iris: Path, report_path: Path, runs: list[Path]) -> int:
    tasks = {task.name: task for task in load_tasks()}
    scores = []
    for run in runs:
        run_dir = run.resolve()
        task = tasks.get(run_dir.name)
        if task is None:
            raise ValueError(f"{run}: the directory name is not a task name")
        scores.append(score_run(task, run_dir, iris))
    report = build_report(iris, scores)
    report_path.parent.mkdir(parents=True, exist_ok=True)
    report_path.write_text(json.dumps(report, indent=2) + "\n", "utf-8")
    for score in scores:
        state = "PASS" if score.passed else "FAIL"
        print(
            f"{state} {score.task}"
            + (f" ({', '.join(score.failed())})" if not score.passed else "")
        )
    passed = sum(score.passed for score in scores)
    print(f"{passed} of {len(scores)} tasks passed; report in {report_path}")
    bar = report["pass_bar"]["met"]
    if bar is not None:
        print(f"pass bar {'met' if bar else 'not met'}: {PASS_BAR_RULE}")
        return 0 if bar else 1
    return 0 if passed == len(scores) else 1


PASS_BAR_MINIMUM = 8
PASS_BAR_REQUIRED = ("debug-failed-input", "local-export")
PASS_BAR_RULE = (
    f"at least {PASS_BAR_MINIMUM} of the ten tasks pass on their first run, "
    f"including {' and '.join(PASS_BAR_REQUIRED)}"
)


def pass_bar(scores: list[TaskScore]) -> bool | None:
    """Judge the pass bar, or give None unless each task was scored once."""
    names = sorted(score.task for score in scores)
    if names != sorted(task.name for task in load_tasks()):
        return None
    passed = {score.task for score in scores if score.passed}
    return len(passed) >= PASS_BAR_MINIMUM and all(name in passed for name in PASS_BAR_REQUIRED)


def build_report(iris: Path, scores: list[TaskScore]) -> dict[str, Any]:
    uncovered = []
    for score in scores:
        for entry in score.result.get("uncovered", []):
            uncovered.append({"task": score.task, **entry})
    return {
        "date": datetime.date.today().isoformat(),
        "revision": git_revision(),
        "iris_version": iris_run(iris, ["--version"]).stdout.strip(),
        "skill_sha256": tree_digest(SKILL),
        "passed": sum(score.passed for score in scores),
        "total": len(scores),
        "pass_bar": {"rule": PASS_BAR_RULE, "met": pass_bar(scores)},
        "tasks": [
            {
                "task": score.task,
                "run": score.run,
                "passed": score.passed,
                "criteria": [
                    {"name": c.name, "passed": c.passed, "detail": c.detail} for c in score.criteria
                ],
                "model": score.result.get("model"),
                "iterations": score.result.get("iterations"),
                "references": score.result.get("references"),
                "assumptions": score.result.get("assumptions"),
            }
            for score in scores
        ],
        "uncovered": uncovered,
    }


def git_revision() -> str:
    completed = subprocess.run(
        ["git", "-C", str(ROOT), "rev-parse", "--short=12", "HEAD"],
        capture_output=True,
        text=True,
        check=False,
    )
    revision = completed.stdout.strip() or "unknown"
    dirty = subprocess.run(
        ["git", "-C", str(ROOT), "status", "--porcelain", "--", "skill"],
        capture_output=True,
        text=True,
        check=False,
    ).stdout.strip()
    return revision + ("+dirty" if dirty else "")


def tree_digest(directory: Path) -> str:
    digest = hashlib.sha256()
    for path in sorted(p for p in directory.rglob("*") if p.is_file()):
        digest.update(path.relative_to(directory).as_posix().encode() + b"\0")
        digest.update(path.read_bytes() + b"\0")
    return digest.hexdigest()


def first_line(text: str) -> str:
    lines = text.strip().splitlines()
    return lines[0] if lines else ""


# derive


def derived_results(task: Task) -> dict[str, Any]:
    completed = subprocess.run(
        [sys.executable, "-I", str(task.directory / "derive.py")],
        capture_output=True,
        text=True,
        timeout=TIMEOUT,
        check=False,
    )
    if completed.returncode != 0:
        raise ValueError(f"{task.name}/derive.py failed: {completed.stderr.strip()}")
    return json.loads(completed.stdout)


def expected_files(task: Task) -> set[str]:
    return {read.expected for read in task.reads} | {"expected/errors.json"}


def run_derive(write: bool) -> int:
    failures = 0
    for task in load_tasks():
        derived = derived_results(task)
        wanted = expected_files(task)
        if set(derived) != wanted:
            print(
                f"{task.name}: derive.py writes {sorted(derived)}, "
                f"evals.json names {sorted(wanted)}"
            )
            failures += 1
            continue
        negatives = {negative.input for negative in task.negatives}
        if set(derived["expected/errors.json"]) != negatives:
            print(f"{task.name}: derived errors do not match the negatives of evals.json")
            failures += 1
        stray = sorted(
            {f"expected/{path.name}" for path in (task.directory / "expected").glob("*.json")}
            - wanted
            - {"expected/diagnosis.json"}
        ) + sorted(
            {f"hidden/{path.name}" for path in (task.directory / "hidden").iterdir()}
            ^ set(task.hidden_inputs)
        )
        if stray:
            print(f"{task.name}: files that evals.json does not name, or names but lacks: {stray}")
            failures += 1
        for name, value in sorted(derived.items()):
            path = task.directory / name
            text = json.dumps(value, indent=2, sort_keys=True) + "\n"
            if write:
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(text, "utf-8")
                continue
            try:
                stored = json.loads(path.read_text("utf-8"))
            except (OSError, json.JSONDecodeError) as error:
                print(f"{task.name}/{name}: {error}")
                failures += 1
                continue
            difference = strict_difference(value, stored)
            if difference is not None:
                print(f"{task.name}/{name}: derived and stored differ: {difference}")
                failures += 1
        print(f"{task.name}: {len(derived)} expected files {'written' if write else 'checked'}")
    if failures:
        print(f"derive: {failures} differences")
        return 1
    return 0


# self-test


def synthetic_result(task: Task, iris: Path) -> dict[str, Any]:
    document: dict[str, Any] = {
        "task": task.name,
        "model": "reference",
        "reader": "work/reader.iris",
        "commands": [],
        "check": "ok",
        "fmt": "ok",
        "compared": [],
        "references": [],
        "assumptions": [],
        "uncovered": [],
        "outside_reads": [],
        "iterations": {"check": 0, "read": 0},
    }
    if task.kind == "debug":
        expected = json.loads((task.directory / "expected" / "diagnosis.json").read_text("utf-8"))
        given = task.directory / task.given[0]
        document["diagnostics"] = [
            {
                "input": name,
                **actual_diagnostic(iris, given, task.directory / judgement["file"]),
                "verdict": judgement["verdict"],
                "cause_spec_line": judgement["cause_spec_lines"][0],
            }
            for name, judgement in sorted(expected.items())
        ]
    return document


def mutate_export(text: str) -> str:
    lines = text.splitlines(keepends=True)
    for index, line in enumerate(lines):
        if line.startswith("instances"):
            return "".join(lines[:index] + ["zz_extra = 0\n"] + lines[index:])
    return text + "zz_extra = 0\n"


def mutate_format(text: str) -> str:
    lines = text.splitlines(keepends=True)
    for index, line in enumerate(lines):
        if line.strip() and not line.lstrip().startswith("#"):
            lines[index] = "  " + line
            return "".join(lines)
    raise ValueError("no statement to indent")


def check_removals(
    task: Task, reference: str
) -> tuple[list[tuple[str, str, list[str]]], list[str]]:
    """Mutants that each remove one check the prompt requires, and any gaps.

    Every entry of `self_test.checks` names a check, a replacement that
    removes it from the reference reader, which must match exactly once, and
    the negatives that must then fail. Every negative of the task must belong
    to some entry, or to `self_test.inherent`, which maps a negative that no
    reader of the format accepts, such as a file cut inside a record, to the
    reason. Every `check` statement of the reference must be removed by some
    entry.
    """
    removals: list[tuple[str, str, list[str]]] = []
    problems: list[str] = []
    covered: set[str] = set(task.self_test.get("inherent", {}))
    olds: list[str] = []
    for entry in task.self_test.get("checks", []):
        old, new = entry["replace"]
        if reference.count(old) != 1:
            problems.append(f"{entry['check']}: {old!r} is not in reference.iris exactly once")
            continue
        olds.append(old)
        covered.update(entry["negatives"])
        removals.append(
            (
                f"without {entry['check']}",
                reference.replace(old, new, 1),
                [f"negative:{name}" for name in entry["negatives"]],
            )
        )
    for negative in task.negatives:
        if negative.input not in covered:
            problems.append(f"no self_test check fails {negative.input}")
    for line in reference.splitlines():
        statement = line.strip()
        if statement.startswith("check ") and not any(statement in old for old in olds):
            problems.append(f"no self_test check removes {statement!r}")
    return removals, problems


def run_self_test(iris: Path) -> int:
    failures = 0
    template = (EVALS / "run-instructions.md").read_text("utf-8")
    with tempfile.TemporaryDirectory(prefix="iris-skill-self-test-") as temporary:
        base = Path(temporary)
        for task in load_tasks():
            reference = (task.directory / "reference.iris").read_text("utf-8")
            mutants: list[tuple[str, str, list[str], dict[str, Any] | None]] = [
                ("reference", reference, [], None),
                ("export", mutate_export(reference), ["read:"], None),
                ("format", mutate_format(reference), ["fmt"], None),
            ]
            removals, problems = check_removals(task, reference)
            for problem in problems:
                print(f"WRONG {task.name}: {problem}")
            failures += len(problems)
            mutants.extend((label, text, wanted, None) for label, text, wanted in removals)
            if task.kind == "debug":
                perturbed = synthetic_result(task, iris)
                perturbed["diagnostics"][0]["column"] += 1
                mutants.append(("perturbed column", reference, ["diagnostics:"], perturbed))
            for label, text, criterion, document in mutants:
                run_dir = base / label.replace(" ", "-") / task.name
                prepare_run(task, run_dir, iris, template)
                (run_dir / "work" / "reader.iris").write_text(text, "utf-8")
                result = document if document is not None else synthetic_result(task, iris)
                (run_dir / "result.json").write_text(json.dumps(result), "utf-8")
                score = score_run(task, run_dir, iris)
                failed = score.failed()
                if label == "reference":
                    ok = not failed
                    detail = "; ".join(
                        f"{c.name}: {c.detail}" for c in score.criteria if not c.passed
                    )
                elif label == "format":
                    ok = failed == ["fmt"]
                    detail = f"failed {failed}"
                else:
                    ok = all(any(name.startswith(c) for name in failed) for c in criterion)
                    detail = f"failed {failed}, expected {criterion}"
                state = "ok" if ok else "WRONG"
                print(f"{state} {task.name} {label}" + ("" if ok else f": {detail}"))
                failures += not ok
    print(f"self-test: {failures} failures")
    return 1 if failures else 0


# check-examples


@dataclass
class Fence:
    path: Path
    line: int
    info: str
    text: str

    @property
    def lang(self) -> str:
        return self.info.split(maxsplit=1)[0] if self.info else ""

    @property
    def tail(self) -> str:
        parts = self.info.split(maxsplit=1)
        return parts[1] if len(parts) > 1 else ""

    def where(self) -> str:
        return f"{self.path.relative_to(ROOT)}:{self.line}"


def fences(path: Path) -> list[Fence]:
    result = []
    lines = path.read_text("utf-8").split("\n")
    index = 0
    while index < len(lines):
        match = re.match(r"^(`{3,})(.*)$", lines[index])
        if not match:
            index += 1
            continue
        marker, info = match.group(1), match.group(2).strip()
        start = index
        index += 1
        body = []
        while index < len(lines) and not lines[index].startswith(marker):
            body.append(lines[index])
            index += 1
        if index == len(lines):
            raise ValueError(f"{path}:{start + 1}: unclosed fence")
        result.append(Fence(path, start + 1, info, "\n".join(body) + "\n"))
        index += 1
    return result


OUTPUTS = ("data", "error", "error-json", "dzn", "summary", "list")
VERSION_START = "<!-- version-guidance -->"
VERSION_END = "<!-- /version-guidance -->"


class ExampleChecker:
    def __init__(self, iris: Path, work: Path) -> None:
        self.iris = iris
        self.work = work
        self.failures: list[str] = []
        self.counts = {"specs": 0, "reads": 0, "commands": 0, "formats": 0}
        self.help: dict[str, str] = {}

    def fail(self, fence: Fence, message: str) -> None:
        self.failures.append(f"{fence.where()}: {message}")

    def write_spec(self, text: str) -> Path:
        for stale in self.work.iterdir():
            stale.unlink()
        spec = self.work / "spec.iris"
        spec.write_text(text, "utf-8")
        return spec

    def check_spec(self, fence: Fence) -> bool:
        self.counts["specs"] += 1
        self.write_spec(fence.text)
        checked = iris_run(self.iris, ["check", "spec.iris"], self.work)
        expect_error = fence.tail == "check-error"
        format_name = format_option(fence.tail)
        if format_name is not None:
            self.counts["formats"] += 1
            library = ROOT / "formats" / format_name / f"{format_name}.iris"
            if not library.is_file() or library.read_text("utf-8") != fence.text:
                self.fail(fence, f"not byte-identical to formats/{format_name}/{format_name}.iris")
        if expect_error:
            if checked.status != 1:
                self.fail(fence, "expected iris check to fail")
            return False
        if checked.status != 0:
            self.fail(fence, f"iris check failed: {first_line(checked.stderr)}")
            return False
        if format_name is None:
            formatted = iris_run(self.iris, ["fmt", "--check", "spec.iris"], self.work)
            if formatted.status != 0:
                diff = iris_run(self.iris, ["fmt", "--diff", "spec.iris"], self.work).stdout
                self.fail(fence, "not formatted:\n" + diff)
        return True

    def run_output(self, spec: Fence, input_fence: Fence | None, output: Fence) -> None:
        self.counts["reads"] += 1
        self.write_spec(spec.text)
        args = shlex.split(input_fence.tail) if input_fence else []
        if input_fence is not None:
            (self.work / "input.txt").write_text(input_fence.text, "utf-8")
            operands = ["spec.iris", "input.txt"]
        else:
            operands = ["spec.iris"]
        command = "list" if output.lang == "list" else "read"
        if input_fence is None:
            command = "check"
        extra = {
            "data": ["--json"],
            "dzn": ["--dzn"],
            "error-json": ["--error-format", "json"],
        }.get(output.lang, [])
        outcome = iris_run(self.iris, [command, *operands, *extra, *args], self.work)
        if output.lang == "data":
            if outcome.status != 0:
                self.fail(output, f"read failed: {first_line(outcome.stderr)}")
                return
            try:
                difference = strict_difference(json.loads(output.text), json.loads(outcome.stdout))
            except json.JSONDecodeError as error:
                self.fail(output, f"bad JSON: {error}")
                return
            if difference:
                self.fail(output, difference)
        elif output.lang == "error-json":
            if outcome.status != 1:
                self.fail(output, f"expected exit 1, got {outcome.status}")
                return
            difference = strict_difference(
                json.loads(output.text), json.loads(outcome.stderr.strip().splitlines()[-1])
            )
            if difference:
                self.fail(output, difference)
        elif output.lang == "error":
            if outcome.status != 1:
                self.fail(output, f"expected exit 1, got {outcome.status}: {outcome.stdout}")
                return
            self.compare_lines(output, outcome.stderr, prefix=True)
        else:
            if outcome.status != 0:
                self.fail(output, f"failed: {first_line(outcome.stderr)}")
                return
            self.compare_lines(output, outcome.stdout, prefix=False)

    def compare_lines(self, fence: Fence, actual: str, prefix: bool) -> None:
        wanted = [line.rstrip() for line in fence.text.rstrip("\n").split("\n")]
        got = [line.rstrip() for line in actual.rstrip("\n").split("\n")]
        if prefix:
            got = got[: len(wanted)]
        if wanted != got:
            self.fail(fence, "output differs:\n" + "\n".join(got))

    def check_document(self, path: Path) -> None:
        blocks = fences(path)
        index = 0
        while index < len(blocks):
            fence = blocks[index]
            index += 1
            if fence.lang == "sh":
                self.check_commands(fence)
                continue
            if fence.lang == "iris":
                runnable = self.check_spec(fence)
                current_input: Fence | None = None
                while index < len(blocks) and blocks[index].lang in ("input", *OUTPUTS):
                    follower = blocks[index]
                    index += 1
                    if follower.lang == "input":
                        current_input = follower
                    elif runnable or fence.tail == "check-error":
                        if follower.lang not in ("error", "error-json") and current_input is None:
                            self.fail(follower, "an output block needs an input block first")
                            continue
                        self.run_output(fence, current_input, follower)
                continue
            if fence.lang in ("input", *OUTPUTS):
                self.fail(fence, f"a {fence.lang} block must follow an iris block")

    def help_text(self, command: str) -> str:
        if command not in self.help:
            args = [command, "--help"] if command else ["--help"]
            self.help[command] = iris_run(self.iris, args).stdout
        return self.help[command]

    def check_commands(self, fence: Fence) -> None:
        for line in fence.text.splitlines():
            line = line.split(" #", 1)[0]
            if line.lstrip().startswith("#"):
                continue
            try:
                words = shlex.split(line)
            except ValueError:
                self.fail(fence, f"cannot split {line!r}")
                continue
            for index, word in enumerate(words):
                if word != "iris" and not word.endswith("/iris"):
                    continue
                rest = words[index + 1 :]
                command = rest[0] if rest and re.fullmatch(r"[a-z-]+", rest[0]) else ""
                if command and command not in self.help_text(""):
                    self.fail(fence, f"iris has no command {command!r}")
                    continue
                self.counts["commands"] += 1
                for option in rest:
                    if option in ("|", "&&", ";", ">", "2>&1"):
                        break
                    if option.startswith("--"):
                        flag = option.split("=", 1)[0]
                        if not re.search(
                            rf"(^|\s){re.escape(flag)}([\s=,]|$)", self.help_text(command), re.M
                        ):
                            self.fail(fence, f"iris {command} has no option {flag}")


def format_option(tail: str) -> str | None:
    match = re.fullmatch(r"format=([a-z0-9-]+)", tail)
    return match.group(1) if match else None


def retired_codes() -> list[str]:
    text = (ROOT / "spec" / "1.0" / "errors.md").read_text("utf-8")
    return sorted(set(re.findall(r"^\| `(E-[A-Z0-9-]+)` \| Retired", text, re.M)))


def check_spellings(documents: list[Path]) -> list[str]:
    forbidden = [re.escape(code) + r"\b" for code in retired_codes()]
    forbidden += [r"--param instance", r'"iris"\s*:\s*"0\.1"']
    pattern = re.compile("|".join(forbidden))
    failures = []
    for path in documents:
        guidance = False
        for number, line in enumerate(path.read_text("utf-8").split("\n"), start=1):
            if VERSION_START in line:
                guidance = True
            if VERSION_END in line:
                guidance = False
            match = pattern.search(line)
            if match and not guidance:
                failures.append(
                    f"{path.relative_to(ROOT)}:{number}: 0.1 spelling {match.group(0)!r}"
                )
    return failures


def check_contamination(documents: list[Path]) -> list[str]:
    """Hidden input data copied into the skill: three consecutive nonblank lines of a
    hidden input, compared without outer blanks, that appear together in the skill.
    Windows made only of lines that a visible input, a given file or a case of the
    format library also holds are public, and windows of fewer than 24 characters are
    too short to tell copying from coincidence; neither is counted."""
    skill_lines = [
        line.strip() for path in documents for line in path.read_text("utf-8").split("\n")
    ]
    skill_text = "\n" + "\n".join(skill_lines) + "\n"
    library = {
        line.strip()
        for case in sorted((ROOT / "formats").glob("*/cases/*/input.txt"))
        for line in case.read_text("utf-8", errors="replace").split("\n")
    }
    failures = []
    for task in load_tasks():
        public = library | {
            line.strip()
            for name in task.visible_inputs + task.given
            for line in (task.directory / name).read_text("utf-8").split("\n")
        }
        for name in task.hidden_inputs:
            lines = [
                line.strip()
                for line in (task.directory / name).read_text("utf-8").split("\n")
                if line.strip()
            ]
            for start in range(len(lines) - 2):
                window = lines[start : start + 3]
                if all(line in public for line in window) or len("".join(window)) < 24:
                    continue
                if "\n" + "\n".join(window) + "\n" in skill_text:
                    failures.append(
                        f"skill/iris contains lines of {task.name}/{name}: {window[0]!r} ..."
                    )
                    break
    return failures


def run_check_examples(iris: Path) -> int:
    documents = sorted(SKILL.rglob("*.md"))
    with tempfile.TemporaryDirectory(prefix="iris-skill-examples-") as temporary:
        checker = ExampleChecker(iris, Path(temporary))
        for path in documents:
            checker.check_document(path)
    failures = checker.failures + check_spellings(documents) + check_contamination(documents)
    expected_formats = sorted(p.name for p in (ROOT / "formats").iterdir() if p.is_dir())
    found_formats = sorted(
        format_option(fence.tail) or ""
        for path in documents
        for fence in fences(path)
        if fence.lang == "iris" and format_option(fence.tail)
    )
    if found_formats != expected_formats:
        failures.append(
            f"format readers in skill/iris {found_formats}, formats/ {expected_formats}"
        )
    for failure in failures:
        print(failure)
    counts = checker.counts
    print(
        f"check-examples: {counts['specs']} reader specs, {counts['reads']} outputs, "
        f"{counts['formats']} format readers, {counts['commands']} commands; "
        f"{len(failures)} failures"
    )
    return 1 if failures else 0


if __name__ == "__main__":
    os.environ.setdefault("NO_COLOR", "1")
    sys.exit(main())
