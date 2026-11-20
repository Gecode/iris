---
title: Guides
description: Focused examples of Iris patterns, sections, records, instances, parameters, diagnostics and budgets, and a guide for Gecode users.
editUrl: false
prev: false
next: false
---

Each guide explains one part of a reader spec with an input and the CLI's
actual output. Each guide starts with a command that downloads its files into
an empty directory, where its commands run with `iris` on your `PATH`; see
[installing the CLI](/introduction/#install).

- [Patterns](/guides/patterns/): match headers, capture typed fields and refer
  to a value already read.
- [Sections](/guides/sections/): read keyword lines in different orders and
  require or allow headers and reject repeated ones.
- [Records and checks](/guides/records-and-checks/): store repeated fields as
  columns and check each record or a whole collection.
- [Several instances](/guides/instances/): list a catalog and select by ordinal
  or name, including files with rejected instances.
- [Parameters](/guides/parameters/): supply caller values, choose defaults and
  handle conversion failures.
- [Errors](/guides/errors/): read the location, caret and execution context,
  and find an error code's definition.
- [Performance](/guides/performance/): understand input progress and work budgets.
- [Coming from Gecode](/guides/gecode/): map Gecode's instance module to the
  iris C++ library, and solve an instance with MiniZinc through dzn.

For a walkthrough that builds up a reader spec, start with the [tutorial](/tutorial/).
For exact rules, use the [Specification](/specification/0.1/).
