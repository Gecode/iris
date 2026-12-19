#!/usr/bin/env python3
"""Write the seed corpora for the parse, format and read fuzz targets.

Seeds come from every case in conformance/cases/1.0 and the format library
in formats/.
The parse and format corpora hold each reader spec.
The read corpus holds each spec followed by a NUL byte and the case input,
the split that the read target expects. It leaves out specs that contain NUL.
As in libFuzzer, files are named by the SHA-1 of their contents. Rerunning
the script adds nothing twice and keeps entries that fuzzing added.

Run from anywhere with `python3 -I rust/fuzz/seed-corpus.py`.
"""

import hashlib
from collections.abc import Iterable
from pathlib import Path

FUZZ_DIR = Path(__file__).resolve().parent
REPOSITORY = FUZZ_DIR.parents[1]
CASE_ROOTS = [REPOSITORY / "conformance/cases/1.0", REPOSITORY / "formats"]
SPEC_NAMES = ["spec.iris", "spec.bin"]
INPUT_NAMES = ["input.txt", "input.bin"]


def main() -> None:
    spec_seeds: set[bytes] = set()
    read_seeds: set[bytes] = set()
    for manifest in sorted(m for root in CASE_ROOTS for m in root.rglob("case.toml")):
        case = manifest.parent
        spec = first_existing(case, SPEC_NAMES)
        if spec is None:
            continue
        spec_bytes = spec.read_bytes()
        spec_seeds.add(spec_bytes)
        if b"\0" in spec_bytes:
            continue
        input_file = first_existing(case, INPUT_NAMES)
        input_bytes = b"" if input_file is None else input_file.read_bytes()
        read_seeds.add(spec_bytes + b"\0" + input_bytes)
    for target, seeds in [
        ("parse", spec_seeds),
        ("format", spec_seeds),
        ("read", read_seeds),
    ]:
        added = write_corpus(FUZZ_DIR / "corpus" / target, seeds)
        print(f"{target}: {len(seeds)} seeds, {added} new")


def first_existing(directory: Path, names: list[str]) -> Path | None:
    for name in names:
        path = directory / name
        if path.is_file():
            return path
    return None


def write_corpus(directory: Path, seeds: Iterable[bytes]) -> int:
    directory.mkdir(parents=True, exist_ok=True)
    added = 0
    for seed in seeds:
        path = directory / hashlib.sha1(seed).hexdigest()
        if not path.exists():
            path.write_bytes(seed)
            added += 1
    return added


if __name__ == "__main__":
    main()
