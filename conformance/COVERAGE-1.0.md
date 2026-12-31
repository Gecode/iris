# Coverage of the 1.0 Specification

This map links each rule of the normative chapters of the
[Iris 1.0 Language Specification](../spec/1.0/) to conformance cases that
exercise it. Each section below matches one heading of
[Values](../spec/1.0/values.md), [Reading](../spec/1.0/reading.md),
[Operations](../spec/1.0/operations.md), [Data](../spec/1.0/data.md) and
[Errors](../spec/1.0/errors.md). A row names one rule and some of the cases
that test it, not every one. It has 319 rule rows in 37 sections.

The kind of a case says where it comes from:

- **Example**: an executable example extracted from the Specification, in
  [`cases/1.0/spec-examples`](cases/1.0/spec-examples/), or a required case in
  a `read` directory;
- **Format**: a case of the [format library](../formats/);
- **Carried**: a case rewritten from the 0.1 suite, in
  [`cases/1.0/carried`](cases/1.0/carried/), as the
  [porting record](PORTING-1.0.md) describes;
- **New**: a case written for a rule that no other case covered, in
  [`cases/1.0/rules`](cases/1.0/rules/).

`cargo test --locked -p gecode-iris-conformance --test coverage` in `rust/`
checks that every heading of these chapters has a section with at least one
row, that every link names a discovered case, and that the code table lists
exactly the registered codes, each with cases that expect it. The 0.1 suite
keeps its own [coverage map](COVERAGE.md).

## [Values and expressions](../spec/1.0/values.md)

## [The semantic model](../spec/1.0/values.md#the-semantic-model)

| Rule | Cases | Kind |
|---|---|---|
| A block runs its statements in order and returns a record in source order | [README--opening-jobshop](cases/1.0/spec-examples/README--opening-jobshop), [data](cases/1.0/carried/smoke/data) | Example, Carried |
| A name is visible after its definition; no forward references | [order-left-before-right](cases/1.0/carried/pinned/order-left-before-right), [order-offset-before-range](cases/1.0/carried/pinned/order-offset-before-range) | Carried |
| A declaration cannot use itself; named readers do not recurse | [cases--recursive-reader](cases/1.0/spec-examples/cases--recursive-reader), [type-self-reference](cases/1.0/carried/pinned/type-self-reference) | Example, Carried |
| Duplicate names within a scope are rejected; readers and values share a scope | [errors--error-source-duplicate](cases/1.0/spec-examples/errors--error-source-duplicate), [types-13](cases/1.0/carried/types/types-13), [types-14](cases/1.0/carried/types/types-14) | Example, Carried |
| An inner scope can shadow an outer binding | [comprehensions-1](cases/1.0/carried/expressions/comprehensions-1), [select-empty-float](cases/1.0/carried/pinned/select-empty-float), [spec-record-lists-7](cases/1.0/carried/expressions/spec-record-lists-7) | Carried |
| A named reader evaluates its bounds and reads its own count at each use | [cases--named-path](cases/1.0/spec-examples/cases--named-path), [types-2](cases/1.0/carried/types/types-2), [types-4](cases/1.0/carried/types/types-4) | Example, Carried |
| A named line reader inside `line` is a nested line | [cases--nested-named-line](cases/1.0/spec-examples/cases--nested-named-line), [cases--named-line](cases/1.0/spec-examples/cases--named-line) | Example |
| Library namespaces share a scope with values, and one is not a value | [namespace-as-value](cases/1.0/rules/values/namespace-as-value) | New |
| A `let` binds a local without a field; `let x: R` is rejected | [values--complete-header](cases/1.0/spec-examples/values--complete-header), [cases--comparison-local-value](cases/1.0/spec-examples/cases--comparison-local-value), [let-reader](cases/1.0/rules/values/let-reader) | Example, New |
| Only a read can discard with `_`; reserved words are no names | [cases--reserved-discard](cases/1.0/spec-examples/cases--reserved-discard), [checks-7](cases/1.0/carried/reader-specs/checks-7), [comprehensions-4](cases/1.0/carried/expressions/comprehensions-4), [cases--reserved-field](cases/1.0/spec-examples/cases--reserved-field), [types-12](cases/1.0/carried/types/types-12), [param-discard-name](cases/1.0/rules/values/param-discard-name) | Example, Carried, New |
| A bare line pattern or line block adds its fields to the enclosing record | [reading--header-pattern](cases/1.0/spec-examples/reading--header-pattern), [reading--header-block](cases/1.0/spec-examples/reading--header-block), [cases--named-header-block](cases/1.0/spec-examples/cases--named-header-block) | Example |
| Empty arrays, strings and records are present values | [empty-arrays](cases/1.0/carried/smoke/empty-arrays), [cases--empty-computed-string](cases/1.0/spec-examples/cases--empty-computed-string), [sections-14](cases/1.0/carried/structure/sections-14) | Example, Carried |

## [Types and shapes](../spec/1.0/values.md#types-and-shapes)

| Rule | Cases | Kind |
|---|---|---|
| A matrix keeps its dimensions, even with zero rows | [cases--matrix-zero-rows](cases/1.0/spec-examples/cases--matrix-zero-rows), [cases--matrix-zero-columns](cases/1.0/spec-examples/cases--matrix-zero-columns), [empty-arrays](cases/1.0/carried/smoke/empty-arrays) | Example, Carried |
| Nested arrays can be ragged | [access-1](cases/1.0/carried/types/access-1), [cases--rows-empty](cases/1.0/spec-examples/cases--rows-empty), [robustness-23](cases/1.0/carried/types/robustness-23) | Example, Carried |
| A use that needs a value fails if it is absent | [errors--error-eval-absent](cases/1.0/spec-examples/errors--error-eval-absent), [cases--sparse-absent-demand](cases/1.0/spec-examples/cases--sparse-absent-demand), [cases--incomplete-instance-count](cases/1.0/spec-examples/cases--incomplete-instance-count) | Example |
| `present(x)` tests a path for a value | [cases--element-presence-required](cases/1.0/spec-examples/cases--element-presence-required), [records-10](cases/1.0/carried/expressions/records-10), [catalog](cases/1.0/carried/smoke/catalog) | Example, Carried |
| An unknown field is a source error; a field of a scalar is a type error at its name | [spec-record-lists-17](cases/1.0/carried/expressions/spec-record-lists-17), [spec-record-lists-20](cases/1.0/carried/expressions/spec-record-lists-20) | Carried |
| A field in only some arms of a variant is optional | [cases--wcnf-optional-weights](cases/1.0/spec-examples/cases--wcnf-optional-weights), [cases--unfiltered-optional-weight](cases/1.0/spec-examples/cases--unfiltered-optional-weight), [cases--nested-variant](cases/1.0/spec-examples/cases--nested-variant) | Example |
| Both arms of a conditional reader have equal schemas | [cases--conditional-schema](cases/1.0/spec-examples/cases--conditional-schema), [robustness-18](cases/1.0/carried/structure/robustness-18), [shapes-3](cases/1.0/carried/structure/shapes-3), [shapes-4](cases/1.0/carried/structure/shapes-4) | Example, Carried |

## [Projection and flattening](../spec/1.0/values.md#projection-and-flattening)

| Rule | Cases | Kind |
|---|---|---|
| A projection through arrays keeps every position and the original paths | [record-lists-9](cases/1.0/carried/expressions/record-lists-9), [check-named](cases/1.0/carried/smoke/check-named), [failure-locations-5](cases/1.0/carried/expressions/failure-locations-5) | Carried |
| `flatten` removes one layer by the declared element type | [cases--flatten-int](cases/1.0/spec-examples/cases--flatten-int), [cases--optional-rows](cases/1.0/spec-examples/cases--optional-rows), [cases--sparse-flatten](cases/1.0/spec-examples/cases--sparse-flatten) | Example |
| `flatten` keeps the original path and token of each value | [cases--flatten-original-token](cases/1.0/spec-examples/cases--flatten-original-token) | Example |

## [Numbers](../spec/1.0/values.md#numbers)

| Rule | Cases | Kind |
|---|---|---|
| `int` arithmetic is checked at each operator; division truncates and remainder follows the dividend | [cases--minimum-remainder](cases/1.0/spec-examples/cases--minimum-remainder), [errors--error-eval-overflow](cases/1.0/spec-examples/errors--error-eval-overflow), [errors--error-eval-division](cases/1.0/spec-examples/errors--error-eval-division), [integer-boundary-results](cases/1.0/carried/pinned/integer-boundary-results) | Example, Carried |
| Unary minus on 9223372036854775808 forms the minimum integer | [cases--minimum-literal](cases/1.0/spec-examples/cases--minimum-literal) | Example |
| `bigint` allows sign, comparison, addition, subtraction and sum only | [cases--bigint-plus](cases/1.0/spec-examples/cases--bigint-plus), [cases--bigint-sign-arithmetic](cases/1.0/spec-examples/cases--bigint-sign-arithmetic), [cases--bigint-product](cases/1.0/spec-examples/cases--bigint-product), [cases--bigint-count](cases/1.0/spec-examples/cases--bigint-count) | Example |
| A bigint literal ends in `n` in the reader spec, never in the input | [cases--bigint-suffix-input](cases/1.0/spec-examples/cases--bigint-suffix-input), [cases--bigint-zero](cases/1.0/spec-examples/cases--bigint-zero) | Example |
| Numbers lex exactly as the grammar's INT, FLOAT and BIG; a malformed spelling is a syntax error at the unexpected token | [float-without-fraction-digits](cases/1.0/rules/values/float-without-fraction-digits), [float-without-exponent-digits](cases/1.0/rules/values/float-without-exponent-digits), [number-before-keyword](cases/1.0/rules/values/number-before-keyword) | New |
| `float` is binary64: subnormals, signed zero and in-order sums | [float-below-normal](cases/1.0/carried/pinned/float-below-normal), [float-underflow-to-zero](cases/1.0/carried/pinned/float-underflow-to-zero), [cases--float-ordered-sum](cases/1.0/spec-examples/cases--float-ordered-sum), [cases--float-negative-zero-dzn](cases/1.0/spec-examples/cases--float-negative-zero-dzn) | Example, Carried |
| Float literals in the reader spec permit subnormals and underflow to signed zero | [float-subnormal-literal](cases/1.0/rules/values/float-subnormal-literal) | New |
| A nonfinite float result fails | [errors--error-eval-nonfinite](cases/1.0/spec-examples/errors--error-eval-nonfinite), [float-infinity-upper](cases/1.0/carried/pinned/float-infinity-upper) | Example, Carried |
| `floor`, `ceil` and `round` convert to int and fail outside its range | [cases--positive-round](cases/1.0/spec-examples/cases--positive-round), [cases--round-overflow](cases/1.0/spec-examples/cases--round-overflow) | Example |
| `decimal places p` reads exact decimal text as an int | [cases--decimal-rounding](cases/1.0/spec-examples/cases--decimal-rounding), [cases--decimal-precision](cases/1.0/spec-examples/cases--decimal-precision), [cases--decimal-overflow](cases/1.0/spec-examples/cases--decimal-overflow) | Example |
| A number of places outside 0 through 18 is an error of the reader, before the branches of a conditional are compared | [decimal-places-beyond-int](cases/1.0/rules/values/decimal-places-beyond-int) | New |
| Operands have the same type, with no promotion | [cases--mixed-bigint-add](cases/1.0/spec-examples/cases--mixed-bigint-add), [cases--mixed-bigint-bound](cases/1.0/spec-examples/cases--mixed-bigint-bound), [cases--mixed-range](cases/1.0/spec-examples/cases--mixed-range), [arithmetic-2](cases/1.0/carried/expressions/arithmetic-2) | Example, Carried |
| A numeric range is a reader; at least one bound, an expression as an endpoint | [ranges-1](cases/1.0/carried/types/ranges-1), [types-9](cases/1.0/carried/types/types-9), [types-8](cases/1.0/carried/types/types-8), [evidence--exercise-rows](cases/1.0/spec-examples/evidence--exercise-rows) | Example, Carried |
| `subtract k` checks the file value, then subtracts an int with overflow checking | [cases--packed-matrix](cases/1.0/spec-examples/cases--packed-matrix), [cases--sentinel-bounded](cases/1.0/spec-examples/cases--sentinel-bounded), [robustness-4](cases/1.0/carried/types/robustness-4), [types-16](cases/1.0/carried/types/types-16), [subtract-float-amount](cases/1.0/rules/values/subtract-float-amount) | Example, Carried, New |

## [Expressions and checks](../spec/1.0/values.md#expressions-and-checks)

| Rule | Cases | Kind |
|---|---|---|
| Precedence, left-to-right evaluation and short circuits | [expressions-1](cases/1.0/carried/expressions/expressions-1), [failure-locations-9](cases/1.0/carried/expressions/failure-locations-9) | Carried |
| A tag test ends with its tag and is no operand of an arithmetic operator | [tag-test-operand](cases/1.0/rules/values/tag-test-operand), [tag-test-operand-after-and](cases/1.0/rules/values/tag-test-operand-after-and) | New |
| A comparison takes a single operator; comparisons do not chain | [comparison-chain](cases/1.0/rules/values/comparison-chain) | New |
| Fields and indices follow only a path, which starts with a name | [index-after-parentheses](cases/1.0/rules/values/index-after-parentheses) | New |
| `true` and `false` are literals where an expression can start: neither can be called, indexed or bound | [literal-called](cases/1.0/rules/values/literal-called), [literal-subscript](cases/1.0/rules/values/literal-subscript), [literal-binder](cases/1.0/rules/values/literal-binder) | New |
| `!` and checks need a boolean, with no truthiness | [cases--nonboolean-check](cases/1.0/spec-examples/cases--nonboolean-check), [expressions-2](cases/1.0/carried/expressions/expressions-2) | Example, Carried |
| A subscript must be an in-bounds int | [errors--error-eval-index](cases/1.0/spec-examples/errors--error-eval-index), [expressions-3](cases/1.0/carried/expressions/expressions-3), [expressions-6](cases/1.0/carried/expressions/expressions-6), [expressions-7](cases/1.0/carried/expressions/expressions-7) | Example, Carried |
| `size`, `distinct`, `sum`, `min` and `max` on arrays and strings | [arithmetic-1](cases/1.0/carried/expressions/arithmetic-1), [expressions-13](cases/1.0/carried/expressions/expressions-13), [cases--empty-bigint-sum](cases/1.0/spec-examples/cases--empty-bigint-sum), [cases--float-ordered-sum](cases/1.0/spec-examples/cases--float-ordered-sum) | Example, Carried |
| An extremum of an empty array fails | [errors--error-eval-empty](cases/1.0/spec-examples/errors--error-eval-empty), [cases--unguarded-empty-min](cases/1.0/spec-examples/cases--unguarded-empty-min) | Example |
| `all`, `any` and `sum` with binders and `where` filters | [expressions-1](cases/1.0/carried/expressions/expressions-1), [check-comprehension](cases/1.0/carried/smoke/check-comprehension), [cases--filtered-presence-stays-optional](cases/1.0/spec-examples/cases--filtered-presence-stays-optional), [failure-locations-7](cases/1.0/carried/expressions/failure-locations-7) | Example, Carried |
| A binder is a name and never the discard name `_` | [binder-discard-name](cases/1.0/rules/values/binder-discard-name) | New |
| A built-in function with a wrong argument form is a type error; other names are unbound | [checks-2](cases/1.0/carried/expressions/checks-2), [comprehensions-5](cases/1.0/carried/expressions/comprehensions-5), [comprehensions-8](cases/1.0/carried/expressions/comprehensions-8), [checks-1](cases/1.0/carried/expressions/checks-1), [binder-on-max](cases/1.0/rules/values/binder-on-max) | Carried, New |
| All expressions are type checked before reading, even skipped ones | [cases--empty-string-sum](cases/1.0/spec-examples/cases--empty-string-sum), [expressions-9](cases/1.0/carried/expressions/expressions-9), [expressions-10](cases/1.0/carried/expressions/expressions-10), [cases--unbound-unselected-arm](cases/1.0/spec-examples/cases--unbound-unselected-arm) | Example, Carried |

## [What a successful check establishes](../spec/1.0/values.md#what-a-successful-check-establishes)

| Rule | Cases | Kind |
|---|---|---|
| An unconditional check makes a field required on success | [values--complete-header](cases/1.0/spec-examples/values--complete-header), [cases--unfiltered-presence-populated](cases/1.0/spec-examples/cases--unfiltered-presence-populated), [cases--unfiltered-presence-empty](cases/1.0/spec-examples/cases--unfiltered-presence-empty) | Example |
| A filtered check or a single index leaves a field optional | [cases--filtered-presence-stays-optional](cases/1.0/spec-examples/cases--filtered-presence-stays-optional), [cases--single-index-keeps-optional](cases/1.0/spec-examples/cases--single-index-keeps-optional) | Example |
| Facts of several checks count together for later conditions, as do facts known when sections close | [presence-later-condition](cases/1.0/rules/values/presence-later-condition), [presence-before-sections](cases/1.0/rules/values/presence-before-sections) | New |
| A value is present only if every value on its path is | [presence-of-whole-path](cases/1.0/rules/values/presence-of-whole-path) | New |
| A known true `required when` condition is a presence fact, which can decide the next one | [presence-of-required-arm](cases/1.0/rules/values/presence-of-required-arm), [presence-of-required-arm-in-sections](cases/1.0/rules/values/presence-of-required-arm-in-sections) | New |
| The facts of a bare line block hold after it, and those of an iteration end with it | [presence-line-block](cases/1.0/rules/values/presence-line-block), [presence-element](cases/1.0/rules/values/presence-element) | New |
| A check in a named reader makes a field required at each use of that reader, and in no other reader | [presence-named-reader](cases/1.0/rules/values/presence-named-reader), [presence-unused-reader](cases/1.0/rules/values/presence-unused-reader) | New |
| A failed fact check reports its first failure | [cases--incomplete-header-check](cases/1.0/spec-examples/cases--incomplete-header-check) | Example |
| A completed comparison of the size of an array establishes the presence of the array on both outcomes | [size-comparison-presence](cases/1.0/rules/values/size-comparison-presence), [size-comparison-false-presence](cases/1.0/rules/values/size-comparison-false-presence) | New |
| The facts of a check end with its record, whose type keeps what they tell of its own fields | [nested-check-facts-end](cases/1.0/rules/values/nested-check-facts-end), [nested-check-own-field](cases/1.0/rules/values/nested-check-own-field) | New |
| Inside an instance, facts hold only for later checks, not for reads after a rejection | [cases--unguarded-local-after-rejection](cases/1.0/spec-examples/cases--unguarded-local-after-rejection), [cases--first-rejection-guard](cases/1.0/spec-examples/cases--first-rejection-guard), [cases--guarded-instance](cases/1.0/spec-examples/cases--guarded-instance), [presence-instance](cases/1.0/rules/values/presence-instance), [presence-instance-rejected](cases/1.0/rules/values/presence-instance-rejected) | Example, New |
| In an instance, a computed field that names a value present in every accepted instance is required in the result | [instance-checked-member](cases/1.0/rules/values/instance-checked-member), [instance-checked-alias](cases/1.0/rules/values/instance-checked-alias) | New |
| It has its type without the check while the instance is read: absent after a rejection, and a type error if the arms disagree | [instance-rejected-member](cases/1.0/rules/values/instance-rejected-member), [instance-rejected-count](cases/1.0/rules/values/instance-rejected-count), [instance-member-types](cases/1.0/rules/values/instance-member-types) | New |
| A computed field whose expression is a path has the type that the facts at the end of its record give, before or after the check | [alias-narrowed-by-later-check](cases/1.0/rules/values/alias-narrowed-by-later-check), [alias-narrowed-by-earlier-check](cases/1.0/rules/values/alias-narrowed-by-earlier-check), [alias-names-checked-value](cases/1.0/rules/values/alias-names-checked-value), [alias-chain-narrowed](cases/1.0/rules/values/alias-chain-narrowed), [projection-narrowed](cases/1.0/rules/values/projection-narrowed) | New |
| An index into an optional array gives a computed field a required type | [alias-index-optional-array](cases/1.0/rules/values/alias-index-optional-array) | New |
| A computed field of an arm that the checks exclude keeps its optional type | [alias-field-of-other-arm](cases/1.0/rules/values/alias-field-of-other-arm) | New |
| Of a value inside arms with different guarantees only the declared type holds | [nested-check-different-arms](cases/1.0/rules/values/nested-check-different-arms) | New |
| A field that a bare line block adds keeps the value or test that it names | [line-block-named-test](cases/1.0/rules/values/line-block-named-test), [line-block-alias-other-record](cases/1.0/rules/values/line-block-alias-other-record) | New |

### [Facts about one element](../spec/1.0/values.md#facts-about-one-element)

| Rule | Cases | Kind |
|---|---|---|
| A fact on a path with a literal index decides later conditions on that path alone and leaves the element type unchanged | [values--first-row-present](cases/1.0/spec-examples/values--first-row-present), [index-later-condition](cases/1.0/rules/values/index-later-condition), [index-instance](cases/1.0/rules/values/index-instance) | Example, New |
| The tag of an element gives its fields their type, and says nothing of another element | [index-tag](cases/1.0/rules/values/index-tag), [index-tag-other-element](cases/1.0/rules/values/index-tag-other-element) | New |
| Minus signs, parentheses and library constants make a literal index; a name or a computed index does not | [index-literal-forms](cases/1.0/rules/values/index-literal-forms), [index-library-constant](cases/1.0/rules/values/index-library-constant) | New |
| A computed field that names the element or a value inside it shows the fact, before or after the check | [index-computed-field](cases/1.0/rules/values/index-computed-field) | New |
| An array is present if one of its elements is | [index-of-optional-array](cases/1.0/rules/values/index-of-optional-array) | New |
| A fact about every element holds for the element that a literal index selects | [every-element-literal-index](cases/1.0/rules/values/every-element-literal-index) | New |
| A literal index after a projection selects from the first array that it goes through | [index-after-projection](cases/1.0/rules/values/index-after-projection), [check-after-projection-index](cases/1.0/rules/values/check-after-projection-index), [index-after-two-projections](cases/1.0/rules/values/index-after-two-projections) | New |

### [Integer bounds](../spec/1.0/values.md#integer-bounds)

| Rule | Cases | Kind |
|---|---|---|
| A comparison with a literal bounds its value and decides later conditions | [values--bound-requires-arm](cases/1.0/spec-examples/values--bound-requires-arm), [bound-bigint](cases/1.0/rules/values/bound-bigint) | Example, New |
| The literal can stand on either side, with minus signs or as a library constant | [bound-literal-left](cases/1.0/rules/values/bound-literal-left), [bound-int-limits](cases/1.0/rules/values/bound-int-limits), [bound-int-least](cases/1.0/rules/values/bound-int-least) | New |
| The complement of a bound bounds the other side | [bound-complement](cases/1.0/rules/values/bound-complement) | New |
| Along a path the tightest bounds hold, and equality with a literal bounds both sides | [bound-tightest](cases/1.0/rules/values/bound-tightest), [bound-both-sides](cases/1.0/rules/values/bound-both-sides) | New |
| Where paths meet the weaker of two bounds on one side holds | [bound-where-paths-meet](cases/1.0/rules/values/bound-where-paths-meet) | New |
| A bound that does not decide a comparison leaves its field optional | [bound-too-weak](cases/1.0/rules/values/bound-too-weak) | New |
| `size` of a direct path has bounds, which a name for the size does not give | [bound-size](cases/1.0/rules/values/bound-size) | New |
| Bounds follow named tests, names of paths and members of a known arm | [bound-named-test](cases/1.0/rules/values/bound-named-test), [bound-choice-member](cases/1.0/rules/values/bound-choice-member) | New |
| The range of a reader and another value give no bound | [bound-reader-range](cases/1.0/rules/values/bound-reader-range) | New |
| An inequality moves no bound | [bound-inequality](cases/1.0/rules/values/bound-inequality) | New |
| Inside an instance or an element, a bound holds for later conditions of its record | [bound-instance](cases/1.0/rules/values/bound-instance), [bound-instance-element](cases/1.0/rules/values/bound-instance-element) | New |

### [Contradictory facts](../spec/1.0/values.md#contradictory-facts)

| Rule | Cases | Kind |
|---|---|---|
| Of two bounds that no integer satisfies the first one decides, on either side | [contradictory-bounds](cases/1.0/rules/values/contradictory-bounds) | New |
| Of two equalities with different literals the first one decides | [contradictory-literals](cases/1.0/rules/values/contradictory-literals) | New |
| Equality after an inequality with its literal stays false, but bounds the value | [contradictory-literals](cases/1.0/rules/values/contradictory-literals) | New |
| Of two tags the first one stays in the schema and decides | [contradictory-tags](cases/1.0/rules/values/contradictory-tags) | New |
| The tag that a check in an inner record leaves stays in the schema after a check outside it | [contradictory-tags-nested](cases/1.0/rules/values/contradictory-tags-nested) | New |
| A path below an arm that an inner check excludes has the type that the arm declares | [path-below-excluded-arm](cases/1.0/rules/values/path-below-excluded-arm) | New |
| The tag that a check in an inner record tells of an outer value ends with the record | [nested-check-outer-tag](cases/1.0/rules/values/nested-check-outer-tag) | New |
| A guard adds nothing that an earlier check of the instance contradicts | [contradictory-instance](cases/1.0/rules/values/contradictory-instance) | New |

## [Reading input](../spec/1.0/reading.md)

## [Source](../spec/1.0/reading.md#source)

| Rule | Cases | Kind |
|---|---|---|
| Source is UTF-8 without NUL; names are ASCII identifiers | [errors--error-source-utf8](cases/1.0/spec-examples/errors--error-source-utf8), [errors--error-source-character](cases/1.0/spec-examples/errors--error-source-character), [named-range-nul](cases/1.0/carried/pinned/named-range-nul), [source-nul-comment](cases/1.0/rules/reading/source-nul-comment) | Example, Carried, New |
| Only LF, CRLF, space and tab are blank; a lone CR or a form feed is a forbidden character | [source-lone-cr](cases/1.0/rules/reading/source-lone-cr), [source-form-feed](cases/1.0/rules/reading/source-form-feed) | New |
| A forbidden character is forbidden in strings too | [string-vertical-tab](cases/1.0/rules/reading/string-vertical-tab), [string-lone-cr](cases/1.0/rules/reading/string-lone-cr) | New |
| A comment holds no vertical tab or form feed | [comment-vertical-tab](cases/1.0/rules/reading/comment-vertical-tab), [comment-form-feed](cases/1.0/rules/reading/comment-form-feed) | New |
| Contextual words are ordinary names outside their productions | [types-5](cases/1.0/carried/reader-specs/types-5), [types-7](cases/1.0/carried/reader-specs/types-7) | Carried |
| A reserved word before `:` or `=` at the start of a statement is a name error | [reserved-name-declared](cases/1.0/rules/reading/reserved-name-declared), [reserved-name-computed](cases/1.0/rules/reading/reserved-name-computed) | New |
| Strings decode `\n`, `\r`, `\t`, `\"`, `\\` and one-scalar `\u{...}` escapes | [strings-1](cases/1.0/carried/reader-specs/strings-1), [cases--unicode-scalar-escape](cases/1.0/spec-examples/cases--unicode-scalar-escape), [cases--surrogate-string-escape](cases/1.0/spec-examples/cases--surrogate-string-escape), [strings-2](cases/1.0/carried/reader-specs/strings-2), [strings-3](cases/1.0/carried/reader-specs/strings-3) | Example, Carried |
| A string holds no raw control character; a malformed escape spans through the character that ends it | [string-raw-tab](cases/1.0/rules/reading/string-raw-tab), [string-escape-character](cases/1.0/rules/reading/string-escape-character) | New |
| An escape that `\u{` opens and no brace closes ends with the character that ends it | [string-unclosed-escape](cases/1.0/rules/reading/string-unclosed-escape) | New |
| Statements are separated by a newline or comma; comments run to the line end | [reading--header-block](cases/1.0/spec-examples/reading--header-block), [errors-4](cases/1.0/carried/reader-specs/errors-4), [strings-4](cases/1.0/carried/reader-specs/strings-4) | Example, Carried |
| A break can stand after `{`, a comma, a binary operator, the `:` or `=` of a declaration and the `\|` between labels, inside brackets, and before a check's message or the body of an `after` arm | [breaks-permitted](cases/1.0/rules/reading/breaks-permitted) | New |
| A break anywhere else is a syntax error or ends the statement | [break-before-operator](cases/1.0/rules/reading/break-before-operator), [break-after-keyword](cases/1.0/rules/reading/break-after-keyword), [break-after-count](cases/1.0/rules/reading/break-after-count), [break-before-comma](cases/1.0/rules/reading/break-before-comma), [break-before-brace](cases/1.0/rules/reading/break-before-brace), [break-after-bound-operator](cases/1.0/rules/reading/break-after-bound-operator), [break-after-range-operator](cases/1.0/rules/reading/break-after-range-operator) | New |
| Settings come before the first statement, `format` first, each at most once | [cases--settings-prefix](cases/1.0/spec-examples/cases--settings-prefix), [cases--late-setting](cases/1.0/spec-examples/cases--late-setting), [cases--repeated-setting](cases/1.0/spec-examples/cases--repeated-setting), [robustness-2](cases/1.0/carried/reader-specs/robustness-2) | Example, Carried |
| A statement after `instances` is a context error at `instances`, also with a misplaced `format` between them | [instances-12](cases/1.0/carried/reader-specs/instances-12), [instances-before-format](cases/1.0/rules/reading/instances-before-format) | Carried, New |
| The name of `format` is a string | [format-bare-name](cases/1.0/rules/reading/format-bare-name) | New |
| A setting, parameter or `instances` inside a block is a context error at its keyword | [settings-1](cases/1.0/carried/reader-specs/settings-1), [settings-4](cases/1.0/carried/reader-specs/settings-4), [instances-13](cases/1.0/carried/reader-specs/instances-13), [param-in-block](cases/1.0/rules/reading/param-in-block), [format-in-block](cases/1.0/rules/reading/format-in-block) | Carried, New |
| `optional`, `many` and `required` at the start of an arm are modifiers, never its name | [section-arm-named-optional](cases/1.0/rules/reading/section-arm-named-optional), [section-arm-named-required](cases/1.0/rules/reading/section-arm-named-required), [section-arm-many-optional](cases/1.0/rules/reading/section-arm-many-optional) | New |
| An option word or `else` ends a range that can stay open | [range-open-option-word](cases/1.0/rules/reading/range-open-option-word), [range-open-else](cases/1.0/rules/reading/range-open-else) | New |
| Where a bound must follow, any word starts it; a reserved word in a bound is a name error | [range-exclusive-option-word](cases/1.0/rules/reading/range-exclusive-option-word), [range-unbound-option-word](cases/1.0/rules/reading/range-unbound-option-word), [range-bound-reserved](cases/1.0/rules/reading/range-bound-reserved) | New |

## [Cursor](../spec/1.0/reading.md#cursor)

| Rule | Cases | Kind |
|---|---|---|
| Input is UTF-8 with LF or CRLF; one BOM is removed; a lone CR is data | [cases--original-bom-crlf](cases/1.0/spec-examples/cases--original-bom-crlf), [errors--error-input-utf8](cases/1.0/spec-examples/errors--error-input-utf8), [prefix-lone-cr](cases/1.0/carried/pinned/prefix-lone-cr), [separator-cr](cases/1.0/carried/pinned/separator-cr) | Example, Carried |
| A successful read consumes the file and fails on the first extra token | [errors--error-trailing-input](cases/1.0/spec-examples/errors--error-trailing-input), [lexical-2](cases/1.0/carried/input/lexical-2), [cases--sentinel-trailing](cases/1.0/spec-examples/cases--sentinel-trailing) | Example, Carried |
| Comment and stop lines are literal prefixes after horizontal padding | [lexical-1](cases/1.0/carried/input/lexical-1), [prefix-digit](cases/1.0/carried/pinned/prefix-digit), [prefix-indent-ff](cases/1.0/carried/pinned/prefix-indent-ff), [stop-eof-position](cases/1.0/carried/pinned/stop-eof-position) | Carried |
| An empty prefix is an invalid pattern; a repeated or overlapping prefix is a duplicate | [prefix-empty](cases/1.0/carried/pinned/prefix-empty), [stop-empty](cases/1.0/rules/reading/stop-empty), [prefix-repeated](cases/1.0/rules/reading/prefix-repeated), [prefix-overlap](cases/1.0/rules/reading/prefix-overlap) | Carried, New |
| Tokens are runs between space, tab, breaks and extra separators | [separator-space](cases/1.0/carried/pinned/separator-space), [separator-tab](cases/1.0/carried/pinned/separator-tab), [separator-ff](cases/1.0/carried/pinned/separator-ff), [rest-added-separator](cases/1.0/carried/pinned/rest-added-separator) | Carried |
| A switch to line mode finishes only the partly used line | [cases--token-to-line](cases/1.0/spec-examples/cases--token-to-line), [cases--token-rows](cases/1.0/spec-examples/cases--token-rows), [data](cases/1.0/carried/smoke/data) | Example, Carried |
| `line R` requires the line to be exhausted | [cases--extra-counted-row](cases/1.0/spec-examples/cases--extra-counted-row), [errors--error-input-extra](cases/1.0/spec-examples/errors--error-input-extra) | Example |
| `raw`, `chars` and `rest` need a bounded line | [cases--raw-ignore-blanks](cases/1.0/spec-examples/cases--raw-ignore-blanks), [reading--unicode-picture](cases/1.0/spec-examples/reading--unicode-picture), [alphabets-7](cases/1.0/carried/types/alphabets-7), [rest-added-separator](cases/1.0/carried/pinned/rest-added-separator) | Example, Carried |
| `skip blank lines` and `ignore blank lines` | [cases--skip-blanks](cases/1.0/spec-examples/cases--skip-blanks), [cases--ignore-empty-row](cases/1.0/spec-examples/cases--ignore-empty-row), [cases--ignore-delimiter-blank](cases/1.0/spec-examples/cases--ignore-delimiter-blank), [cases--ignore-delimiter-blank-or-eof](cases/1.0/spec-examples/cases--ignore-delimiter-blank-or-eof) | Example |

## [Scalar readers](../spec/1.0/reading.md#scalar-readers)

| Rule | Cases | Kind |
|---|---|---|
| `word` and `one of` with an optional index mapping | [cases--vocabulary-text](cases/1.0/spec-examples/cases--vocabulary-text), [cases--vocabulary-index](cases/1.0/spec-examples/cases--vocabulary-index) | Example |
| `chars` with a vocabulary checks each scalar and can map it to an index | [cases--colour-text](cases/1.0/spec-examples/cases--colour-text), [reading--colour-indices](cases/1.0/spec-examples/reading--colour-indices), [robustness-20](cases/1.0/carried/types/robustness-20) | Example, Carried |
| A vocabulary needs distinct symbols and a representable last index | [arithmetic-6](cases/1.0/carried/types/arithmetic-6), [alphabets-10](cases/1.0/carried/structure/alphabets-10) | Carried |
| Integer tokens: optional sign, ASCII digits, base ten | [robustness-10](cases/1.0/carried/input/robustness-10), [robustness-15](cases/1.0/carried/input/robustness-15), [integer-fraction](cases/1.0/carried/pinned/integer-fraction), [robustness-8](cases/1.0/carried/input/robustness-8) | Carried |
| Float and decimal tokens: a point with digits and an optional exponent | [robustness-5](cases/1.0/carried/input/robustness-5), [float-exponent-no-digits](cases/1.0/carried/pinned/float-exponent-no-digits), [float-point](cases/1.0/carried/pinned/float-point) | Carried |
| A named scalar reader has the conversion and bounds of its definition | [types-3](cases/1.0/carried/types/types-3), [types-1](cases/1.0/carried/types/types-1) | Carried |

## [Patterns](../spec/1.0/reading.md#patterns)

| Rule | Cases | Kind |
|---|---|---|
| A line pattern matches one whole line and adds its captures as fields | [reading--header-pattern](cases/1.0/spec-examples/reading--header-pattern), [cases--named-header-pattern](cases/1.0/spec-examples/cases--named-header-pattern), [labels-1](cases/1.0/carried/structure/labels-1) | Example, Carried |
| A capture takes a token reader, range, `rest` or a named scalar reader | [cases--choice-is-not-capture](cases/1.0/spec-examples/cases--choice-is-not-capture), [alphabets-10](cases/1.0/carried/structure/alphabets-10), [errors-6](cases/1.0/carried/types/errors-6) | Example, Carried |
| A capture can have a `layouts` type, whose table a `layout` then selects | [layout-capture](cases/1.0/rules/reading/layout-capture), [layout-capture-choice](cases/1.0/rules/reading/layout-capture-choice) | New |
| Malformed capture syntax selects the whole quoted string | [checks-3](cases/1.0/carried/structure/checks-3), [types-19](cases/1.0/carried/structure/types-19), [types-20](cases/1.0/carried/structure/types-20), [types-18](cases/1.0/carried/types/types-18) | Carried |
| Capture syntax is read from the decoded pattern; other errors keep their code | [capture-vocabulary](cases/1.0/rules/reading/capture-vocabulary), [capture-vocabulary-duplicate](cases/1.0/rules/reading/capture-vocabulary-duplicate), [capture-number](cases/1.0/rules/reading/capture-number) | New |
| A line break written as an escape may follow a binary operator in a capture, but not its reader | [capture-break-operator](cases/1.0/rules/reading/capture-break-operator), [capture-break-end](cases/1.0/rules/reading/capture-break-end) | New |
| The first closing brace ends a capture, even inside a string of its reader | [capture-vocabulary-brace](cases/1.0/rules/reading/capture-vocabulary-brace) | New |
| `{{` and `}}` are literal braces | [literal-braces](cases/1.0/rules/reading/literal-braces) | New |
| Pattern blanks match runs of blanks, or none beside a colon | [patterns-1](cases/1.0/carried/structure/patterns-1), [pattern-blank-tab](cases/1.0/carried/pinned/pattern-blank-tab), [patterns-2](cases/1.0/carried/structure/patterns-2) | Carried |
| Blanks can stand beside a colon only where the pattern has them | [pattern-colon-with-blanks](cases/1.0/rules/reading/pattern-colon-with-blanks), [pattern-colon-without-blanks](cases/1.0/rules/reading/pattern-colon-without-blanks) | New |
| Blanks before an empty final `rest` match zero blanks | [pattern-rest-empty](cases/1.0/rules/reading/pattern-rest-empty), [pattern-rest-no-blank](cases/1.0/rules/reading/pattern-rest-no-blank) | New |
| A token capture before literal text ends at its first scalar | [robustness-6](cases/1.0/carried/structure/robustness-6), [patterns-1](cases/1.0/carried/structure/patterns-1) | Carried |
| A token capture before padding and a literal colon ends at its first colon | [capture-padded-colon](cases/1.0/rules/reading/capture-padded-colon), [capture-padded-colon-convert](cases/1.0/rules/reading/capture-padded-colon-convert) | New |
| `line of "*"` requires copies of one scalar | [alphabets-2](cases/1.0/carried/types/alphabets-2), [psplib/four-jobs](../formats/psplib/cases/four-jobs) | Format, Carried |
| The word of another built-in reader makes a pattern invalid; any other reserved word in a capture is a name error at the word | [capture-raw](cases/1.0/rules/reading/capture-raw), [capture-reserved-word](cases/1.0/rules/reading/capture-reserved-word), [capture-reserved-setting](cases/1.0/rules/reading/capture-reserved-setting) | New |

## [Repetition](../spec/1.0/reading.md#repetition)

| Rule | Cases | Kind |
|---|---|---|
| A count is an expression or a range read from input | [cases--intro-free](cases/1.0/spec-examples/cases--intro-free), [cases--intro-wire](cases/1.0/spec-examples/cases--intro-wire), [cases--counts-empty](cases/1.0/spec-examples/cases--counts-empty), [cases--named-count-is-not-value](cases/1.0/spec-examples/cases--named-count-is-not-value) | Example |
| A negative or malformed count fails before the elements | [cases--counts-negative](cases/1.0/spec-examples/cases--counts-negative), [cases--counts-short](cases/1.0/spec-examples/cases--counts-short), [errors--error-eval-count](cases/1.0/spec-examples/errors--error-eval-count), [count-overflow](cases/1.0/rules/reading/count-overflow), [negative-read-count](cases/1.0/rules/reading/negative-read-count) | Example, New |
| A range in brackets introduces no name | [cases--count-does-not-bind](cases/1.0/spec-examples/cases--count-does-not-bind) | Example |
| `[n as i]` binds a local iteration index | [psplib/four-jobs](../formats/psplib/cases/four-jobs) | Format |
| `[until blank]` and `[until blank or eof]` | [cases--blank-groups](cases/1.0/spec-examples/cases--blank-groups), [cases--groups-eof-last](cases/1.0/spec-examples/cases--groups-eof-last), [cases--groups-required-final-blank](cases/1.0/spec-examples/cases--groups-required-final-blank), [cases--groups-required-last](cases/1.0/spec-examples/cases--groups-required-last) | Example |
| A sentinel is tested after conversion and before bounds | [cases--adjusted-sentinel](cases/1.0/spec-examples/cases--adjusted-sentinel), [cases--sentinel-bound](cases/1.0/spec-examples/cases--sentinel-bound), [cases--sentinel-required](cases/1.0/spec-examples/cases--sentinel-required), [cases--bigint-sentinel](cases/1.0/spec-examples/cases--bigint-sentinel), [robustness-12](cases/1.0/carried/input/robustness-12) | Example, Carried |
| `[]` reads to the end of the current input | [cases--rows-empty](cases/1.0/spec-examples/cases--rows-empty), [cases--rows-one-blank](cases/1.0/spec-examples/cases--rows-one-blank), [cases--rows-final-lf](cases/1.0/spec-examples/cases--rows-final-lf), [cases--blank-row](cases/1.0/spec-examples/cases--blank-row) | Example |
| Open repetition classifies its first input operation; `[] chars` is rejected | [alphabets-9](cases/1.0/carried/types/alphabets-9), [cases--comparison-eof-count](cases/1.0/spec-examples/cases--comparison-eof-count), [progress-2](cases/1.0/carried/structure/progress-2) | Example, Carried |
| An unbounded iteration must advance | [errors--error-no-progress](cases/1.0/spec-examples/errors--error-no-progress), [progress-1](cases/1.0/carried/structure/progress-1), [progress-3](cases/1.0/carried/structure/progress-3), [cases--progress-row](cases/1.0/spec-examples/cases--progress-row) | Example, Carried |
| Both readers of a conditional must begin a line or both read a token, whatever keyword begins the line | [open-conditional-lines](cases/1.0/rules/reading/open-conditional-lines), [open-conditional-modes](cases/1.0/rules/reading/open-conditional-modes) | New |
| An extra token before such a line is an error at the line of the `then` reader | [open-conditional-extra-token](cases/1.0/rules/reading/open-conditional-extra-token) | New |

## [Alternatives](../spec/1.0/reading.md#alternatives)

| Rule | Cases | Kind |
|---|---|---|
| `line choice` and token choices commit to the first matching pattern | [reading--bounded-choice](cases/1.0/spec-examples/reading--bounded-choice), [reading--token-patterns](cases/1.0/spec-examples/reading--token-patterns), [cases--move-bound-commits](cases/1.0/spec-examples/cases--move-bound-commits) | Example |
| Line patterns as choices start the body after the line | [reading--ordered-label](cases/1.0/spec-examples/reading--ordered-label), [cases--literal-first](cases/1.0/spec-examples/cases--literal-first), [cases--literal-last](cases/1.0/spec-examples/cases--literal-last), [cases--label-word](cases/1.0/spec-examples/cases--label-word) | Example |
| Identical patterns after normalization are rejected | [cases--identical-choice-spellings](cases/1.0/spec-examples/cases--identical-choice-spellings), [cases--identical-bounded-spellings](cases/1.0/spec-examples/cases--identical-bounded-spellings) | Example |
| Blanks beside a colon do not distinguish two patterns | [choice-colon-blanks-duplicate](cases/1.0/rules/reading/choice-colon-blanks-duplicate) | New |
| A tag cannot be `_` | [choice-tag-underscore](cases/1.0/rules/reading/choice-tag-underscore) | New |
| A float or decimal capture may overlap a word capture | [choice-float-word](cases/1.0/rules/reading/choice-float-word) | New |
| A too-large or out-of-range capture fails after the commit | [cases--label-overflow](cases/1.0/spec-examples/cases--label-overflow), [cases--label-bound](cases/1.0/spec-examples/cases--label-bound), [cases--interval-reversed](cases/1.0/spec-examples/cases--interval-reversed) | Example |
| `otherwise` starts at the untouched item; without it, an unknown variant | [cases--empty-choice-fallback](cases/1.0/spec-examples/cases--empty-choice-fallback), [cases--move-unknown](cases/1.0/spec-examples/cases--move-unknown), [cases--wcnf-soft-fallback](cases/1.0/spec-examples/cases--wcnf-soft-fallback) | Example |
| A choice reader keeps its line context | [cases--named-choice-line-context](cases/1.0/spec-examples/cases--named-choice-line-context) | Example |
| `if e then R else S` runs only the chosen arm | [cases--conditional-record](cases/1.0/spec-examples/cases--conditional-record), [cases--conditional-missing](cases/1.0/spec-examples/cases--conditional-missing), [control-2](cases/1.0/carried/structure/control-2) | Example, Carried |
| A token pattern holds no `rest`, also under a name | [token-pattern-named-rest](cases/1.0/rules/reading/token-pattern-named-rest) | New |

## [Sections](../spec/1.0/reading.md#sections)

| Rule | Cases | Kind |
|---|---|---|
| Arms dispatch by label in any order; fields follow declaration order | [reading--section-points](cases/1.0/spec-examples/reading--section-points), [sections-1](cases/1.0/carried/structure/sections-1), [cases--section-empty](cases/1.0/spec-examples/cases--section-empty) | Example, Carried |
| The terminator is tested first; `until eof` closes at logical end | [sections-9](cases/1.0/carried/structure/sections-9), [sections-13](cases/1.0/carried/structure/sections-13), [sections-11](cases/1.0/carried/structure/sections-11) | Carried |
| Unknown lines fail unless `skip other` consumes them | [sections-3](cases/1.0/carried/structure/sections-3), [sections-4](cases/1.0/carried/structure/sections-4), [sections-10](cases/1.0/carried/structure/sections-10) | Carried |
| Plain, optional and `many` arms occur once, at most once and in file order | [sections-7](cases/1.0/carried/structure/sections-7), [sections-8](cases/1.0/carried/structure/sections-8), [dimacs-col/five-cycle](../formats/dimacs-col/cases/five-cycle) | Format, Carried |
| A missing arm fails at the terminator; a missing terminator takes precedence | [cases--section-missing](cases/1.0/spec-examples/cases--section-missing), [sections-5](cases/1.0/carried/structure/sections-5), [sections-6](cases/1.0/carried/structure/sections-6), [sections-2](cases/1.0/carried/structure/sections-2) | Example, Carried |
| Prerequisites are checked at the header | [cases--section-order](cases/1.0/spec-examples/cases--section-order), [cases--matrix-before-dimension](cases/1.0/spec-examples/cases--matrix-before-dimension) | Example |
| A reference in a type definition that nothing uses makes a prerequisite | [section-unused-type-prerequisite](cases/1.0/rules/reading/section-unused-type-prerequisite) | New |
| Defaults settle at their first dependent header or at close | [cases--settled-late-default](cases/1.0/spec-examples/cases--settled-late-default), [cases--settled-late-comment](cases/1.0/spec-examples/cases--settled-late-comment), [cases--settled-packing](cases/1.0/spec-examples/cases--settled-packing) | Example |
| After a comparison in a `required when` condition the word `is` names the arm | [arm-named-is](cases/1.0/rules/reading/arm-named-is) | New |
| `required when` arms are obligations at close | [tsplib/missing-weights](../formats/tsplib/cases/missing-weights), [cases--format-tsplib-missing](cases/1.0/spec-examples/cases--format-tsplib-missing), [cvrplib/explicit-four](../formats/cvrplib/cases/explicit-four) | Example, Format |
| A repeated arm fails before its payload | [cases--section-duplicate](cases/1.0/spec-examples/cases--section-duplicate), [cases--malformed-known-section](cases/1.0/spec-examples/cases--malformed-known-section) | Example |
| An inline arm reads the rest of its line with any reader that `line` accepts | [section-arm-array](cases/1.0/rules/reading/section-arm-array), [section-arm-chars](cases/1.0/rules/reading/section-arm-chars), [section-arm-raw](cases/1.0/rules/reading/section-arm-raw), [section-arm-count](cases/1.0/rules/reading/section-arm-count), [section-arm-conditional](cases/1.0/rules/reading/section-arm-conditional), [section-arm-choice](cases/1.0/rules/reading/section-arm-choice) | New |
| A reader that starts a line of its own is a context error there, and a dense `keyed` or a default after a structure a syntax error | [section-arm-line](cases/1.0/rules/reading/section-arm-line), [section-arm-dense-keyed](cases/1.0/rules/reading/section-arm-dense-keyed), [section-arm-array-default](cases/1.0/rules/reading/section-arm-array-default) | New |
| Blanks are optional on both sides of a colon in a label | [section-label-colon-blanks](cases/1.0/rules/reading/section-label-colon-blanks) | New |
| Labels follow `after` | [section-after-without-label](cases/1.0/rules/reading/section-after-without-label) | New |
| Inside a choice arm each form of arm keeps its presence, and a default gives a value wherever its block is read | [section-presence-choice](cases/1.0/rules/reading/section-presence-choice) | New |

## [Keyed rows and matrices](../spec/1.0/reading.md#keyed-rows-and-matrices)

| Rule | Cases | Kind |
|---|---|---|
| `keyed n by id from b` places each record by its key | [cases--keyed-order](cases/1.0/spec-examples/cases--keyed-order), [cases--keyed-original-line](cases/1.0/spec-examples/cases--keyed-original-line), [repeat-1](cases/1.0/carried/structure/repeat-1) | Example, Carried |
| A key outside the labels or a duplicate key fails at the key | [cases--keyed-duplicate-first](cases/1.0/spec-examples/cases--keyed-duplicate-first), [repeat-2](cases/1.0/carried/structure/repeat-2), [errors--error-structure-key](cases/1.0/spec-examples/errors--error-structure-key) | Example, Carried |
| A sparse keyed arm fills its slots, with an optional default | [cases--sparse-default-total](cases/1.0/spec-examples/cases--sparse-default-total), [cases--sparse-flatten](cases/1.0/spec-examples/cases--sparse-flatten), [cases--sparse-key-outside](cases/1.0/spec-examples/cases--sparse-key-outside), [cases--sparse-key-duplicate](cases/1.0/spec-examples/cases--sparse-key-duplicate) | Example |
| The payload of a sparse keyed arm is any reader that `line` accepts | [section-keyed-payload-array](cases/1.0/rules/reading/section-keyed-payload-array) | New |
| `matrix[r, c]` reads free tokens, `strict` lines or `wrapped` rows | [cases--matrix-free](cases/1.0/spec-examples/cases--matrix-free), [cases--matrix-strict](cases/1.0/spec-examples/cases--matrix-strict), [cases--matrix-wrapped](cases/1.0/spec-examples/cases--matrix-wrapped), [cases--matrix-short](cases/1.0/spec-examples/cases--matrix-short), [cases--matrix-extra](cases/1.0/spec-examples/cases--matrix-extra) | Example |
| A matrix keeps both dimensions with no rows | [cases--matrix-zero-rows](cases/1.0/spec-examples/cases--matrix-zero-rows), [cases--matrix-zero-columns](cases/1.0/spec-examples/cases--matrix-zero-columns), [matrix-zero-rows-wide](cases/1.0/rules/reading/matrix-zero-rows-wide) | Example, New |
| The element of a matrix is a scalar reader | [matrix-element-choice](cases/1.0/rules/reading/matrix-element-choice) | New |
| A `layouts` table selects a packed cell order of a square matrix | [cases--packed-matrix](cases/1.0/spec-examples/cases--packed-matrix), [layouts-1](cases/1.0/carried/types/layouts-1), [layout-huge-size](cases/1.0/rules/reading/layout-huge-size), [errors--error-eval-layout](cases/1.0/spec-examples/errors--error-eval-layout), [cvrplib/explicit-four](../formats/cvrplib/cases/explicit-four) | Example, Format, Carried, New |
| `layout` takes a path and no other expression | [layout-expression](cases/1.0/rules/reading/layout-expression) | New |
| A layout path goes through the arms of a choice if each has the field with one table | [layout-through-choice](cases/1.0/rules/reading/layout-through-choice), [layout-arm-tables-differ](cases/1.0/rules/reading/layout-arm-tables-differ), [layout-arm-missing](cases/1.0/rules/reading/layout-arm-missing) | New |
| A check that leaves one arm leaves its table, but not in an instance | [layout-checked-arm](cases/1.0/rules/reading/layout-checked-arm), [layout-checked-arm-instance](cases/1.0/rules/reading/layout-checked-arm-instance) | New |
| A layout path goes through the elements of a repeated or keyed arm | [layout-through-repeated-arm](cases/1.0/rules/reading/layout-through-repeated-arm), [layout-through-keyed-arm](cases/1.0/rules/reading/layout-through-keyed-arm) | New |
| Tables that list the same words in another order are identical | [layout-table-order](cases/1.0/rules/reading/layout-table-order) | New |

## [Checking, reading and listing](../spec/1.0/operations.md)

## [Prepare once](../spec/1.0/operations.md#prepare-once)

| Rule | Cases | Kind |
|---|---|---|
| A request for another language version is a caller error | [errors--error-call-version](cases/1.0/spec-examples/errors--error-call-version) | Example |
| A reader spec is prepared before input; a broken one never runs | [parse-only](cases/1.0/carried/smoke/parse-only), [parse-line-error](cases/1.0/carried/smoke/parse-line-error) | Carried |
| Characters and strings are checked over the whole source before syntax | [source-character-before-syntax](cases/1.0/rules/reading/source-character-before-syntax), [source-string-before-syntax](cases/1.0/rules/reading/source-string-before-syntax) | New |
| The first problem in that scan is reported, also within one string; an unclosed string ends at its line | [source-first-character](cases/1.0/rules/reading/source-first-character), [source-string-before-character](cases/1.0/rules/reading/source-string-before-character), [string-first-character](cases/1.0/rules/reading/string-first-character), [string-escape-before-character](cases/1.0/rules/reading/string-escape-before-character) | New |
| Syntax is validated before names, numbers and patterns, so a later syntax error wins | [syntax-before-name](cases/1.0/rules/operations/syntax-before-name), [syntax-before-number](cases/1.0/rules/operations/syntax-before-number), [syntax-before-pattern](cases/1.0/rules/operations/syntax-before-pattern) | New |
| Other errors of the reader spec are reported in source order | [duplicate-before-number](cases/1.0/rules/operations/duplicate-before-number), [pattern-before-statement](cases/1.0/rules/operations/pattern-before-statement), [param-discard-before-error](cases/1.0/rules/values/param-discard-before-error) | New |
| A use of an earlier section arm that can be absent or repeat is an error of the statement with the use | [section-use-before-type-error](cases/1.0/rules/operations/section-use-before-type-error), [section-use-within-statement](cases/1.0/rules/operations/section-use-within-statement), [type-error-before-section-use](cases/1.0/rules/operations/type-error-before-section-use) | New |
| An integer literal beyond 64 bits still has type int, so a type error at an earlier operator comes first | [type-before-number](cases/1.0/rules/operations/type-before-number) | New |
| The error of an earlier statement comes before one that a later statement puts into a definition; within a statement the earlier span comes first | [definition-before-use](cases/1.0/rules/operations/definition-before-use), [number-before-use](cases/1.0/rules/operations/number-before-use), [setting-before-use](cases/1.0/rules/operations/setting-before-use), [use-before-number](cases/1.0/rules/operations/use-before-number) | New |
| An error in the body of `instances` comes before one in its key path | [instances-body-before-key](cases/1.0/rules/operations/instances-body-before-key) | New |
| A float literal out of range still has type float, so a type error at its subscript comes first | [subscript-type-before-number](cases/1.0/rules/operations/subscript-type-before-number) | New |
| A subscript of a value that is no array is an error before any error inside the brackets | [subscript-before-index](cases/1.0/rules/operations/subscript-before-index) | New |
| Libraries supply qualified constants, with an intrinsic `iris` namespace | [cases--portable-library](cases/1.0/spec-examples/cases--portable-library), [cases--library-all-scalars](cases/1.0/spec-examples/cases--library-all-scalars), [types-1](cases/1.0/carried/types/types-1) | Example, Carried |
| The leading name of a path is looked up in lexical scope, so a field may be named `gecode` | [field-named-gecode](cases/1.0/rules/operations/field-named-gecode) | New |
| Duplicate, reserved, missing or unknown libraries and members fail before reading | [cases--library-duplicate-namespace](cases/1.0/spec-examples/cases--library-duplicate-namespace), [cases--library-reserved-namespace](cases/1.0/spec-examples/cases--library-reserved-namespace), [cases--library-unknown-member](cases/1.0/spec-examples/cases--library-unknown-member), [cases--library-duplicate-constant](cases/1.0/spec-examples/cases--library-duplicate-constant) | Example |
| Library declarations use literals only | [cases--library-nonliteral-library](cases/1.0/spec-examples/cases--library-nonliteral-library), [cases--library-nonfinite-library](cases/1.0/spec-examples/cases--library-nonfinite-library), [cases--library-mixed-library-bound](cases/1.0/spec-examples/cases--library-mixed-library-bound) | Example |
| A library constant cannot have a name that source reserves | [library-reserved-constant](cases/1.0/rules/operations/library-reserved-constant) | New |
| A library cannot have a name that source reserves, and neither a library nor a constant the name `_` | [library-name-reserved](cases/1.0/rules/operations/library-name-reserved), [library-name-underscore](cases/1.0/rules/operations/library-name-underscore), [library-constant-underscore](cases/1.0/rules/operations/library-constant-underscore) | New |
| The name of a library is reported after the syntax of the reader spec and before its other errors, in supplied order | [syntax-before-library-name](cases/1.0/rules/operations/syntax-before-library-name), [library-order-supplied](cases/1.0/rules/operations/library-order-supplied), [library-before-repeated-setting](cases/1.0/rules/operations/library-before-repeated-setting), [library-before-number](cases/1.0/rules/operations/library-before-number), [library-before-pattern](cases/1.0/rules/operations/library-before-pattern) | New |
| A library constant and its literal stay on one line | [library-break-before-literal](cases/1.0/rules/operations/library-break-before-literal) | New |
| Parameters convert one token, take defaults lazily and add no fields | [params](cases/1.0/carried/smoke/params), [cases--lazy-default](cases/1.0/spec-examples/cases--lazy-default), [cases--default-division](cases/1.0/spec-examples/cases--default-division), [operations--library-limit](cases/1.0/spec-examples/operations--library-limit) | Example, Carried |
| A parameter takes a scalar reader | [param-array](cases/1.0/rules/reading/param-array) | New |
| Unknown, invalid or missing arguments are caller errors | [unknown-parameter](cases/1.0/carried/smoke/unknown-parameter), [cases--supplied-negative-count](cases/1.0/spec-examples/cases--supplied-negative-count), [errors--error-call-parameter](cases/1.0/spec-examples/errors--error-call-parameter) | Example, Carried |
| A word of another reader is an unexpected token where a parameter needs a scalar reader, another reserved word a name error, and `rest` a context error | [param-line](cases/1.0/rules/reading/param-line), [param-reserved-word](cases/1.0/rules/reading/param-reserved-word), [param-rest](cases/1.0/rules/reading/param-rest) | New |
| The bounds and vocabulary of a parameter hold for its argument and for its default | [param-argument-word](cases/1.0/rules/operations/param-argument-word), [param-default-word](cases/1.0/rules/operations/param-default-word), [param-default-bounds](cases/1.0/rules/operations/param-default-bounds) | New |
| A lone CR is part of a textual argument; a line break is not | [param-lone-cr](cases/1.0/rules/operations/param-lone-cr), [param-line-break](cases/1.0/rules/operations/param-line-break) | New |

## [One file, several instances](../spec/1.0/operations.md#one-file-several-instances)

| Rule | Cases | Kind |
|---|---|---|
| The prefix is read once and each instance record starts with its fields | [cases--all-shared-fields](cases/1.0/spec-examples/cases--all-shared-fields), [operations--instance-read](cases/1.0/spec-examples/operations--instance-read), [parenthesized-count](cases/1.0/rules/operations/parenthesized-count) | Example, New |
| A field of an instance may not repeat a prefix field | [instance-field-collision](cases/1.0/rules/operations/instance-field-collision) | New |
| An optional count requires exactly that many bodies | [cases--counted-instances-trailing](cases/1.0/spec-examples/cases--counted-instances-trailing), [cases--zero-instances-all](cases/1.0/spec-examples/cases--zero-instances-all) | Example |
| A key path selects a string or int key, also of a rejected instance; an exact decimal is an int key | [cases--typed-key-b](cases/1.0/spec-examples/cases--typed-key-b), [cases--absent-key-index](cases/1.0/spec-examples/cases--absent-key-index), [cases--taillard-catalog-spans](cases/1.0/spec-examples/cases--taillard-catalog-spans), [catalog-decimal-key](cases/1.0/rules/operations/catalog-decimal-key) | Example, New |
| Read selects by index or typed key; absence and ambiguity are caller errors | [cases--ambiguous-no-selector](cases/1.0/spec-examples/cases--ambiguous-no-selector), [cases--ambiguous-string-key](cases/1.0/spec-examples/cases--ambiguous-string-key), [errors--error-call-selection](cases/1.0/spec-examples/errors--error-call-selection), [errors--error-call-selector](cases/1.0/spec-examples/errors--error-call-selector) | Example |
| Catalog lists every index, key and first rejection | [cases--catalog-rejections](cases/1.0/spec-examples/cases--catalog-rejections), [catalog](cases/1.0/carried/smoke/catalog), [taillard/job-shop-catalog](../formats/taillard/cases/job-shop-catalog) | Example, Format, Carried |
| Read all returns every record or the first rejection | [cases--all-first-rejection](cases/1.0/spec-examples/cases--all-first-rejection), [cases--zero-instances-all](cases/1.0/spec-examples/cases--zero-instances-all), [skipped-instances-16](cases/1.0/carried/params-instances/skipped-instances-16) | Example, Carried |
| All operations validate the whole file first | [cases--fatal-after-rejection-read](cases/1.0/spec-examples/cases--fatal-after-rejection-read), [cases--fatal-after-rejection-catalog](cases/1.0/spec-examples/cases--fatal-after-rejection-catalog), [cases--fatal-after-rejection-read-all](cases/1.0/spec-examples/cases--fatal-after-rejection-read-all), [cases--selected-before-rejection](cases/1.0/spec-examples/cases--selected-before-rejection) | Example |

### [Checks during a read](../spec/1.0/operations.md#checks-during-a-read)

| Rule | Cases | Kind |
|---|---|---|
| A false check outside an instance fails at once | [check-plain](cases/1.0/carried/smoke/check-plain), [errors--error-check-failed](cases/1.0/spec-examples/errors--error-check-failed) | Example, Carried |
| Inside an instance the first false check is kept and later checks are skipped | [cases--first-rejection-guard](cases/1.0/spec-examples/cases--first-rejection-guard), [cases--guarded-instance](cases/1.0/spec-examples/cases--guarded-instance), [cases--taillard-selected-rejection](cases/1.0/spec-examples/cases--taillard-selected-rejection), [skipped-instances-13](cases/1.0/carried/params-instances/skipped-instances-13) | Example, Carried |
| Any other error aborts the file, including one in a check | [cases--unguarded-empty-min](cases/1.0/spec-examples/cases--unguarded-empty-min), [cases--rejected-tail-conversion](cases/1.0/spec-examples/cases--rejected-tail-conversion) | Example |

### [Resource limits](../spec/1.0/operations.md#resource-limits)

Resource limits are host policy. The package tests check them: in Rust
`cargo test --locked -p gecode-iris-core budget`, and the `memory` test of
the [C++ library](../cpp/README.md). The cases below read at the declared
library limit, which is no resource stop, and at sizes whose result the
language decides.

| Rule | Cases | Kind |
|---|---|---|
| A declared library limit is an ordinary bound, not a resource stop | [operations--library-limit](cases/1.0/spec-examples/operations--library-limit), [cases--library-input-bound](cases/1.0/spec-examples/cases--library-input-bound) | Example |
| Large dimensions and counts follow the language, not a limit | [matrix-zero-rows-wide](cases/1.0/rules/reading/matrix-zero-rows-wide), [count-overflow](cases/1.0/rules/reading/count-overflow), [skipped-instances-13](cases/1.0/carried/params-instances/skipped-instances-13) | Carried, New |

## [Failures and locations](../spec/1.0/operations.md#failures-and-locations)

| Rule | Cases | Kind |
|---|---|---|
| Within a scalar read: bounds, locate, convert, sentinel, range, then adjust | [robustness-12](cases/1.0/carried/input/robustness-12), [cases--sentinel-bound](cases/1.0/spec-examples/cases--sentinel-bound), [cases--adjusted-sentinel](cases/1.0/spec-examples/cases--adjusted-sentinel), [robustness-4](cases/1.0/carried/types/robustness-4) | Example, Carried |
| A missing item is a zero-width gap at the line end or logical end | [errors-2](cases/1.0/carried/input/errors-2), [errors-3](cases/1.0/carried/input/errors-3), [robustness-16](cases/1.0/carried/types/robustness-16) | Carried |
| An explicit `at` path is resolved only on failure | [records-14](cases/1.0/carried/expressions/records-14), [operations--instance-read](cases/1.0/spec-examples/operations--instance-read) | Example, Carried |
| An `at` path into a field of another arm than the value has names that absent field, in the same record | [check-at-refuted-arm](cases/1.0/rules/operations/check-at-refuted-arm) | New |
| The facts of the condition do not count for its `at` path | [check-at-condition-false](cases/1.0/rules/operations/check-at-condition-false), [check-at-agreeing-arms](cases/1.0/rules/operations/check-at-agreeing-arms) | New |
| A subscript of an absent array in an `at` path is a fatal evaluation failure | [check-at-refuted-array](cases/1.0/rules/operations/check-at-refuted-array) | New |
| A failing `all` descends into its first failing element | [check-comprehension](cases/1.0/carried/smoke/check-comprehension), [records-9](cases/1.0/carried/expressions/records-9), [record-lists-9](cases/1.0/carried/expressions/record-lists-9) | Carried |
| No descent through `!` or `==` into a compound operand | [failure-locations-8](cases/1.0/carried/expressions/failure-locations-8), [failure-locations-10](cases/1.0/carried/expressions/failure-locations-10) | Carried |
| A failing `any` selects the collection; `distinct` its first repeat | [failure-locations-7](cases/1.0/carried/expressions/failure-locations-7), [jobshop/duplicate-machine](../formats/jobshop/cases/duplicate-machine) | Format, Carried |
| Outside a binder: a direct path, then a selected input, then the record | [check-plain](cases/1.0/carried/smoke/check-plain), [failure-locations-11](cases/1.0/carried/expressions/failure-locations-11), [records-13](cases/1.0/carried/expressions/records-13) | Carried |
| Inside a failing `all` an outer boolean is no witness, also as a field, an element or a member | [witness-outer-field-boolean](cases/1.0/rules/operations/witness-outer-field-boolean), [witness-outer-element-boolean](cases/1.0/rules/operations/witness-outer-element-boolean), [witness-outer-member-boolean](cases/1.0/rules/operations/witness-outer-member-boolean) | New |
| A direct path comes before a selected extremum on its left | [witness-direct-before-selected](cases/1.0/rules/operations/witness-direct-before-selected) | New |
| A computed field is a direct operand: its path names the field and its span is the record's | [check-computed-field](cases/1.0/rules/operations/check-computed-field), [check-computed-before-read](cases/1.0/rules/operations/check-computed-before-read) | New |
| Keyed placement changes the path, never the span | [cases--keyed-original-line](cases/1.0/spec-examples/cases--keyed-original-line) | Example |

### [Exact diagnostic spans](../spec/1.0/operations.md#exact-diagnostic-spans)

| Rule | Cases | Kind |
|---|---|---|
| Source errors select the token, name, keyword or construct the table names | [errors--error-source-syntax](cases/1.0/spec-examples/errors--error-source-syntax), [errors--error-source-name](cases/1.0/spec-examples/errors--error-source-name), [errors--error-source-context](cases/1.0/spec-examples/errors--error-source-context), [errors--error-source-type](cases/1.0/spec-examples/errors--error-source-type), [unexpected-token-after-name](cases/1.0/rules/operations/unexpected-token-after-name) | Example, New |
| A break that cannot stand there is zero-width at the end of its line, after a comment | [missing-token-before-break](cases/1.0/rules/reading/missing-token-before-break), [missing-reader-before-break](cases/1.0/rules/reading/missing-reader-before-break), [break-after-keyword](cases/1.0/rules/reading/break-after-keyword) | New |
| A sentinel of another type than its element selects the element reader, or only its prefix for `line`, a repetition or a matrix | [sentinel-line](cases/1.0/rules/operations/sentinel-line), [sentinel-repetition](cases/1.0/rules/operations/sentinel-repetition), [sentinel-matrix](cases/1.0/rules/operations/sentinel-matrix), [sentinel-named-reader](cases/1.0/rules/operations/sentinel-named-reader) | New |
| A bad subscript selects the bracketed subscript | [expressions-6](cases/1.0/carried/expressions/expressions-6), [expressions-8](cases/1.0/carried/expressions/expressions-8), [spec-record-lists-24](cases/1.0/carried/expressions/spec-record-lists-24) | Carried |
| A name that denotes no scalar where one is required is the error | [span-matrix-element-reader](cases/1.0/rules/operations/span-matrix-element-reader), [span-param-reader](cases/1.0/rules/operations/span-param-reader) | New |
| A compound scalar reader spans its tokens and bounds, excluding `subtract` | [cases--sentinel-bound](cases/1.0/spec-examples/cases--sentinel-bound), [types-2](cases/1.0/carried/types/types-2) | Example, Carried |
| A captured reader uses its substring in the source string | [types-3](cases/1.0/carried/types/types-3), [cases--label-bound](cases/1.0/spec-examples/cases--label-bound) | Example, Carried |
| Input conversion errors select the token, or the character for `chars` | [errors-1](cases/1.0/carried/input/errors-1), [runtime-error](cases/1.0/carried/smoke/runtime-error), [robustness-20](cases/1.0/carried/types/robustness-20) | Carried |
| `_` adds no element to a path; an element of a discarded array adds its index | [discard-record-path](cases/1.0/rules/operations/discard-record-path), [discard-scalar-path](cases/1.0/rules/operations/discard-scalar-path), [discard-array-path](cases/1.0/rules/operations/discard-array-path) | New |
| A literal mismatch selects the trimmed line in line mode | [patterns-2](cases/1.0/carried/structure/patterns-2), [cases--wcnf-prefix-commit](cases/1.0/spec-examples/cases--wcnf-prefix-commit) | Example, Carried |
| Structural failures select the label, keyword or terminator | [sections-5](cases/1.0/carried/structure/sections-5), [sections-3](cases/1.0/carried/structure/sections-3), [repeat-2](cases/1.0/carried/structure/repeat-2) | Carried |
| Evaluation failures select the operator or function name | [cases--round-overflow](cases/1.0/spec-examples/cases--round-overflow), [errors--error-eval-division](cases/1.0/spec-examples/errors--error-eval-division), [robustness-4](cases/1.0/carried/types/robustness-4) | Example, Carried |
| The unexpected token is the first with which the source cannot go on | [range-then-colon](cases/1.0/rules/reading/range-then-colon) | New |
| An invalid pattern selects its string in the bytes of the source, escapes included | [pattern-escaped-span](cases/1.0/rules/reading/pattern-escaped-span) | New |

### [Effective input sources and context](../spec/1.0/operations.md#effective-input-sources-and-context)

| Rule | Cases | Kind |
|---|---|---|
| A record starts at the first token that it reads, an array at its first element, and an empty one at its entry cursor | [failure-locations-7](cases/1.0/carried/expressions/failure-locations-7), [failure-locations-3](cases/1.0/carried/expressions/failure-locations-3), [records-13](cases/1.0/carried/expressions/records-13) | Carried |
| Tokens that bind no field count, as in a discarded value, a count, an `expect`, a `line of` and a nested record | [record-start-discard](cases/1.0/rules/operations/record-start-discard), [record-start-count](cases/1.0/rules/operations/record-start-count), [record-start-expect](cases/1.0/rules/operations/record-start-expect), [record-start-line-of](cases/1.0/rules/operations/record-start-line-of), [record-start-nested](cases/1.0/rules/operations/record-start-nested) | New |
| The literal text of a pattern, a section label and a sentinel do not count | [record-start-pattern](cases/1.0/rules/operations/record-start-pattern), [record-start-no-capture](cases/1.0/rules/operations/record-start-no-capture), [record-start-section-label](cases/1.0/rules/operations/record-start-section-label), [record-start-sentinel](cases/1.0/rules/operations/record-start-sentinel) | New |
| A choice arm starts at the item that selects it | [record-start-choice-arm](cases/1.0/rules/operations/record-start-choice-arm) | New |
| An instance starts at its own first token, or at its entry cursor | [record-start-instance](cases/1.0/rules/operations/record-start-instance), [record-start-instance-no-token](cases/1.0/rules/operations/record-start-instance-no-token) | New |
| An alias or a computed field moves no start | [record-start-alias](cases/1.0/rules/operations/record-start-alias), [record-start-computed](cases/1.0/rules/operations/record-start-computed) | New |
| An array starts at its first element that has input, also one of selected values | [array-start-first-present](cases/1.0/rules/operations/array-start-first-present), [array-start-first-given](cases/1.0/rules/operations/array-start-first-given), [array-start-none-present](cases/1.0/rules/operations/array-start-none-present), [array-start-projected](cases/1.0/rules/operations/array-start-projected) | New |
| An alias, projection, index or flatten keeps the selected source | [cases--flatten-original-token](cases/1.0/spec-examples/cases--flatten-original-token), [failure-locations-5](cases/1.0/carried/expressions/failure-locations-5) | Example, Carried |
| An alias of a computed value has its path and the start of its record | [alias-computed](cases/1.0/rules/operations/alias-computed) | New |
| An alias in a keyed row or a keyed section arm has the path of the value it selects, after the row or payload is placed | [alias-keyed-row](cases/1.0/rules/operations/alias-keyed-row), [alias-keyed-section](cases/1.0/rules/operations/alias-keyed-section) | New |
| A row of a matrix keeps its path under an alias and starts at its first cell | [alias-matrix-row](cases/1.0/rules/operations/alias-matrix-row) | New |
| A matrix and its rows start at their first cell that has input, and a row without one where the matrix does | [matrix-start-omitted-diagonal](cases/1.0/rules/operations/matrix-start-omitted-diagonal), [matrix-row-start-omitted-diagonal](cases/1.0/rules/operations/matrix-row-start-omitted-diagonal), [matrix-row-start-no-cell](cases/1.0/rules/operations/matrix-row-start-no-cell) | New |
| A defaulted value has a path and no span, and `at` can name it | [check-at-default](cases/1.0/rules/operations/check-at-default) | New |
| `at` can name a field that every arm of a choice has | [check-at-choice-field](cases/1.0/rules/operations/check-at-choice-field) | New |
| A computed value with several inputs uses its defining record | [failure-locations-11](cases/1.0/carried/expressions/failure-locations-11) | Carried |
| Context lists enclosing binder elements, then dynamic subscript inputs | [check-comprehension](cases/1.0/carried/smoke/check-comprehension), [records-9](cases/1.0/carried/expressions/records-9), [taillard/job-shop-catalog](../formats/taillard/cases/job-shop-catalog), [cvrplib/depot-demand](../formats/cvrplib/cases/depot-demand) | Format, Carried |
| A computed subscript contributes each input value of its calculation, in evaluation order | [context-arithmetic](cases/1.0/rules/operations/context-arithmetic), [context-nested-subscript](cases/1.0/rules/operations/context-nested-subscript) | New |
| `max`, `size` and `sum` contribute the selected element or their array, and nothing from a sum's body | [context-aggregates](cases/1.0/rules/operations/context-aggregates) | New |
| A witness that `size` selects keeps its subscripts | [context-size-witness](cases/1.0/rules/operations/context-size-witness) | New |
| A local value contributes the input value that it selects, not how it was computed | [context-local-computed](cases/1.0/rules/operations/context-local-computed), [context-local-selected](cases/1.0/rules/operations/context-local-selected) | New |
| A local bool keeps its condition's context, except in a comparison | [context-local-condition](cases/1.0/rules/operations/context-local-condition), [context-local-negated](cases/1.0/rules/operations/context-local-negated), [context-local-compared](cases/1.0/rules/operations/context-local-compared) | New |
| A check with no selected operand selects the current record | [failure-locations-8](cases/1.0/carried/expressions/failure-locations-8), [failure-locations-10](cases/1.0/carried/expressions/failure-locations-10) | Carried |
| A field that the selected arm lacks has a path and no span | [check-member-of-other-arm](cases/1.0/rules/operations/check-member-of-other-arm) | New |
| After a check of the tag, `at` can name a field whose type differs between the arms | [check-at-checked-member](cases/1.0/rules/operations/check-at-checked-member) | New |

## [Data that hosts can use](../spec/1.0/data.md)

## [The interface](../spec/1.0/data.md#the-interface)

Host access, ownership and checked narrowing are tested per package: the
`data-api` and `narrow` tests in [cpp](../cpp/README.md),
`iris-core`'s `reader_api` tests in Rust and the data tests of Python,
TypeScript and Java. The cases below fix the values those hosts read.

| Rule | Cases | Kind |
|---|---|---|
| Records, arrays, variants and absence are distinguishable | [README--opening-jobshop](cases/1.0/spec-examples/README--opening-jobshop), [cases--nested-variant](cases/1.0/spec-examples/cases--nested-variant), [cases--optional-rows](cases/1.0/spec-examples/cases--optional-rows) | Example |
| Success guarantees decide required and optional fields | [cases--unfiltered-presence-populated](cases/1.0/spec-examples/cases--unfiltered-presence-populated), [cases--filtered-presence-stays-optional](cases/1.0/spec-examples/cases--filtered-presence-stays-optional) | Example |

## [JSON](../spec/1.0/data.md#json)

| Rule | Cases | Kind |
|---|---|---|
| Records are objects, absent fields are omitted and absent elements are null | [cases--optional-rows](cases/1.0/spec-examples/cases--optional-rows), [cases--sparse-flatten](cases/1.0/spec-examples/cases--sparse-flatten) | Example |
| A variant writes `$tag` first | [reading--bounded-choice](cases/1.0/spec-examples/reading--bounded-choice), [cases--empty-variant](cases/1.0/spec-examples/cases--empty-variant) | Example |
| Big integers are canonical decimal strings | [cases--bigint-plus](cases/1.0/spec-examples/cases--bigint-plus), [cases--bigint-zero](cases/1.0/spec-examples/cases--bigint-zero), [cases--bigint-zero-variants](cases/1.0/spec-examples/cases--bigint-zero-variants), [wcnf/weight-beyond-64-bits](../formats/wcnf/cases/weight-beyond-64-bits) | Example, Format |
| An exact decimal keeps its places in the schema | [cases--decimal-rounding](cases/1.0/spec-examples/cases--decimal-rounding) | Example |
| A matrix keeps its dimensions in the value | [cases--matrix-zero-rows](cases/1.0/spec-examples/cases--matrix-zero-rows), [empty-arrays](cases/1.0/carried/smoke/empty-arrays) | Example, Carried |

### [Recursive canonical schema](../spec/1.0/data.md#recursive-canonical-schema)

| Rule | Cases | Kind |
|---|---|---|
| Record, array, optional, matrix and variant schemas | [cases--optional-rows](cases/1.0/spec-examples/cases--optional-rows), [cases--nested-variant](cases/1.0/spec-examples/cases--nested-variant), [cases--matrix-strict](cases/1.0/spec-examples/cases--matrix-strict), [shapes-2](cases/1.0/carried/structure/shapes-2) | Example, Carried |
| An empty array keeps its element schema | [cases--empty-variant](cases/1.0/spec-examples/cases--empty-variant), [cases--empty-computed-string](cases/1.0/spec-examples/cases--empty-computed-string), [shapes-2](cases/1.0/carried/structure/shapes-2) | Example, Carried |

### [Operation documents](../spec/1.0/data.md#operation-documents)

| Rule | Cases | Kind |
|---|---|---|
| Read and read-all envelopes | [cases--all-shared-fields](cases/1.0/spec-examples/cases--all-shared-fields), [cases--zero-instances-all](cases/1.0/spec-examples/cases--zero-instances-all) | Example |
| A parse success is `parsed: true` | [parse-only](cases/1.0/carried/smoke/parse-only) | Carried |
| Catalog entries hold an index, an optional key and a rejection | [cases--catalog-rejections](cases/1.0/spec-examples/cases--catalog-rejections), [taillard/job-shop-catalog](../formats/taillard/cases/job-shop-catalog), [catalog-missing-order-a](cases/1.0/carried/pinned/catalog-missing-order-a) | Example, Format, Carried |

## [dzn](../spec/1.0/data.md#dzn)

| Rule | Cases | Kind |
|---|---|---|
| Each top-level field is one assignment; absent scalars are `<>` | [dzn](cases/1.0/carried/smoke/dzn), [output-1](cases/1.0/carried/dzn/output-1) | Carried |
| Bigints are decimal strings | [cases--bigint-dzn](cases/1.0/spec-examples/cases--bigint-dzn) | Example |
| A simple choice is a record with a `tag` | [cases--simple-choice-dzn](cases/1.0/spec-examples/cases--simple-choice-dzn) | Example |
| A matrix is `array2d` | [output-3](cases/1.0/carried/dzn/output-3), [dzn-thin-matrices](cases/1.0/carried/pinned/dzn-thin-matrices) | Carried |
| Nested repetitions are split into columns with offsets | [cases--opening-offsets](cases/1.0/spec-examples/cases--opening-offsets), [cases--empty-middle-offsets](cases/1.0/spec-examples/cases--empty-middle-offsets), [dzn-cross-parent-shape](cases/1.0/carried/pinned/dzn-cross-parent-shape) | Example, Carried |
| Floats keep a point and a fractional digit, and negative zero | [cases--float-negative-zero-dzn](cases/1.0/spec-examples/cases--float-negative-zero-dzn), [dzn](cases/1.0/carried/smoke/dzn) | Example, Carried |
| Reserved names and collisions fail before any text | [errors--error-export-name](cases/1.0/spec-examples/errors--error-export-name), [output-2](cases/1.0/carried/dzn/output-2), [dzn-keyword-set](cases/1.0/carried/pinned/dzn-keyword-set) | Example, Carried |
| A string that contains NUL fails at its path, after schema and name errors and before any text | [errors--error-export-value](cases/1.0/spec-examples/errors--error-export-value), [dzn-nul-order](cases/1.0/rules/data/dzn-nul-order), [dzn-name-before-value](cases/1.0/rules/data/dzn-name-before-value) | Example, New |
| An unsupported shape fails with its path | [errors--error-export-schema](cases/1.0/spec-examples/errors--error-export-schema) | Example |

### [Job shop](../spec/1.0/data.md#job-shop)

| Rule | Cases | Kind |
|---|---|---|
| The opening job shop exports its offsets and columns | [cases--opening-offsets](cases/1.0/spec-examples/cases--opening-offsets), [README--opening-jobshop](cases/1.0/spec-examples/README--opening-jobshop), [jobshop/jsplib](../formats/jobshop/cases/jsplib) | Example, Format |

### [Choices and exact weights](../spec/1.0/data.md#choices-and-exact-weights)

| Rule | Cases | Kind |
|---|---|---|
| A choice with a bigint field keeps hard and soft clauses apart | [cases--wcnf-hard-marker](cases/1.0/spec-examples/cases--wcnf-hard-marker), [cases--wcnf-optional-weights](cases/1.0/spec-examples/cases--wcnf-optional-weights), [wcnf/hard-and-soft](../formats/wcnf/cases/hard-and-soft) | Example, Format |

### [Other shapes](../spec/1.0/data.md#other-shapes)

| Rule | Cases | Kind |
|---|---|---|
| Records of scalars, arrays of them and matrices in one export | [output-1](cases/1.0/carried/dzn/output-1), [output-4](cases/1.0/carried/dzn/output-4) | Carried |

## [Errors](../spec/1.0/errors.md)

## [Structured errors](../spec/1.0/errors.md#structured-errors)

| Rule | Cases | Kind |
|---|---|---|
| An error document has every member, with spans, path, instance and context | [errors--error-check-failed](cases/1.0/spec-examples/errors--error-check-failed), [check-comprehension](cases/1.0/carried/smoke/check-comprehension) | Example, Carried |
| A zero-width span marks a missing token at line end or logical EOF | [errors-2](cases/1.0/carried/input/errors-2), [sections-11](cases/1.0/carried/structure/sections-11) | Carried |
| Spans refer to the original bytes before BOM removal and CRLF handling | [cases--original-bom-crlf](cases/1.0/spec-examples/cases--original-bom-crlf), [column-combining](cases/1.0/carried/pinned/column-combining), [column-emoji](cases/1.0/carried/pinned/column-emoji) | Example, Carried |
| A missing optional value has a path and a null span | [cases--sparse-absent-demand](cases/1.0/spec-examples/cases--sparse-absent-demand) | Example |
| The instance member gives the zero-based instance index | [cases--all-first-rejection](cases/1.0/spec-examples/cases--all-first-rejection), [cases--taillard-selected-rejection](cases/1.0/spec-examples/cases--taillard-selected-rejection) | Example |

## [Draft registry](../spec/1.0/errors.md#draft-registry)

| Rule | Cases | Kind |
|---|---|---|
| Every registered code has a reproducing case; see the code table below | [errors--error-source-syntax](cases/1.0/spec-examples/errors--error-source-syntax), [errors--error-input-token](cases/1.0/spec-examples/errors--error-input-token), [errors--error-structure-missing](cases/1.0/spec-examples/errors--error-structure-missing) | Example |

## [Mapping from 0.1](../spec/1.0/errors.md#mapping-from-01)

| Rule | Cases | Kind |
|---|---|---|
| 0.1 function errors are type or name errors | [checks-1](cases/1.0/carried/expressions/checks-1), [checks-2](cases/1.0/carried/expressions/checks-2) | Carried |
| 0.1 field errors map to name and type errors | [spec-record-lists-17](cases/1.0/carried/expressions/spec-record-lists-17), [spec-record-lists-20](cases/1.0/carried/expressions/spec-record-lists-20) | Carried |
| 0.1 repeated sections in skipped instances now fail the file | [skipped-instances-15](cases/1.0/carried/params-instances/skipped-instances-15), [skipped-instances-17](cases/1.0/carried/params-instances/skipped-instances-17) | Carried |

## [Resource and I/O stops](../spec/1.0/errors.md#resource-and-io-stops)

A resource or I/O stop is no language error, so no case can expect one. The
conformance runner's own tests check the `stop` document. The cases below
show length and count overflows that are language errors, not stops.

| Rule | Cases | Kind |
|---|---|---|
| Length and count overflows required by the language are language errors, not stops | [errors--error-eval-count](cases/1.0/spec-examples/errors--error-eval-count), [count-overflow](cases/1.0/rules/reading/count-overflow) | Example, New |

## [Executable registry examples](../spec/1.0/errors.md#executable-registry-examples)

| Rule | Cases | Kind |
|---|---|---|
| Each registry example is an executable case | [errors--error-source-utf8](cases/1.0/spec-examples/errors--error-source-utf8), [errors--error-call-version](cases/1.0/spec-examples/errors--error-call-version), [errors--error-export-schema](cases/1.0/spec-examples/errors--error-export-schema) | Example |

## Error codes

Each code of the [draft registry](../spec/1.0/errors.md#draft-registry)
with up to three cases that expect it, as the primary error or as a catalog
rejection. The `errors--` cases are the registry's own reproducers.

| Code | Class | Cases |
|---|---|---|
| `E-SPEC-UTF8` | source | [errors--error-source-utf8](cases/1.0/spec-examples/errors--error-source-utf8) |
| `E-SOURCE-CHARACTER` | source | [errors--error-source-character](cases/1.0/spec-examples/errors--error-source-character), [source-nul-comment](cases/1.0/rules/reading/source-nul-comment), [source-lone-cr](cases/1.0/rules/reading/source-lone-cr) |
| `E-SOURCE-STRING` | source | [errors--error-source-string](cases/1.0/spec-examples/errors--error-source-string), [strings-2](cases/1.0/carried/reader-specs/strings-2), [strings-3](cases/1.0/carried/reader-specs/strings-3) |
| `E-SOURCE-NUMBER` | source | [errors--error-source-number](cases/1.0/spec-examples/errors--error-source-number), [capture-number](cases/1.0/rules/reading/capture-number), [arithmetic-6](cases/1.0/carried/types/arithmetic-6) |
| `E-SOURCE-SYNTAX` | source | [errors--error-source-syntax](cases/1.0/spec-examples/errors--error-source-syntax), [let-reader](cases/1.0/rules/values/let-reader), [comprehensions-8](cases/1.0/carried/expressions/comprehensions-8) |
| `E-SOURCE-PATTERN` | source | [errors--error-source-pattern](cases/1.0/spec-examples/errors--error-source-pattern), [stop-empty](cases/1.0/rules/reading/stop-empty), [prefix-empty](cases/1.0/carried/pinned/prefix-empty) |
| `E-SOURCE-NAME` | source | [errors--error-source-name](cases/1.0/spec-examples/errors--error-source-name), [checks-1](cases/1.0/carried/expressions/checks-1), [comprehensions-4](cases/1.0/carried/expressions/comprehensions-4) |
| `E-SOURCE-DUPLICATE` | source | [errors--error-source-duplicate](cases/1.0/spec-examples/errors--error-source-duplicate), [instance-field-collision](cases/1.0/rules/operations/instance-field-collision), [capture-vocabulary-duplicate](cases/1.0/rules/reading/capture-vocabulary-duplicate) |
| `E-SOURCE-TYPE` | source | [errors--error-source-type](cases/1.0/spec-examples/errors--error-source-type), [subtract-float-amount](cases/1.0/rules/values/subtract-float-amount), [arithmetic-2](cases/1.0/carried/expressions/arithmetic-2) |
| `E-SOURCE-CONTEXT` | source | [errors--error-source-context](cases/1.0/spec-examples/errors--error-source-context), [format-in-block](cases/1.0/rules/reading/format-in-block), [param-in-block](cases/1.0/rules/reading/param-in-block) |
| `E-SOURCE-LIBRARY` | source | [errors--error-source-library](cases/1.0/spec-examples/errors--error-source-library), [gecode-constants-2](cases/1.0/carried/expressions/gecode-constants-2), [spec-record-lists-15](cases/1.0/carried/expressions/spec-record-lists-15) |
| `E-LIBRARY-SYNTAX` | source | [errors--error-library-syntax](cases/1.0/spec-examples/errors--error-library-syntax), [cases--library-nonliteral-library](cases/1.0/spec-examples/cases--library-nonliteral-library) |
| `E-LIBRARY-CONSTANT` | source | [errors--error-library-constant](cases/1.0/spec-examples/errors--error-library-constant), [cases--library-duplicate-constant](cases/1.0/spec-examples/cases--library-duplicate-constant), [cases--library-nonfinite-library](cases/1.0/spec-examples/cases--library-nonfinite-library) |
| `E-CALL-VERSION` | caller | [errors--error-call-version](cases/1.0/spec-examples/errors--error-call-version) |
| `E-CALL-PARAMETER` | caller | [errors--error-call-parameter](cases/1.0/spec-examples/errors--error-call-parameter), [parameters-2](cases/1.0/carried/params-instances/parameters-2), [parameters-4](cases/1.0/carried/params-instances/parameters-4) |
| `E-CALL-SELECTOR` | caller | [errors--error-call-selector](cases/1.0/spec-examples/errors--error-call-selector) |
| `E-CALL-SELECTION` | caller | [errors--error-call-selection](cases/1.0/spec-examples/errors--error-call-selection), [instances-11](cases/1.0/carried/params-instances/instances-11), [instances-4](cases/1.0/carried/params-instances/instances-4) |
| `E-INPUT-UTF8` | input | [errors--error-input-utf8](cases/1.0/spec-examples/errors--error-input-utf8) |
| `E-INPUT-MISSING` | input | [errors--error-input-missing](cases/1.0/spec-examples/errors--error-input-missing), [errors-2](cases/1.0/carried/input/errors-2), [errors-3](cases/1.0/carried/input/errors-3) |
| `E-INPUT-TOKEN` | input | [errors--error-input-token](cases/1.0/spec-examples/errors--error-input-token), [errors-1](cases/1.0/carried/input/errors-1), [robustness-14](cases/1.0/carried/input/robustness-14) |
| `E-INPUT-OVERFLOW` | input | [errors--error-input-overflow](cases/1.0/spec-examples/errors--error-input-overflow), [robustness-12](cases/1.0/carried/input/robustness-12), [robustness-13](cases/1.0/carried/input/robustness-13) |
| `E-INPUT-BOUNDS` | input | [errors--error-input-bounds](cases/1.0/spec-examples/errors--error-input-bounds), [ranges-10](cases/1.0/carried/types/ranges-10), [ranges-12](cases/1.0/carried/types/ranges-12) |
| `E-INPUT-SYMBOL` | input | [errors--error-input-symbol](cases/1.0/spec-examples/errors--error-input-symbol), [alphabet-nul](cases/1.0/carried/pinned/alphabet-nul), [alphabets-5](cases/1.0/carried/types/alphabets-5) |
| `E-INPUT-LITERAL` | input | [errors--error-input-literal](cases/1.0/spec-examples/errors--error-input-literal), [expected-word-nul](cases/1.0/carried/pinned/expected-word-nul), [pattern-blank-cr](cases/1.0/carried/pinned/pattern-blank-cr) |
| `E-INPUT-LINE-EXTRA` | input | [errors--error-input-extra](cases/1.0/spec-examples/errors--error-input-extra), [cases--extra-counted-row](cases/1.0/spec-examples/cases--extra-counted-row), [cases--format-qaplib-short](cases/1.0/spec-examples/cases--format-qaplib-short) |
| `E-INPUT-SENTINEL` | input | [errors--error-input-sentinel](cases/1.0/spec-examples/errors--error-input-sentinel), [cases--bigint-sentinel-missing](cases/1.0/spec-examples/cases--bigint-sentinel-missing), [cases--sentinel-required](cases/1.0/spec-examples/cases--sentinel-required) |
| `E-TRAILING-INPUT` | input | [errors--error-trailing-input](cases/1.0/spec-examples/errors--error-trailing-input), [lexical-2](cases/1.0/carried/input/lexical-2), [trailing-word-nul](cases/1.0/carried/pinned/trailing-word-nul) |
| `E-STRUCTURE-TERMINATOR` | structure | [errors--error-structure-terminator](cases/1.0/spec-examples/errors--error-structure-terminator), [instances-10](cases/1.0/carried/params-instances/instances-10), [sections-11](cases/1.0/carried/structure/sections-11) |
| `E-STRUCTURE-UNKNOWN` | structure | [errors--error-structure-unknown](cases/1.0/spec-examples/errors--error-structure-unknown), [sections-10](cases/1.0/carried/structure/sections-10), [sections-3](cases/1.0/carried/structure/sections-3) |
| `E-STRUCTURE-MISSING` | structure | [errors--error-structure-missing](cases/1.0/spec-examples/errors--error-structure-missing), [catalog-missing-order-a](cases/1.0/carried/pinned/catalog-missing-order-a), [catalog-missing-order-b](cases/1.0/carried/pinned/catalog-missing-order-b) |
| `E-STRUCTURE-REPEATED` | structure | [errors--error-structure-repeated](cases/1.0/spec-examples/errors--error-structure-repeated), [skipped-instances-15](cases/1.0/carried/params-instances/skipped-instances-15), [skipped-instances-16](cases/1.0/carried/params-instances/skipped-instances-16) |
| `E-STRUCTURE-ORDER` | structure | [errors--error-structure-order](cases/1.0/spec-examples/errors--error-structure-order), [cases--matrix-before-dimension](cases/1.0/spec-examples/cases--matrix-before-dimension), [cases--section-order](cases/1.0/spec-examples/cases--section-order) |
| `E-STRUCTURE-KEY` | structure | [errors--error-structure-key](cases/1.0/spec-examples/errors--error-structure-key), [repeat-2](cases/1.0/carried/structure/repeat-2), [cases--keyed-duplicate-first](cases/1.0/spec-examples/cases--keyed-duplicate-first) |
| `E-NO-PROGRESS` | structure | [errors--error-no-progress](cases/1.0/spec-examples/errors--error-no-progress), [instances-14](cases/1.0/carried/params-instances/instances-14), [progress-1](cases/1.0/carried/structure/progress-1) |
| `E-EVAL-COUNT` | evaluation | [errors--error-eval-count](cases/1.0/spec-examples/errors--error-eval-count), [order-dimension-before-layout](cases/1.0/carried/pinned/order-dimension-before-layout) |
| `E-EVAL-INDEX` | evaluation | [errors--error-eval-index](cases/1.0/spec-examples/errors--error-eval-index), [expressions-3](cases/1.0/carried/expressions/expressions-3), [expressions-4](cases/1.0/carried/expressions/expressions-4) |
| `E-EVAL-ABSENT` | evaluation | [errors--error-eval-absent](cases/1.0/spec-examples/errors--error-eval-absent), [cases--incomplete-instance-count](cases/1.0/spec-examples/cases--incomplete-instance-count), [cases--sparse-absent-demand](cases/1.0/spec-examples/cases--sparse-absent-demand) |
| `E-EVAL-DIVISION` | evaluation | [errors--error-eval-division](cases/1.0/spec-examples/errors--error-eval-division), [control-4](cases/1.0/carried/expressions/control-4), [order-left-before-right](cases/1.0/carried/pinned/order-left-before-right) |
| `E-EVAL-OVERFLOW` | evaluation | [errors--error-eval-overflow](cases/1.0/spec-examples/errors--error-eval-overflow), [count-overflow](cases/1.0/rules/reading/count-overflow), [arithmetic-5](cases/1.0/carried/expressions/arithmetic-5) |
| `E-EVAL-NONFINITE` | evaluation | [errors--error-eval-nonfinite](cases/1.0/spec-examples/errors--error-eval-nonfinite) |
| `E-EVAL-EMPTY` | evaluation | [errors--error-eval-empty](cases/1.0/spec-examples/errors--error-eval-empty), [cases--unguarded-empty-min](cases/1.0/spec-examples/cases--unguarded-empty-min), [cases--unguarded-local-after-rejection](cases/1.0/spec-examples/cases--unguarded-local-after-rejection) |
| `E-EVAL-LAYOUT` | evaluation | [errors--error-eval-layout](cases/1.0/spec-examples/errors--error-eval-layout) |
| `E-CHECK-FAILED` | check | [errors--error-check-failed](cases/1.0/spec-examples/errors--error-check-failed), [comprehensions-1](cases/1.0/carried/expressions/comprehensions-1), [control-3](cases/1.0/carried/expressions/control-3) |
| `E-EXPORT-SCHEMA` | export | [errors--error-export-schema](cases/1.0/spec-examples/errors--error-export-schema) |
| `E-EXPORT-NAME` | export | [errors--error-export-name](cases/1.0/spec-examples/errors--error-export-name), [output-2](cases/1.0/carried/dzn/output-2), [dzn-keyword-set](cases/1.0/carried/pinned/dzn-keyword-set) |
| `E-EXPORT-VALUE` | export | [errors--error-export-value](cases/1.0/spec-examples/errors--error-export-value), [dzn-nul-order](cases/1.0/rules/data/dzn-nul-order) |
