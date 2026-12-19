// The runtime-neutral public API, and the gecode-iris/manual entry point.
// The other entry points load the WebAssembly module before re-exporting it.
export { languageVersion } from "./backend.js";
export { initialize, type ModuleSource } from "./loading.js";
export {
  Spec,
  type Params,
  type ParseOptions,
  type ReadOptions,
  type SelectOptions,
  type Selector,
} from "./spec.js";
export { Catalog, Instances, type CatalogEntry, type InstanceKey } from "./instances.js";
export {
  Data,
  type BigIntRecordValue,
  type BigIntValue,
  type Path,
  type PathStep,
  type RecordValue,
  type Value,
  type ValueOptions,
} from "./data.js";
export { Library, type LibraryConstants, type LibraryValue } from "./library.js";
export { schemaJSON, type RecordSchema, type Schema, type VariantSchema } from "./schema.js";
export {
  ArrayView,
  MatrixView,
  RecordView,
  fields,
  narrow,
  schemaOf,
  tag,
  toPlain,
  type View,
  type ViewValue,
} from "./view.js";
export { Column, type ColumnKind, type ColumnValues, type TypedArrayOptions } from "./column.js";
export type { BigIntTarget, NarrowTarget, TypedArrays } from "./narrowing.js";
export {
  IrisError,
  IrisInternalError,
  NarrowingError,
  ResourceStop,
  type ErrorClass,
  type Span,
  type StopReason,
  type Witness,
} from "./errors.js";
export type { CallSite } from "./call-sites.js";
export type { BigIntViewOf, Handle, HandleDepth, HandleValue, Presence, ViewOf } from "./handle.js";
