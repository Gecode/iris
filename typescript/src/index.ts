// The runtime-neutral public API, and the gecode-iris/manual entry point.
// The other entry points load the WebAssembly module before re-exporting it.
export { languageVersion } from "./backend.js";
export { initialize, type ModuleSource } from "./loading.js";
export {
  Spec,
  type Library,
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
export { IrisError, IrisInternalError, type Span, type Witness } from "./errors.js";
export type { CallSite } from "./call-sites.js";
export type { BigIntViewOf, Handle, HandleDepth, HandleValue, Presence, ViewOf } from "./handle.js";
