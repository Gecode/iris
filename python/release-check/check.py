"""Check the installed package against an independent client of fresh views.

    python -I release-check/check.py

Run it with the interpreter of an environment that has ``gecode-iris``,
numpy and the ``lint`` dependency group (mypy, pyright and
typing-extensions); without any of them it fails rather than skipping. It
writes the views of ``specs/`` with the installed ``iris gen --lang python``
into a new temporary directory, copies ``client.py`` beside them,
type-checks both with mypy and pyright in strict mode, and runs the client.

The check is separate from the generator's output tests, ``python_views``
and the builder round trip: the client is written by hand, so a change of a
generated name, type or presence fails here until the client changes too.
"""

from __future__ import annotations

import importlib.util
import json
import shutil
import subprocess
import sys
import sysconfig
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
SPECS = HERE / "specs"
# The view module of each spec, and the libraries its preparation needs.
VIEWS = {
    "view_jobshop": ("jobshop.iris", ["gecode.iris-library"]),
    "view_qaplib": ("qaplib.iris", []),
    "view_wcnf": ("wcnf.iris", []),
}
REQUIRED = ["gecode_iris", "mypy", "pyright", "typing_extensions", "numpy"]


def script() -> str:
    """The installed ``iris`` console script of this environment."""
    path = shutil.which("iris", path=sysconfig.get_path("scripts"))
    if path is None:
        raise SystemExit("the iris console script of this environment is not installed")
    return path


def run(arguments: list[str], directory: Path) -> str:
    """Run ``arguments`` in ``directory``; fail with their output unless
    they succeed."""
    result = subprocess.run(arguments, cwd=directory, capture_output=True, text=True, check=False)
    if result.returncode != 0:
        raise SystemExit(
            f"{' '.join(arguments)} failed with status {result.returncode}:\n"
            f"{result.stdout}{result.stderr}"
        )
    return result.stdout


def main() -> None:
    missing = [name for name in REQUIRED if importlib.util.find_spec(name) is None]
    if missing:
        raise SystemExit(f"the release check needs {', '.join(missing)} in this environment")
    iris = script()
    with tempfile.TemporaryDirectory(prefix="iris-client-") as name:
        directory = Path(name)
        for module, (spec, libraries) in VIEWS.items():
            options = [option for library in libraries for option in ("--library", library)]
            view = run([iris, "gen", "--lang", "python", *options, spec], SPECS)
            (directory / f"{module}.py").write_text(view, encoding="utf-8")
        shutil.copyfile(HERE / "client.py", directory / "client.py")
        version = f"{sys.version_info.major}.{sys.version_info.minor}"
        config = {"typeCheckingMode": "strict", "pythonVersion": version}
        (directory / "pyrightconfig.json").write_text(json.dumps(config), encoding="utf-8")
        files = ["client.py", *(f"{module}.py" for module in VIEWS)]
        python = sys.executable
        print(run([python, "-m", "mypy", "--strict", "--no-incremental", *files], directory))
        print(run([python, "-m", "pyright", "--pythonpath", python, *files], directory))
        # Not isolated, so that the client's directory, with the views, is
        # the first entry of sys.path.
        print(run([python, "-E", "-s", "client.py", str(SPECS)], directory), end="")


if __name__ == "__main__":
    main()
