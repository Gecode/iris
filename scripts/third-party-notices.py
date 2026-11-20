#!/usr/bin/env python3
"""Write and check the third-party notices of the release artifacts.

Usage, from anywhere in the repository:

    python3 -I scripts/third-party-notices.py write
    python3 -I scripts/third-party-notices.py check
    python3 -I scripts/third-party-notices.py check-artifact COMPONENT FILE...

Each component's artifacts compile in Rust crates: the CLI archives (rust),
the wheels (python) and the WebAssembly module of the npm package
(typescript). `write` lists the licences of the third-party crates in each
component's dependency graph, without dev-dependencies, for the targets that
component releases, and writes them to the component's notices file. `check`
fails when a notices file differs from what `write` would write.
`check-artifact` fails unless each FILE, an archive, wheel, source
distribution or tarball, holds the component's notices file and the project's LICENSE.

`write` and `check` run cargo-about, pinned below, with scripts/about.toml,
which lists the licences that the crates may use and clarifies licence files
that cargo-about does not recognize. Both fail on a licence text that keeps a
template hole such as <year>, which means the crate's copyright line was lost.
See RELEASING.md.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
import tarfile
import textwrap
import tomllib
import zipfile
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

ROOT = Path(
    subprocess.run(
        ["git", "rev-parse", "--show-toplevel"],
        check=True,
        capture_output=True,
        text=True,
        cwd=Path(__file__).resolve().parent,
    ).stdout.strip()
)

CARGO_ABOUT_VERSION = "0.9.3"
CONFIG = ROOT / "scripts" / "about.toml"
NOTICES_NAME = "THIRD-PARTY-NOTICES.txt"
LICENSE = ROOT / "LICENSE"

# The holes of a licence template, such as SPDX's MIT text, which cargo-about
# falls back to when it finds no licence file it recognizes. A text with one
# has lost the crate's copyright line; scripts/about.toml can clarify which
# file the crate ships. Apache-2.0's "[yyyy] [name of copyright owner]" is in
# the licence's own appendix and is not a hole.
TEMPLATE_HOLE = re.compile(r"<(?:year|copyright holders?|owner|organization)>", re.IGNORECASE)


@dataclass(frozen=True)
class Component:
    title: str
    manifest: Path
    targets: tuple[str, ...]
    notices: Path


def components() -> dict[str, Component]:
    return {
        "rust": Component(
            title="the iris command-line archives",
            manifest=ROOT / "rust" / "iris-cli" / "Cargo.toml",
            targets=dist_targets(),
            notices=ROOT / "rust" / NOTICES_NAME,
        ),
        "python": Component(
            title="the gecode-iris Python wheels",
            manifest=ROOT / "python" / "Cargo.toml",
            targets=wheel_targets(),
            notices=ROOT / "python" / NOTICES_NAME,
        ),
        "typescript": Component(
            title="the WebAssembly module of the gecode-iris npm package",
            manifest=ROOT / "rust" / "iris-js" / "Cargo.toml",
            targets=("wasm32-unknown-unknown",),
            notices=ROOT / "typescript" / NOTICES_NAME,
        ),
    }


def dist_targets() -> tuple[str, ...]:
    """The targets of the CLI archives, from dist-workspace.toml."""
    with (ROOT / "dist-workspace.toml").open("rb") as file:
        return tuple(tomllib.load(file)["dist"]["targets"])


def wheel_targets() -> tuple[str, ...]:
    """The targets of the wheel matrix in the Python workflow."""
    workflow = (ROOT / ".github" / "workflows" / "python.yml").read_text(encoding="utf-8")
    targets = tuple(re.findall(r"^\s+target: ([\w-]+)$", workflow, re.MULTILINE))
    if not targets:
        raise SystemExit("python.yml: found no wheel targets")
    return targets


def main(argv: list[str]) -> int:
    match argv:
        case ["write"]:
            for component in components().values():
                component.notices.write_text(notices(component), encoding="utf-8", newline="\n")
                print(f"wrote {component.notices.relative_to(ROOT)}")
            return 0
        case ["check"]:
            return check_notices()
        case ["check-artifact", name, *artifacts] if artifacts and name in components():
            return check_artifacts(components()[name], [Path(path) for path in artifacts])
        case _:
            print(__doc__.strip(), file=sys.stderr)
            return 2


def check_notices() -> int:
    stale = [
        component.notices.relative_to(ROOT)
        for component in components().values()
        if not component.notices.is_file()
        or component.notices.read_text(encoding="utf-8") != notices(component)
    ]
    for path in stale:
        print(
            f"{path}: stale; run `python3 -I scripts/third-party-notices.py write`",
            file=sys.stderr,
        )
    return 1 if stale else 0


def notices(component: Component) -> str:
    """Render the notices file of one component."""
    licenses = third_party_licenses(cargo_about(component))
    sections = [
        (
            f"Third-party notices for {component.title}\n\n"
            "The Rust crates below are compiled into these files. Each section\n"
            "gives a licence text and the crates distributed under it. Iris itself\n"
            "is distributed under the MIT License in LICENSE.\n\n"
            f"Written by scripts/third-party-notices.py with cargo-about {CARGO_ABOUT_VERSION}.\n"
        )
    ]
    for license in licenses:
        users = "".join(f"  {crate}\n" for crate in license.crates)
        sections.append(f"{license.name} ({license.id}), used by:\n{users}\n{license.text}")
    rule = "\n" + "=" * 78 + "\n\n"
    return rule.join(sections)


@dataclass(frozen=True)
class License:
    id: str
    name: str
    text: str
    crates: tuple[str, ...]


def third_party_licenses(report: dict) -> list[License]:
    """The licence texts of the crates from a registry, each with its crates.

    The workspace's own crates come from paths and are under LICENSE.
    """
    licenses = []
    for entry in report["licenses"]:
        crates = sorted(
            {
                f"{crate['name']} {crate['version']}"
                for user in entry["used_by"]
                if (crate := user["crate"])["source"] is not None
            }
        )
        if crates:
            text = textwrap.dedent(entry["text"].replace("\r\n", "\n")).strip("\n") + "\n"
            if hole := TEMPLATE_HOLE.search(text):
                raise SystemExit(
                    f"{entry['id']} text of {', '.join(crates)} has the template hole "
                    f"{hole[0]}; clarify the crate's licence file in scripts/about.toml"
                )
            licenses.append(License(entry["id"], entry["name"], text, tuple(crates)))
    return sorted(licenses, key=lambda license: (license.id, license.crates))


def cargo_about(component: Component) -> dict:
    """Run cargo-about on one component and return its JSON report."""
    version = run(["cargo", "about", "--version"]).split()
    if version != ["cargo-about", CARGO_ABOUT_VERSION]:
        raise SystemExit(
            f"needs cargo-about {CARGO_ABOUT_VERSION}: cargo install cargo-about "
            f"--locked --version {CARGO_ABOUT_VERSION} --features cli"
        )
    manifest = str(component.manifest)
    # cargo-about reads crate sources offline, so the report never depends
    # on the network; fetch every target's crates first.
    run(["cargo", "fetch", "--locked", "--manifest-path", manifest])
    command = [
        "cargo", "about", "generate", "--format", "json", "--locked", "--offline", "--fail",
        "--config", str(CONFIG), "--manifest-path", manifest,
    ]  # fmt: skip
    for target in component.targets:
        command += ["--target", target]
    return json.loads(run(command))


def run(command: list[str]) -> str:
    result = subprocess.run(command, check=False, capture_output=True, text=True, cwd=ROOT)
    if result.returncode != 0:
        sys.stderr.write(result.stderr)
        raise SystemExit(f"{' '.join(command[:3])}: failed with exit status {result.returncode}")
    return result.stdout


def check_artifacts(component: Component, artifacts: list[Path]) -> int:
    expected = {
        NOTICES_NAME: (component.notices.read_bytes(), component.notices),
        LICENSE.name: (LICENSE.read_bytes(), LICENSE),
    }
    failed = 0
    for artifact in artifacts:
        if not artifact.is_file():
            print(f"{artifact}: no such file", file=sys.stderr)
            failed = 1
            continue
        members = files_named(artifact, set(expected))
        problems = [
            f"{'differs from' if members[name] else 'has no'} {source.relative_to(ROOT)}"
            for name, (contents, source) in expected.items()
            if contents not in members[name]
        ]
        for problem in problems:
            print(f"{artifact}: {problem}", file=sys.stderr)
        if problems:
            failed = 1
        else:
            print(f"{artifact}: has {NOTICES_NAME} and {LICENSE.name}")
    return failed


def files_named(artifact: Path, names: set[str]) -> dict[str, list[bytes]]:
    """The contents of the zip or tar archive's files with each base name."""
    found: dict[str, list[bytes]] = {name: [] for name in names}
    if zipfile.is_zipfile(artifact):
        with zipfile.ZipFile(artifact) as archive:
            for info in archive.infolist():
                name = PurePosixPath(info.filename).name
                if name in found and not info.is_dir():
                    found[name].append(archive.read(info))
        return found
    with tarfile.open(artifact) as archive:
        for member in archive.getmembers():
            name = PurePosixPath(member.name).name
            if name in found and member.isfile():
                file = archive.extractfile(member)
                assert file is not None, "a regular member has contents"
                found[name].append(file.read())
    return found


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
