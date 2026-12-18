# Development checks

The live Rust implementation reads Iris 1.0. Package versions are separate
from the language version. Native C++ and Java still read 0.1. The Python and
TypeScript bindings need their assigned record API and transport ports.

`rust.json` names every unfinished 1.0 case by its exact repository path.
Each entry gives a reason and the task that owns the missing behavior.
The Rust driver test executes every case and rejects stale entries,
unexpected passes and failures with no entry. All 113 cases of the opening
job shop, DIMACS CNF and PSPLIB, and QAPLIB and time windows steps must
pass without an entry. Transport
gaps are distinct from language mismatches. Crashes, timeouts, malformed
output and host failures fail the check. Runner failure kinds identify them without examining message text.
This development accounting is separate from conformance success and the
published result counts.

`rust-tests.json` records test families that require the old API or corpus,
their live replacements and the tasks that will port the remaining features.
The active target lists in the Cargo manifests make this transition explicit.
Compile-time builder misuse checks remain active. Their positive fixtures
check types without executing the unavailable builder.

The historical workflow checks out
`e32d9f308c9593116505843ef1f3cb432250cd56` into its own Git repository and
runs its exact saved Rust tests, including corpus discovery, builder and
view checks, formatting and archive integration. It preserves all 971
historical cases, including the 49 format cases. The live workflow runs the
current workspace and all 271 draft cases. The 269 extracted examples and
the two hand-written opening failures remain separate from the archive.

Jobs for components that still consume 0.1 keep their current sources and
tests. After checkout, the [Rust 0.1 action](../../.github/actions/rust-0.1/action.yml)
selects only the saved `rust/` directory in that job. Remove the action from
each job when the component switches to 1.0. This includes the site's
playground and the JetBrains format test.

Historical differential runs use the saved Rust driver with other 0.1
drivers. Live native differential coverage waits for another 1.0 driver.
Formats and the migration ledger belong to v1-056 and v1-057.
