# spec

This directory holds the Iris Language Specification, the normative document
for each language version. The [0.1 chapter index](0.1/README.md) lists the
chapters, the formal grammar, the error code registry, and the
[errata](0.1/errata.md).

The [Iris 1.0 design draft](1.0/README.md) describes the working design.
Its [examples](1.0/formats.md) guide authors moving from 0.1.

The Draft 2020-12 schemas for [data](schema/data.schema.json) and
[errors](schema/error.schema.json) check the canonical JSON encodings. Their
[semantic limits](0.1/03-data-model.md#39-schema-validation) are part of the
encoding contract. The [conformance-case schema](schema/case.schema.json)
checks a case's `case.toml`, `params.json` and parse-success expectation;
[conformance/README.md](../conformance/README.md#casetoml-keys) defines the
case format, and a test in `rust/iris-conformance` validates every case
against the three schemas.

[PLAN.md §6](../PLAN.md#6-the-iris-01-specification) describes this component.

## Errata

The Iris 0.1 Specification is frozen. Its [errata](0.1/errata.md) record
corrections and clarifications of the text; the chapters are not edited.

- **What may be an erratum.** A correction of a statement that is wrong
  about Iris 0.1 as the conformance suite and Gecode 6.5.0 at the pinned
  commit define it, or a clarification that states a requirement the text
  leaves implicit, ambiguous, or explained only through Gecode's source.
- **What may not.** A change to what Iris 0.1 accepts or rejects, to which
  error it reports and where, or to the data it produces. Such a change
  belongs to a later language version and its design records.
- **Proposing an entry.** Open a pull request that adds the entry to the end
  of `errata.md`. Name the section, the wording at fault, and the
  correction or clarification, and cite the conformance case under
  `conformance/cases/0.1` or `formats` that pins the behaviour. If no case
  pins it, say so, or add a case in the same pull request; the case must
  pass against the pinned Gecode adapter, except for the differences
  appendix C lists.
- **Numbering.** Entries are numbered E1, E2, … in the order they are
  accepted, and carry the date they were accepted. Numbers are never
  reused, and an accepted entry is changed only by a later entry.
