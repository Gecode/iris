"""Write the issue text for a failed assurance run.

The assurance workflow downloads every artifact of the run into one
directory, an artifact per subdirectory, and lists the run's artifacts with
the GitHub API as JSON lines of `{"name": ..., "id": ...}`. This script prints
Markdown that names the failed jobs, links each artifact, and inlines its
files, escaped and truncated, so that small reproducers can be read without
downloading anything. The reduced case of a differential run comes before the
original one, which can hold more files than are shown. libFuzzer's slow-unit
files are only listed: they are reports, not failures.

Usage: python3 -I scripts/assurance-report.py --run-url URL --commit SHA
           --jobs NEEDS_JSON --artifacts DIR --artifact-ids JSONL
"""

from __future__ import annotations

import argparse
import json
import sys
from dataclasses import dataclass
from pathlib import Path

# GitHub rejects issue and comment bodies over 65536 characters.
BODY_LIMIT = 60000
# Escaping can quadruple a file, so ten of these fit in one body.
FILE_BYTES_SHOWN = 1024
FILES_SHOWN_PER_ARTIFACT = 10
SLOW_UNIT_PREFIX = "slow-unit-"
# Where `iris-conformance differential --keep` puts the case before reduction
ORIGINAL_CASE = "original"


@dataclass(frozen=True)
class Artifact:
    name: str
    url: str | None
    directory: Path
    files: list[Path]  # relative to directory


def main() -> None:
    arguments = parse_arguments()
    jobs = json.loads(arguments.jobs)
    artifact_urls = read_artifact_urls(arguments.artifact_ids, arguments.run_url)
    artifacts = collect_artifacts(arguments.artifacts, artifact_urls)
    sys.stdout.write(render_report(arguments.run_url, arguments.commit, jobs, artifacts))


def parse_arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--run-url", required=True)
    parser.add_argument("--commit", required=True)
    parser.add_argument("--jobs", required=True, help="the workflow's needs context as JSON")
    parser.add_argument("--artifacts", required=True, type=Path)
    parser.add_argument("--artifact-ids", required=True, type=Path)
    return parser.parse_args()


def read_artifact_urls(path: Path, run_url: str) -> dict[str, str]:
    urls: dict[str, str] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.strip():
            artifact = json.loads(line)
            urls[artifact["name"]] = f"{run_url}/artifacts/{artifact['id']}"
    return urls


def collect_artifacts(directory: Path, urls: dict[str, str]) -> list[Artifact]:
    if not directory.is_dir():
        return []
    return [
        Artifact(
            name=artifact.name,
            url=urls.get(artifact.name),
            directory=artifact,
            files=sorted(
                (path.relative_to(artifact) for path in artifact.rglob("*") if path.is_file()),
                key=lambda path: (path.parts[0] == ORIGINAL_CASE, path),
            ),
        )
        for artifact in sorted(directory.iterdir())
        if artifact.is_dir()
    ]


def render_report(
    run_url: str, commit: str, jobs: dict[str, dict[str, object]], artifacts: list[Artifact]
) -> str:
    lines = [
        f"The [scheduled assurance run]({run_url}) failed on {commit}.",
        "",
        "| Job | Result |",
        "|---|---|",
        *(f"| {name} | {job['result']} |" for name, job in jobs.items()),
        "",
    ]
    if not artifacts:
        lines.append("The run uploaded no artifacts; see its logs.")
        return "\n".join(lines) + "\n"
    lines += [
        "Inlined files show bytes outside printable ASCII as `\\xNN` and a",
        "backslash as `\\\\`, and keep line feeds. A file longer than",
        f"{FILE_BYTES_SHOWN} bytes shows its head and its tail.",
        "",
    ]
    body = "\n".join(lines) + "\n"
    for artifact in artifacts:
        section = render_artifact(artifact)
        if len(body) + len(section) > BODY_LIMIT:
            return body + "\nMore artifacts are on the run's page.\n"
        body += section
    return body


def render_artifact(artifact: Artifact) -> str:
    link = f" ([download]({artifact.url}))" if artifact.url else ""
    lines = [f"## {artifact.name}{link}", ""]
    reproducers = [path for path in artifact.files if not path.name.startswith(SLOW_UNIT_PREFIX)]
    slow_units = [path for path in artifact.files if path.name.startswith(SLOW_UNIT_PREFIX)]
    for path in reproducers[:FILES_SHOWN_PER_ARTIFACT]:
        lines += render_file(artifact.directory / path, path)
    if len(reproducers) > FILES_SHOWN_PER_ARTIFACT:
        lines.append(
            f"{len(reproducers) - FILES_SHOWN_PER_ARTIFACT} more files are in the artifact."
        )
        lines.append("")
    if slow_units:
        lines.append(f"{len(slow_units)} slow-unit files are in the artifact.")
        lines.append("")
    return "\n".join(lines) + "\n"


def render_file(path: Path, shown_path: Path) -> list[str]:
    """Show a short file whole, and a long one by its head and its tail,
    where a log's failure usually is."""
    data = path.read_bytes()
    lines = [f"`{shown_path}` ({len(data)} bytes):", ""]
    if len(data) <= FILE_BYTES_SHOWN:
        return lines + code_block(data)
    half = FILE_BYTES_SHOWN // 2
    left_out = len(data) - 2 * half
    return [
        *lines,
        *code_block(data[:half]),
        f"{left_out} bytes left out.",
        "",
        *code_block(data[-half:]),
    ]


def code_block(data: bytes) -> list[str]:
    text = escape_bytes(data)
    fence = "`" * max(3, longest_backtick_run(text) + 1)
    return [fence, text, fence, ""]


def escape_bytes(data: bytes) -> str:
    """Spell bytes as printable ASCII that `codecs.escape_decode` reverses."""
    pieces = []
    for byte in data:
        if byte == 0x5C:
            pieces.append("\\\\")
        elif byte == 0x0A or 0x20 <= byte <= 0x7E:
            pieces.append(chr(byte))
        else:
            pieces.append(f"\\x{byte:02x}")
    return "".join(pieces)


def longest_backtick_run(text: str) -> int:
    longest = current = 0
    for character in text:
        current = current + 1 if character == "`" else 0
        longest = max(longest, current)
    return longest


if __name__ == "__main__":
    main()
