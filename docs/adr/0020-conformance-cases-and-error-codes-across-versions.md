# 0020. Conformance cases and error codes across language versions

## Status

Accepted, 2026-11-29. Proposed on 2026-11-21 for the Iris 1.0 design
([PLAN.md §10](../../PLAN.md#10-toward-iris-10)). The maintainer accepted the
recommendation as written, together with
[ADR 0019](0019-reading-0-1-after-1-0.md).

ADR 0019 was accepted with the 1.x packages reading 1.0 only, but without a
required version declaration. So the 1.0 reader specs replace the 0.1 ones in
`formats/`, as section 1 states, and the parts of this recommendation that
depend on a required declaration do not apply. There are no
`version-declaration` cases, the grammar check does not check a declaration,
and the conversion of the ledger (section 3) adds none. If 1.0 gains an
optional declaration, its cases are ordinary cases.

## Context

[ADR 0005](0005-conformance-and-canonical-json.md) made the conformance suite
the contract between implementations, with Gecode 6.5.0 as the oracle while
the 0.1 Specification was written.
[ADR 0006](0006-stable-error-codes.md) made error codes, not messages, the
part of an error that conformance compares.
[ADR 0018](0018-no-compatibility-requirement-for-1-0.md) removed the
requirement that Iris 1.0 be compatible with Iris 0.1, for error codes too,
and so Gecode 6.5.0 is no oracle for 1.0.
[PLAN.md §7.1](../../PLAN.md#71-cases) leaves to this decision which 0.1
cases carry over into the 1.0 suite. Four questions follow: how a case names
the language version it applies to, how the 1.0 suite is built from the 0.1
suite and kept honest without Gecode, how error codes may change, and how
the suite is versioned and distributed.

### The suite today

The locations below are at commit 54bfbd9.

- The 0.1 suite has 922 cases in `conformance/cases/0.1`, and thirteen formats in
  `formats/` have 49 more in `formats/<format>/cases/`. The runner runs both
  trees together.
- A case's language version is the directory it is in. The
  [case format](../../conformance/README.md#casetoml-keys) has no version
  key: "case metadata has no version". The format cases have no version in
  their path at all.
- The runner refuses any version but 0.1
  (`rust/iris-conformance/src/lib.rs:176`, and
  `rust/iris-conformance/src/differential/mod.rs:344` for differential runs).
  It passes the selected version to every driver request and requires the
  `"iris"` member of each data document and parse-success object to equal
  it.
- The expectations themselves name 0.1. Every data document says
  `"iris":"0.1"`, and every annotation for the Gecode driver links to an
  entry of the 0.1 Specification's
  [appendix C](../../spec/0.1/appendix-c-differences.md).
- The cases come from three sources: tests ported from Gecode
  (`source = "gecode:…"`), examples extracted from the Specification
  (`spec:…`), and cases written by hand for the rules that appendix D pins
  (`hand-written:…`). CI runs every case against the Gecode adapter, and a
  disagreement with Gecode needs an appendix C entry before it can be
  exempted.
- [spec/schema/case.schema.json](../../spec/schema/case.schema.json) checks
  each case's `case.toml`, `params.json` and parse-success expectation, and
  the data and error schemas check the other JSON expectations. The test
  `rust/iris-conformance/tests/case_schema.rs` validates every case in
  `conformance/cases` and `formats` against them, and the conformance
  workflow runs it with the Rust workspace tests.
- The suite exists only as the repository tree. It has no version of its
  own and no archive, so running it needs a checkout.

### What keeps implementations honest besides Gecode

- Three independent implementations: Rust, C++ and Java are written
  separately. Python and TypeScript bind Rust and add no independent
  judgment.
- `iris-conformance differential` compares two drivers on generated and
  mutated cases and reduces each difference to a reproducer. The scheduled
  assurance workflow runs Rust against C++ for half an hour and Rust against
  Java for five minutes.
- The grammar check interprets the formal grammar independently of every
  implementation and classifies each case's reader spec as accepted or
  rejected.
- Every executable example in the Specification is extracted as a case, so
  the normative text and the suite cannot drift apart.

### Error codes today

The [0.1 registry](../../spec/0.1/errors.md) has 65 codes. Hosts match on
them through typed enumerations in Rust (`rust/iris-core/src/error.rs:9`,
`rust/iris-sema/src/diagnostic.rs:5`, neither `#[non_exhaustive]`), C++
(`cpp/include/iris/error.hpp:20`, an `enum class`) and Java
(`java/iris/src/main/java/dev/gecode/iris/ErrorCode.java:8`), and through a
string in Python (`python/python/gecode_iris/_error.py`) and TypeScript
(`typescript/src/errors.ts`). The registry has codes that cover several
faults, such as `E-EXPECTED-VALUE` for a malformed number, a range violation
and a missing value, and three codes with no known reproducer. The
[clean-slate critique](../1.0-critique.md#errors-and-codes) proposes a
redesign of the error document and the registry; that is the content of the
1.0 codes, and this record gives only the rules by which codes change.

## Recommendation

### 1. A case belongs to the suite of one language version

Each language version has its own case tree: `conformance/cases/0.1/` and
`conformance/cases/1.0/`. A case applies to exactly the language version of
its tree. No case lists several versions.

Each tree, and `formats/`, gets a manifest `suite.toml` at its root that
names the language version and the suite version (section 5). Once the
runner supports a second language version, it refuses a case root whose
manifest names a language other than the one selected, and a case under no
manifest. The 0.1-only check stays until then.

A format's reader spec is written in one language version, so its cases
belong to that version's suite. If [ADR 0019](0019-reading-0-1-after-1-0.md)
is accepted as recommended, the 1.0 reader specs replace the 0.1 ones in
`formats/`. The 0.1 formats and their cases are then copied into
`conformance/cases/0.1/formats/<format>/`, with each symlink replaced by its
file, so that the 0.1 suite keeps them unchanged.

A 1.0 reader spec also declares its version in its own text, if ADR 0019 is
accepted. The manifest is how the runner knows the version without parsing
Iris. The grammar check for 1.0, which does parse, checks that each 1.0 case
declares 1.0, with one exception: a case that tests the declaration itself.
Such a case has the tag `version-declaration`, and its primary expectation
is an `error.json` with the error that ADR 0019 defines for a reader spec
without the declaration, or for a declared version that the package does not
read. The check skips the declaration only when the tag and that outcome
come together, and it fails on either alone, so neither the tag nor the
error exempts an ordinary case. Every other negative case still declares
1.0, so that it fails for the reason it tests and not for a missing
declaration.

The reasons:

- **No coincidental sharing.** With no compatibility requirement, a case
  that passes under both versions agrees by coincidence of the current
  drafts. Nothing obliges the next draft to keep that agreement.
- **A frozen suite stays frozen.** If one case served both versions, an
  edit for 1.0 would change the 0.1 suite.
- **Few cases could be shared anyway.** Every data document names its
  language version, and the error document is likely to change in 1.0.

### 2. Differences between versions are recorded once

The 1.0 Specification lists its differences from 0.1 as information
([PLAN.md §10.2](../../PLAN.md#102-compatibility-between-01-and-10)). A 1.0
case derived from a 0.1 case links to that list instead of repeating it.
The 1.0 case format adds two keys:

| Key | Meaning |
|---|---|
| `carried_from` | The path of the source case below `conformance/cases/0.1`. |
| `change` | A link to the entry of the 1.0 Specification's list of differences that explains how the case differs from its source. Required when the case is rewritten (section 3); forbidden when it is converted. |

A check enforces the rule for `change`: a carried case whose files equal the
mechanical conversion of its source has no `change`, and one that differs
from it has one. The case schema gains both keys in its 1.0 version; the
current schema describes the 0.1 case format.

The known-failure annotations of the Gecode driver stay in the 0.1 suite,
because they are bound to appendix C. No 1.0 driver has a reference role.
A 1.0 annotation may exempt a case for an implementation still in progress,
with a reason, but the milestone M9 requires every implementation to pass
the whole 1.0 suite with no exemptions.

### 3. The 1.0 suite is built from a ledger of the 0.1 suite

`conformance/cases/1.0/from-0.1.toml` lists every 0.1 case, format cases
included, exactly once, with one of three dispositions:

- **converted**: the reader spec, with the 1.0 version declaration added if
  ADR 0019 requires one, is valid 1.0 with the same meaning, and the
  expected outcome follows from the 0.1 one by a mechanical conversion. The
  conversion is a script: it adds the declaration, sets the version member,
  shifts the locations that the added declaration moves, and maps an error
  code through the registry's table of 0.1 codes (section 4) when the 1.0
  error document can be derived from the 0.1 one. Review reads the diff, but
  no expected value is chosen by hand.
- **rewritten**: 1.0 keeps the behavior the case tests but spells or reports
  it differently, with new syntax, another code, or other locations. The 1.0
  case is written against the 1.0 Specification and has `carried_from` and
  `change`.
- **retired**: the case tests what 1.0 drops, such as an accident of Gecode
  6.5.0 that appendix C or D records, or a work-budget charge if the counters
  leave the language. The ledger gives the reason and links the decision.

The 0.1 cases in `spec-examples/` are generated from `spec/0.1` and are
retired as a group. The 1.0 Specification's own examples are extracted into
`conformance/cases/1.0/spec-examples/`, and that is where the behavior they
test returns.

A check fails when a 0.1 case is missing from the ledger or listed twice, or
when a converted or rewritten entry has no 1.0 case with that
`carried_from`, or the reverse. The triage is then complete and reviewable,
and the ledger is the corpus that `iris migrate` (ADR 0019) is tested on.

The 1.0 suite stays honest without Gecode by these rules:

1. **The Specification is the oracle.** Every expected outcome of a 1.0 case
   follows from the text of the 1.0 Specification, and the case's `source`
   or `section` names that text. An expectation may be drafted from an
   implementation's output, which saves typing long data, but a reviewer
   checks it against the Specification, not against the implementation.
2. **Examples are cases.** Every executable example of the 1.0
   Specification is extracted as a case, as for 0.1.
3. **Independent implementations agree.** A case can enter the suite when
   Rust passes it. The 1.0 suite is not frozen until Rust, C++ and Java pass
   every case with no exemptions. A disagreement is settled by the
   Specification's text, never by a majority of implementations. If the text
   does not settle it, the Specification is corrected first and the case
   follows.
4. **Differential runs feed the suite.** Rust is compared with C++ and with
   Java on generated and mutated cases, as for 0.1. Each reduced reproducer
   becomes a case once the Specification decides its outcome.
5. **The grammar check classifies every case** against the formal 1.0
   grammar, independently of every implementation, and checks the version
   declaration as section 1 states.
6. **Review is independent of the implementation.** A rewritten or new case
   is reviewed by someone other than the author of the implementation change
   it accompanies, by a person or a verifier agent, against the
   Specification.
7. **Coverage is mapped.** Every normative section of the 1.0 Specification
   and every registered error code has at least one case, and a map like
   [COVERAGE.md](../../conformance/COVERAGE.md) records it. The codes for a
   missing or unread version declaration are covered by the
   `version-declaration` cases of section 1.

### 4. Error codes change only by retiring and registering

These rules hold for the 1.0 registry and every later one. They do not
decide which codes 1.0 has; the triage of the
[error redesign](../1.0-ideas.md#restructure-errors-around-spans-paths-and-fault-classes)
does.

1. **A code names one kind of failure**, which its registry entry defines.
   Within a language version its meaning never changes.
2. **A code is registered with a case that produces it.** A guard with no
   known reproducer is an implementation's assertion and stays out of the
   registry.
3. **A spelling keeps its meaning across versions.** The 1.0 registry is
   designed on its merits. A 1.0 code reuses a 0.1 spelling only if it means
   the same. A 0.1 code whose meaning changes gets a new spelling in 1.0.
   The 1.0 registry has a table from each 0.1 code to its 1.0 codes, or to
   none, which the ledger's conversion and `iris migrate` use.
4. **Adding a code.** In a draft Specification, codes are added freely. Once
   a language version is frozen, its registry is closed: a code is added
   only by a later language version. An implementation never reports an
   unregistered code for a language error; a failure of the host is a driver
   failure, not a language error.
5. **Splitting, merging, narrowing or widening a code retires it.** The old
   code goes, and new codes with new spellings take its place. A code is
   never narrowed to one of the kinds it used to cover. Narrowing keeps the
   name while it changes the meaning: a host that matches the old code
   silently stops seeing part of what it handled, and typed enumerations
   keep compiling. Retiring removes the constant, so a Rust, C++ or Java
   host that matches it fails to compile, and a Python or TypeScript host
   can look the spelling up among the retired codes.
6. **A retired code is never reused.** The registry keeps a table of retired
   codes with the language version that retired each one and the codes that
   replaced it.

For the implementations, the rules mean:

- The 1.x error-code types are open to growth: Rust's enumerations are
  `#[non_exhaustive]`, and the Java and C++ documentation tells hosts to
  give a `switch` over codes a default branch. A later language version that
  only adds codes is then a minor package release.
- Retiring a code removes a constant, which is a major package release in
  Rust, C++ and Java. In Python and TypeScript, where codes are strings, it
  is listed as a breaking change.
- Each native implementation tests that its code type lists exactly the
  registry's codes, as the runner already checks that every expected code is
  registered.

### 5. The suite has its own version and archive

The suite is a component, with the tag `conformance-vVERSION`. VERSION is
`MAJOR.MINOR.PATCH`, where `MAJOR.MINOR` is the language version the suite
tests and PATCH counts the suite's releases for that language version. A
suite for a Specification that is still a draft is a pre-release, such as
`1.0.0-draft.3`.

- **What raises PATCH:** any change to the case tree of that language
  version that can change a run's result: a case added, corrected or
  removed, or an annotation changed. For a frozen language version a case
  changes only to agree with the Specification and its errata, for example a
  wrong expectation or a rule with no case. `MAJOR.MINOR` never changes.
- **Claims name a suite version.** An implementation states conformance as
  passing a suite version, such as 0.1.2. The counts in
  `conformance/results/` record the suite version they ran.
- **The archive** is `iris-conformance-VERSION.tar.gz` with its checksum
  file `iris-conformance-VERSION.tar.gz.sha256`. A script builds it from the
  tag's tree, as `scripts/cpp-dist.sh` builds the C++ archive, and the
  release workflow attaches both files to the GitHub release of the tag. It
  holds:

  | Path | Contents |
  |---|---|
  | `suite.toml` | The language version, the suite version, the source commit, and the case counts by operation. |
  | `cases/` | The version's case tree, with the format cases under `cases/formats/<format>/` and each symlink replaced by its file, since archive tools and Windows checkouts treat symlinks differently. |
  | `schema/` | The case, data and error schemas of that language version. |
  | `README.md` | The case format, the driver protocol, and how to run the cases with the released runner, `iris conformance --driver CMD cases`. |
  | `LICENSE`, `GECODE-LICENSE.md` | The MIT license, and Gecode's license for the ported tests. |

- **Runners check the manifest.** A runner refuses a suite whose
  `suite.toml` names a language version it does not support.

[conformance/README.md](../../conformance/README.md#suite-version-and-archive)
describes the version and the archive.
[RELEASING.md](../../RELEASING.md) gains the `conformance-v` row when the
first archive is built.

## Consequences

If the recommendation is accepted:

- The runner, the differential runner, the grammar check and the example
  extraction select by version through the manifests, and the 0.1-only
  checks go once a 1.0 tree exists. The 1.0 grammar check also checks each
  case's version declaration, with the `version-declaration` exception.
- The case schema gains `carried_from` and `change` in its 1.0 version. The
  ledger check, the conversion script, the archive script and its release
  workflow are new work.
- Converted and rewritten cases are copies, so the repository holds two
  trees of similar size. The 0.1 tree is frozen, so the copies cannot drift.
- Every one of the 971 0.1 cases gets a disposition. That review is the
  largest cost, and it is also the triage of what 1.0 keeps.
- The Gecode adapter stays a 0.1 driver.
- The error-code types of the 1.x packages are open to growth, as a planned
  part of the 1.0.0 releases, which break compatibility anyway.

## Alternatives considered

- **A version list on each case** in one shared tree, such as
  `versions = ["0.1", "1.0"]`. Rejected, because it ties the frozen suite to
  the draft, and because the expectations name their version.
- **One case with an expectation per version,** such as `expected.0.1.json`
  beside `expected.1.0.json`. Rejected, because the reader spec itself
  changes between versions, and expectations side by side invite copying one
  into the other.
- **Running the 0.1 suite against 1.0 implementations with exemptions.**
  Ruled out by ADR 0018.
- **Narrowing a code when it is split.** Rejected in section 4, because the
  change of meaning would be silent.
- **A suite version independent of the language version,** counting 1, 2,
  3. Rejected, because the version would not say which language the suite
  tests.
- **Expectations generated by the Rust reference implementation.** Rejected,
  because Rust would become the oracle while being written by the same
  project as the Specification, so a mistake in both would pass.

## Condition to revisit

A later language version, such as 1.1, that is compatible with 1.0. Within
a compatible line, a case can apply to "1.0 and later", and a version range
in the manifest or the case may then cost less than copies.

## Points for the maintainer

1. One case tree per language version, with a manifest, rather than a
   version list on each case.
2. The ledger with its three dispositions, and the retirement of the 0.1
   Specification examples as a group.
3. The rules for codes: a spelling keeps its meaning, and every change to
   what a code covers retires it.
4. Whether the 1.x error-code types are open to growth.
5. The suite version `MAJOR.MINOR.PATCH`, with `MAJOR.MINOR` the language
   version, and the tag `conformance-v`.
