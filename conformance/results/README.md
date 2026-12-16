# Conformance counts

One file per implementation holds the counts of its last run of every case in
`conformance/cases/0.1` and `formats`, as the runner writes them with
`--counts-json`. The site's [conformance page](https://iris.gecode.dev/using/conformance/)
shows them, one row per file.

| File | Driver | Kept current by |
|---|---|---|
| `rust.json` | `rust/target/debug/iris-driver` | [conformance.yml](../../.github/workflows/conformance.yml) |
| `gecode.json` | the [Gecode adapter](../adapters/gecode/README.md), `--driver-id gecode-6.5.0-599f977b7855` | [conformance.yml](../../.github/workflows/conformance.yml), on macOS |
| `python.json` | `python/tests/conformance_driver.py` through the wheel's `iris conformance` | [python.yml](../../.github/workflows/python.yml) |
| `typescript.json` | `typescript/test/conformance-driver.ts` | [typescript.yml](../../.github/workflows/typescript.yml) |
| `cpp.json` | `cpp/build/dev/iris-driver` | [cpp.yml](../../.github/workflows/cpp.yml), with GCC 14 |
| `java.json` | `java/iris-driver/build/install/iris-driver/bin/iris-driver` | [java.yml](../../.github/workflows/java.yml), on Ubuntu |

Each workflow runs both roots in one run with `--counts-json` on the
checked-in file and fails when `git diff` shows a change, so a file changes in
the commit that changes its counts. To write one, build the driver as its
component's row in [AGENTS.md](../../AGENTS.md) says and run, from `rust/`:

```sh
cargo run --locked -p gecode-iris-conformance -- run --driver '<command>' \
  --counts-json ../conformance/results/<implementation>.json \
  ../conformance/cases/0.1 ../formats
```

Add `--driver-id gecode-6.5.0-599f977b7855` for the Gecode adapter, and no
`--skip`. `npm run check:conformance` in `site/` fails when a file is missing
or malformed, or when the case tree no longer matches it: another number of
cases per operation or per area, another `case_digest`, or a different suite
version in the manifests. It runs no driver.

## The document

```json
{
  "schema": 1,
  "version": "0.1",
  "suite_version": "0.1.0",
  "driver_id": null,
  "roots": ["0.1", "formats"],
  "case_digest": "fnv1a64:7e2d549ea9af92b8",
  "total": { "passed": 933, "failed": 0, "exempted": 0, "skipped": 0 },
  "operations": {
    "parse": { "passed": 155, "failed": 0, "exempted": 0, "skipped": 0 },
    "read": { "...": 0 },
    "catalog": { "...": 0 },
    "dzn": { "...": 0 }
  },
  "areas": {
    "0.1/dzn": { "passed": 4, "failed": 0, "exempted": 0, "skipped": 0 },
    "formats/jobshop": { "...": 0 }
  }
}
```

- `schema` is the version of this shape, now 1. `version` is the language
  version of the run. `suite_version` is the suite release named by every
  selected manifest, as ADR 0020 requires for conformance claims. The runner
  refuses a selection of different suite versions before filtering or running
  a driver.
- `driver_id` is the `--driver-id` whose known failures applied, or `null`.
- `roots` are the directory names of the case roots, in the order given.
- Each tally partitions its cases: `passed` matched the primary expectation;
  `failed` counts failures and unexpected passes; `exempted` counts known
  failures and unrepresentable cases of the selected driver; `skipped` counts
  the cases that `--skip` left out.
- `total` tallies every selected case and `operations` tallies them by
  `parse`, `read`, `catalog` and `dzn`. `areas` tallies them by root name and
  the first directory below it, such as `0.1/dzn` or `formats/jobshop`; a case
  directly in a root counts under the root's name.
- A case's key is its root's name and its path below that root, with `/`
  between the parts, such as `formats/jobshop/cases/jsplib`. `case_digest` is
  `fnv1a64:` and the 16 lowercase hexadecimal digits of the 64-bit FNV-1a hash
  of one `KEY TAB OPERATION LF` line per selected case, in the byte order of
  the keys. It changes when a case is added, removed, renamed or given another
  operation.

The runner writes the document with two-space indentation and a final
newline, so a run on another machine writes the same bytes.
