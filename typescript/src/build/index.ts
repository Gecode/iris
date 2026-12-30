// The spec builder: builds Iris 1.0 reader specs in TypeScript, with typed
// handles to their fields. The entry points under build/ load the module as
// the package's own entry points do, then export this.
//
// A SpecBuilder records statements that read like the text they print:
// `b.field("jobs").each(n).line().block((job) => ...)` is
// `jobs: [n] line { ... }`. Each field statement returns a Field handle
// whose type says how `data.get` returns it: its value type, the number of
// arrays its path crosses and whether it can be absent. Expressions are
// typed by their value type, so an int is never compared with a string.
// `build()` prints the text, checks it with `Spec.parse` and maps any
// failure to the call site of the statement that caused it.
export { BuildError, type BuildErrorKind } from "./error.js";
export {
  big,
  Binder,
  ceil,
  distinct,
  Expr,
  flatten,
  floatLit,
  floor,
  intLit,
  library,
  lit,
  max,
  min,
  name,
  Operable,
  over,
  Over,
  present,
  round,
  size,
  sum,
  type Additive,
  type Equatable,
  type Expression,
  type ExprOf,
  type ExprType,
  type Fields,
  type Integral,
  type Literal,
  type Logical,
  type Multiplicative,
  type Operand,
  type Ordered,
} from "./expr.js";
export { Field, Index, Local, Param } from "./field.js";
export { discardCapture, p, Part, Pattern, pattern, type PatternPart } from "./pattern.js";
export {
  bigint,
  bigintRange,
  chars,
  Chars,
  charsOf,
  decimal,
  Decimal,
  float,
  floatRange,
  int,
  layouts,
  matrix,
  MatrixReader,
  NamedReader,
  oneOf,
  range,
  Range,
  raw,
  Read,
  Reader,
  rest,
  Scalar,
  ty,
  word,
  type MatrixOf,
  type Next,
  type Out,
  type Packing,
  type Raise,
  type Target,
} from "./reader.js";
export {
  Arm,
  Arms,
  Choice,
  DiscardArm,
  eof,
  InstanceBlock,
  KeyedArm,
  KeyedDiscardArm,
  Scope,
  spec,
  SpecBuilder,
  until,
  Until,
  type BuildOptions,
  type ComputedShape,
  type SectionsOptions,
} from "./scope.js";
export { trackCaller } from "./site.js";
export type { CallSite } from "../call-sites.js";
export type {
  BigIntViewOf,
  Handle,
  HandleDepth,
  HandleValue,
  Presence,
  ViewOf,
} from "../handle.js";
