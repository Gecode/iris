# Iris glossary

Project terms follow [PLAN.md](PLAN.md). Language terms describe Iris 1.0,
the language of Gecode 7 that every package on `main` reads; their precise
semantics are defined in the Specification in `spec/1.0`. The
[historical table](#iris-01-language-terms-historical) keeps the meanings
that Iris 0.1, the language of Gecode 6.5.0, gave its terms, for reading
`spec/0.1`, the frozen 0.1 suite and the released 0.x packages.

## Project terms

| Term | Meaning | Avoid |
|---|---|---|
| Iris | The declarative language for reading text instance files and the standalone project around it. The name is written Iris in prose and `iris` in code, commands, package names, and the `.iris` file extension. | The name in all capitals. |
| reader spec; spec | A program in the Iris language, such as `dimacs-cnf.iris`, that describes how to read an instance format. This is the meaning of spec in Gecode's `Spec::parse` API and `-spec FILE` option. | Using spec for the language document. |
| Iris Language Specification; the Specification | The normative document for one language version, kept in `spec/`. | Shortening it to spec; lowercase specification when naming the document. |
| instance; input | The text file being read, or its text supplied directly to an implementation. A file described by `instances` contains several instances, selected by zero-based index or by key. | Confusing an input with a reader spec or the resulting data. |
| data | The result of reading one instance: a record whose fields hold scalars, records, arrays, matrices and variants, described by the reader spec's schema. | Using data for the input text. |
| implementation | A library that parses reader specs and reads inputs. Rust is the reference implementation, Python and TypeScript bind Rust, and C++ and Java are native implementations, with a Kotlin module for Java. | Treating the Python or TypeScript binding as an independent implementation. |
| host | The program that embeds an implementation, such as Gecode or a Python script. | Using host for the reader spec. |
| language version | A version of the language defined by the Specification: Iris 0.1 is the Gecode 6.5.0 language, apart from the deliberate differences in the Specification's appendix C, and Iris 1.0 is the language of Gecode 7, with no compatibility requirement with 0.1. | Treating a language version as a package release number. |
| package version | The release version of a particular library or tool, separate from the language versions it supports. Packages are 0.x while they implement Iris 0.1 and 1.x once they implement Iris 1.0; the 0.1.0 releases implement Iris 0.1. | Assuming language and package versions are interchangeable. |

## Language terms

| Term | Meaning | Avoid |
|---|---|---|
| reader | A part of a reader spec that consumes input and produces one value, such as `int`, `0..n`, `[n] R`, `line R`, a block, a `choice` or a named reader. A reader can consume nothing, for example when reading an empty array. | Calling an expression a reader; expressions never consume input. |
| expression | A calculation over bindings, such as `size(xs) > 0`. It cannot consume or probe input or change a value. | Expecting an expression to read input. |
| statement | An instruction in a block, executed at its position. A statement reads, binds, checks, or configures later reading. | Assuming every statement consumes input. |
| setting | A declaration before the executable statements that configures the format name or input handling, such as `format`, `comment`, `stop`, `separators` or `ignore blank lines`. Each occurs once. | Calling a setting a caller-supplied parameter. |
| binding | A name associated with an immutable value in a scope. Named reads, computed fields, `let`, parameters, iteration indices and expression binders all bind names. | Assuming a binding can be reassigned. |
| field | A binding that also occurs in the resulting record: a named read `x: R` or a computed field `x = e`. `let x = e` binds a local name that is not a field. | Variable or entry for a field. |
| record | A value with distinct, ordered fields. A block returns one, and the result of reading one instance is a record. | Assuming records are stored as separate columns of the result. |
| schema | The description of the possible result, known before reading: fields, optionality, scalar types, arrays, matrices and tagged alternatives. | Expecting it to record lengths or bounds. |
| named reader | A reader given a name by `type T = R`. Its body runs, and its bounds are evaluated, at each use; there are no forward references or recursion. | Treating it as a field or a value type. |
| value type | One of the scalar types `int`, `bigint`, `float`, `bool` and `string`. A `decimal places p` reader gives an `int` in units of 10^-p. | Confusing a value type with a reader. |
| array | A value with one element schema and any number of elements, read by `[n] R`, `[0..] R`, `[] R` or the `until` forms. Nested arrays can be ragged. | Assuming every array is rectangular, or that an array of arrays is a matrix. |
| matrix | A two-dimensional value of one scalar type, read by `matrix[r, c] T`, which keeps both dimensions even with no rows. Indexing it once selects a row. A `layout` field selects TSPLIB's triangular and column orders. | Treating it as an array of arrays. |
| optional; absent | A field or array element that can have no value. An absent value keeps its position, so projecting across it yields `absent` there; `present(x)` tests it. | Treating absence as zero or as an empty value. |
| choice; variant | A `choice` tests token or line patterns in source order and commits to the first match. Its value is a variant: a record with the tag of the chosen arm, written `"$tag"` in plain JSON. | Expecting a failed arm to fall back to the next. |
| arm | A pattern and body in a `choice` or in `sections`. A choice commits to its first matching arm; `sections` dispatches each line to an arm by its label. | Branch when naming an arm. |
| sections | A statement that reads labelled lines in any order until its terminator or the end of input. A plain arm occurs once, an `optional` one at most once and a `many` one any number of times; unknown lines fail unless `skip other` is present. | Assuming arms run in declaration order. |
| line pattern | Literal text with typed captures that matches one whole line, used by `line`, `choice` and `sections`. A choice can also match a single token against a pattern. Matching details are defined in the Specification. | Calling it a regular expression. |
| capture | A part of a pattern that reads a typed value and binds it, such as `{n:1..}`. | Expecting a capture to search for a later split. |
| path | Field names and zero-based indices that select a value, such as `jobs[1].steps[0].duration`. | Confusing a value path with a file path. |
| depth | The number of arrays on a field's path: 0 for a field outside any array, 1 for one inside one array, and so on. Typed handles and generated views carry it. | Using depth for an array's length. |
| projection | Selection of the same field from every record of an array, keeping every array level and absent position. | Expecting it to flatten nested arrays. |
| `flatten` | An operation on arrays that removes one layer according to the declared element type. It keeps present optional elements or concatenates arrays. | Using it where a projection is meant. |
| check | A statement `check e "message"` that requires a true boolean. Quantifiers such as `all(x in a: p)` range over arrays explicitly. Inside an instance, a false check rejects that instance and later checks in it are skipped. | Assuming a check sees an implicit record. |
| witness | A value that took part in a failed check, reported in the error's context with its path and input location. | Confusing it with the error's own path. |
| param; parameter | A token scalar supplied by the caller and declared by `param`, optionally with a default expression that is evaluated only when the argument is absent. Parameters add no fields. | Confusing a parameter with a setting or a library constant. |
| library | A namespace of immutable scalar constants that the host registers when it prepares a spec, such as `Gecode.max_int`, or that a portable `library` declaration gives. | Treating library constants as built-ins of the language. |
| instances | A statement whose body describes one instance per pass through a file with several. A read selects one by zero-based index or by typed key. | Counting instances from 1. |
| `read_all` | A host operation that returns all instances in file order after validating the whole file. If any instance fails a check, it reports the first rejection. | Expecting it to return the valid instances alone. |
| catalog | The operation that lists every instance of a file with its index, its key if present and its first failed check, after validating the whole file. | Assuming catalog can recover from input or structure errors. |
| resource stop | The end of an operation at a configured or implementation work, allocation or nesting maximum, or at cancellation. It gives no result and says nothing about whether the input is valid. The CLI and editors set limits by default; library callers opt in. | Treating a resource stop as a language error. |

## Iris 0.1 language terms (historical)

These are the meanings Iris 0.1 gave its terms. They apply to `spec/0.1`,
the frozen 0.1 suite and the released 0.x packages, not to Iris 1.0.

| Term | Meaning | Avoid |
|---|---|---|
| statement | An instruction in a reader spec, executed in order against the input. Statements read values, structure reading, define names, or check data. | Assuming every statement consumes input. |
| setting | A top-level declaration that configures the format name or input handling, such as `format`, `comment`, `stop`, `tokens`, `separators`, or `ignore trailing`. | Calling a setting a caller-supplied parameter. |
| value type | The scalar kind of a data entry: `int` for integers, `float` for floating point numbers, or `string` for strings. Its depth describes the array structure separately. | Confusing a value type with a type used to read input. |
| type | A description of how to read and validate input, such as `int`, `float`, `num`, `word`, `rest`, a range, an alphabet, or a named type. | Treating `string` as a built-in reading type. |
| depth | The number of array levels in an entry: 0 for a scalar, 1 for an array, 2 for an array of arrays, and so on. | Using depth for an array's length. |
| entry | A named item in the data, with a value type and a depth. Entries appear in the order their names were defined. | Variable for a data name. |
| path | A sequence of indices, counted from 0, that selects a row or a single value within an entry. An empty path refers to the whole entry. | Confusing an index path with a file path. |
| ragged array | An array whose rows can have different lengths. | Assuming every array is rectangular. |
| record | One iteration's collection of fields in a `repeat`, including lists of nested records. Its fields are stored column-wise as arrays; records themselves are not values in the data. | Row when referring to the repeat iteration rather than an array row. |
| record name | A name that denotes one record when a check ranges over a repeat, such as a field name defined in that repeat or an explicit name introduced by `each`. The contexts where it denotes a record or a whole array are defined in the Specification. | Assuming every record name is a separate data entry. |
| repeat | A statement that executes its body a given number of times, until a terminating token, or until the end of input. Names defined in its body become arrays with one element per repetition. | Treating repeated fields as separate entries for each iteration. |
| list | A statement that reads values until a sentinel or, with `until eol`, the end of the line. The sentinel is consumed but not stored. | Calling every array a list statement. |
| sentinel | A value that terminates a list and is consumed without being stored. | Confusing it with a repeat's optionally stored terminating token. |
| layout | The TSPLIB cell order used when reading a matrix, selected by `layout`, including full, triangular, row-wise, and column-wise forms. The exact cell orders are defined in the Specification. | Confusing input layout with data storage order. |
| offset | An amount added to each number read by a declaration, after checking its range. Triangular layouts mirror the offset values; omitted diagonal cells stay 0. | Treating an offset as part of the range check. |
| range | An integer reading type with expression bounds, such as inclusive `lo..hi` or upper-exclusive `lo..<hi`. The range checks numbers before an offset and does not check a list's sentinel. | Using range for an array's shape. |
| named type | A reading type given a name by `type name = ...`, available to later statements in the same block and its nested blocks. Its bounds are evaluated at its definition. | Treating it as a data entry. |
| alphabet | A reading type for a two-dimensional character array that maps symbols to integer values, with options for blanks, stripped characters, and a base. | Treating the result as an array of strings. |
| line pattern | Literal text with captures and current-value references, used by `line`, `find`, and sections arms to match the rest of a line. Matching details are defined in the Specification. | Calling it a regular expression. |
| capture | A part of a line pattern that reads a typed value, such as `{x:int}`; `{x}` reads a word. An unnamed capture checks the text without storing it. | Calling `{$x}` a capture; it matches a current value. |
| sections | A statement that handles lines in any order through matching arms, until a terminator, end of input, or a `last` arm. Unknown lines are errors unless `skip other` is present. | Assuming arms run in declaration order. |
| arm | A pattern and body within `sections`; the first matching arm handles a line. An arm normally matches exactly once, while `optional` allows no match and `last` ends the sections statement after that arm runs. | Branch when naming a sections arm. |
| check | A statement that evaluates a condition and reports a failure with its message and input location. Checks can range over records; the rules are defined in the Specification. | Assuming a check only sees the last record read. |
| param; parameter | A value supplied by the caller and introduced by a `param` statement, optionally with a default expression. | Confusing a parameter with a setting or a host constant. |
| instances | A statement whose body describes one instance per pass through a file containing several instances. The `instance` parameter selects one by number, counted from 1, or by its `name`; without it, the file contains a single instance. | Assuming reading returns all instances together. |
| catalog | The operation that lists a file's instances rather than retaining one instance's data. Gecode's `Spec::catalog` reports their count, names when all instances define them, and each instance's first failure from a check or a missing or repeated sections line. | Assuming catalog can recover from every reading error. |
| host constant | A predefined value associated with the host: in Iris 0.1, `gecode.int_max` and `gecode.int_min` are fixed at 2147483646 and -2147483646. General host-supplied constants are an Iris 1.0 topic. | Treating these as the limits of Iris's 64-bit integers. |
| work budget | A limit on values visited by expressions, including checks over records, or on repeat iterations and empty rows created without reading input. The accounting and limits are defined in the Specification. | Treating a work budget as a wall-clock timeout. |

## Tooling terms

The following terms describe the tooling and conformance contract in
[PLAN.md](PLAN.md#7-conformance-suite).

| Term | Meaning | Avoid |
|---|---|---|
| error code | A stable identifier for a kind of error, separate from its message wording, with codes defined in the Specification. The conformance suite compares the code and location, including the record path for check failures. | Confusing it with a CLI exit code or claiming Gecode already reports these codes. |
| canonical JSON | The common encoding of data and errors, defined in the Specification, that the CLI emits and the conformance suite compares. | Treating an implementation's arbitrary JSON output as canonical. |
| conformance case | A language-neutral test for a particular language version, with a reader spec, any input and parameters, and expected data or an error. Cases can test parsing alone or catalog results as well as reading. | Using case for a sections arm. |
| conformance driver | An implementation-specific command that accepts the suite's `parse`, `read`, `read_all`, `catalog` and `dzn` requests and returns canonical JSON, or dzn text for `dzn`. | Confusing the driver with the runner. |
| conformance runner | The shared tool that runs conformance cases against a driver and compares the results with their expectations. | Giving each implementation a different definition of conformance. |
| conformance suite | The versioned collection of cases that forms the contract between implementations, including Gecode. | Treating the suite as the normative language document. |
| spec builder; builder | A host-language API that constructs a reader spec in code (PLAN.md §8.15). It prints Iris text, which the implementation parses and checks as usual, and returns typed handles. | Treating its output as a different kind of spec, or as a syntax-tree API. |
| typed handle | A host value that names one field path with its value type, depth, and possible absence. Builders and generated views return handles, and data accessed through one has host types. | Calling it a variable; using it with data from another spec. |
| formatter | The tool, `iris fmt`, that gives a reader spec its one formatted form for a line width by changing only whitespace and line breaks. The line width comes from `.editorconfig`. | Expecting it to rewrite constructs; that is a lint fix or migration help. |
| lint | A named warning about a valid reader spec that is probably wrong, fragile, or hard to read, reported by the language server and by `iris lint` or `iris check`. The linter is built only if useful lints exist (PLAN.md §8.13). Lints are not normative and have names, not error codes. | Calling a lint an error, or giving it an error code. |
| directive comment | A comment starting with `# iris:` that instructs tooling, such as naming a sample file for live reading or allowing a lint. Implementations ignore it like any comment. | Treating a directive as language syntax. |
