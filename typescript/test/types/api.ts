// Type tests for the published declarations, checked by `npm run test:types`
// and never run. Each @ts-expect-error line must report an error.
import {
  ArrayView,
  Catalog,
  Column,
  Data,
  fields,
  Instances,
  initialize,
  IrisError,
  IrisInternalError,
  Library,
  MatrixView,
  narrow,
  NarrowingError,
  RecordView,
  ResourceStop,
  schemaJSON,
  schemaOf,
  Spec,
  tag,
  toPlain,
  type BigIntRecordValue,
  type ErrorClass,
  type LibraryValue,
  type NarrowTarget,
  type RecordSchema,
  type Schema,
  type StopReason,
  type ViewValue,
  type BigIntValue,
  type CatalogEntry,
  type InstanceKey,
  type ModuleSource,
  type Params,
  type Path,
  type RecordValue,
  type Selector,
  type Span,
  type Value,
  type Handle,
  type ViewOf,
  type BigIntViewOf,
  type Witness,
} from "gecode-iris";
import { Spec as InlineSpec } from "gecode-iris/inline";
import { initialize as initializeManually, Spec as ManualSpec } from "gecode-iris/manual";

export function validUsage(input: Uint8Array): void {
  using spec = Spec.parse("n: int\nrow: [n] int\n", "row.iris");
  const pairs: Params = [["instance", "2"]];
  const data: Data = spec.read(input, "input.txt", { params: { instance: "1" } });
  const catalog: Catalog = spec.catalog("text", undefined, { params: pairs });
  const entries: CatalogEntry[] = [...catalog];
  const key: InstanceKey | null | undefined = catalog.at(0)?.key;
  const rejection: IrisError | null | undefined = catalog.at(0)?.rejection;
  const every: Instances = spec.readAll("text");
  const instances: Data[] = [...every];
  const selectors: Selector[] = [{ index: 0 }, { index: 1n }, { key: "ta001" }, { key: 7n }];
  spec.read("1 1", "input.txt", { selector: { key: 3 } });
  spec.read("1 1");
  const plainInstances: RecordValue[] = every.toJSON();
  const documents: string[] = [every.toPlainJSON(), every.toCanonicalJSON()];
  const catalogObject: RecordValue = catalog.toJSON();
  const catalogText: string = catalog.toCanonicalJSON();
  void [entries, key, rejection, instances, selectors, plainInstances, documents];
  void [catalogObject, catalogText];
  const present: boolean = data.has("row");
  const path: Path = ["jobs", 0, "steps", -1];
  const value: Value = data.get(path);
  const armTag: Value = data.get(["formula", "$tag"]);
  const exactValue: BigIntValue = data.get(["n"], { bigint: true });
  const projected: Value = data.project(["jobs", "steps", "duration"]);
  const exactProjected: BigIntValue = data.project(["jobs", "m"], { bigint: true });
  const object: RecordValue = data.toObject();
  const exactObject: BigIntRecordValue = data.toObject({ bigint: true });
  const field: Value | undefined = object["row"];
  const plain: RecordValue = data.toJSON();
  const texts: string[] = [data.toPlainJSON(), data.toCanonicalJSON()];
  const objectTag: string | undefined = object.$tag;
  const exactTag: string | undefined = exactObject.$tag;
  void [present, value, armTag, exactValue, projected, exactProjected, field, exactObject];
  void [plain, texts, objectTag, exactTag];
}

export function viewsAndColumns(data: Data): void {
  const root: RecordView = data.root;
  const field: ViewValue | undefined = root["jobs"];
  if (field instanceof ArrayView) {
    const length: number = field.length;
    const first: ViewValue | null | undefined = field.at(0);
    const copies: Value[] = field.toArray();
    const exact: BigIntValue[] = field.toArray({ bigint: true });
    const column: Column = field.column(["steps", "duration"]);
    void [length, first, copies, exact, column];
  }
  if (field instanceof MatrixView) {
    const shape: readonly [number, number] = field.shape;
    const cells: Int8Array = field.toTypedArray("int8");
    const wide: BigUint64Array = field.toTypedArray("uint64");
    const row: (bigint | number)[] | undefined = field.at(0);
    void [shape, cells, wide, row];
  }
  const column = data.column(["jobs", "steps", "duration"]);
  const values: BigInt64Array | Float64Array = column.toTypedArray();
  const small: Uint16Array = column.toTypedArray("uint16", { fill: 0 });
  const offsets: readonly Uint32Array[] = column.offsets;
  const shape: readonly number[] | null = column.shape;
  const nested: unknown[] = column.toArray({ bigint: true });
  const n: number = narrow(root, "n", "int32");
  const exact: bigint = narrow(root, ["jobs", 0, "m"], "int64");
  const target: NarrowTarget = "number";
  const names: readonly string[] = fields(root);
  const arm: string | null = tag(root);
  const schema: Schema = schemaOf(root);
  const record: RecordSchema = data.schema;
  const plain: RecordValue = toPlain(root);
  const text: string = schemaJSON(record);
  void [values, small, offsets, shape, nested, n, exact, target, names, arm, schema, plain, text];
}

export function librariesAndLimits(signal: AbortSignal): void {
  const value: LibraryValue = { type: "int", value: 2n };
  const library: Library = Library.fromConstants("Gecode", { max_int: value });
  const parsed: Library = Library.parse("library Gecode\nlet max_int = 2\n", "gecode.iris-library");
  const spec = Spec.parse("n: 0..Gecode.max_int", "n.iris", { libraries: [library, parsed] });
  const libraries: readonly Library[] = spec.libraries;
  const source: string = spec.source;
  const key: Schema | null = spec.keySchema;
  spec.read("1", "input.txt", { maxWork: 1_000, signal });
  spec.readAll("1", "input.txt", { maxWork: 2n ** 64n - 1n });
  void [libraries, source, key];
}

export async function loading(bytes: Uint8Array, response: Response): Promise<void> {
  const source: ModuleSource = new URL("https://example.com/iris_js_bg.wasm");
  await initialize(source);
  await initializeManually(fetch("/iris_js_bg.wasm"));
  await initializeManually(bytes);
  await initializeManually(response);
  const specs: Spec[] = [InlineSpec.parse("n: int"), ManualSpec.parse("n: int")];
  void specs;
}

export function errorFields(error: unknown): void {
  if (error instanceof IrisError) {
    const code: string = error.code;
    const span: Span | null = error.inputSpan ?? error.specSpan;
    const where: [string | null, number, number] | undefined =
      span === null ? undefined : [span.origin, span.line, span.column];
    const path: Path | null = error.path;
    const instance: number | null = error.instance;
    const context: readonly Witness[] = error.context;
    const text: string = error.diagnostic + error.toCanonicalJSON() + error.message;
    const document: RecordValue = error.toJSON();
    void document;
    void [code, where, path, instance, context, text];
  }
  if (error instanceof IrisError) {
    const errorClass: ErrorClass = error.errorClass;
    void errorClass;
  }
  if (error instanceof ResourceStop) {
    const reason: StopReason = error.reason;
    void reason;
  }
  if (error instanceof NarrowingError) {
    const narrowing: [Path, bigint, NarrowTarget, bigint, bigint] = [
      error.path,
      error.value,
      error.target,
      error.min,
      error.max,
    ];
    const range: RangeError = error;
    void [narrowing, range];
  }
  if (error instanceof IrisInternalError) {
    const cause: unknown = error.cause;
    const name: "IrisInternalError" = error.name;
    void [cause, name, error.message];
  }
}

export function misuse(data: Data, error: IrisError): void {
  // @ts-expect-error -- the constructor is private
  const spec = new Spec();
  // @ts-expect-error -- IrisError is never constructed by users
  const constructed = new IrisError("message");
  // @ts-expect-error -- Data comes from a read only
  const empty = new Data(new Uint8Array());
  // @ts-expect-error -- readAll selects no instance
  Spec.parse("").readAll("", "input.txt", { selector: { index: 0 } });
  // @ts-expect-error -- a selector has an index or a key
  Spec.parse("").read("", "input.txt", { selector: { name: "a" } });
  // @ts-expect-error -- spec text is a string or bytes
  Spec.parse(42);
  // @ts-expect-error -- initialize needs a source
  void initialize();
  // @ts-expect-error -- parameter values are strings
  Spec.parse("").read("", "input.txt", { params: { n: 3 } });
  // @ts-expect-error -- a path is an array, not a field name
  data.get("n");
  // @ts-expect-error -- path steps are names or indices
  data.get([true]);
  // @ts-expect-error -- a projection names fields only
  data.project(["jobs", 0]);
  // @ts-expect-error -- bigint values are not numbers
  const unsafe: number = data.get(["n"], { bigint: true });
  // @ts-expect-error -- toJSON gives a value; the texts have their own methods
  const text: string = data.toJSON();
  // @ts-expect-error -- a variant's tag is a string
  const numericTag: RecordValue = { $tag: 1 };
  // @ts-expect-error -- fields are readonly
  error.code = "E-OTHER";
  // @ts-expect-error -- paths are readonly
  error.path?.push(0);
  // @ts-expect-error -- spans are readonly
  if (error.inputSpan !== null) error.inputSpan.start = 0;
  void [spec, constructed, empty, unsafe, text, numericTag];
}

export function viewAndLibraryMisuse(data: Data): void {
  // @ts-expect-error -- views are read-only
  data.root["n"] = 3n;
  // @ts-expect-error -- views come from a read
  const view = new RecordView();
  // @ts-expect-error -- columns come from a read
  const column = new Column();
  // @ts-expect-error -- a column's path names fields only
  data.column(["jobs", 0]);
  // @ts-expect-error -- float32 is no narrowing target
  narrow(data.root, "n", "float32");
  // @ts-expect-error -- a small target gives a number
  const exact: bigint = narrow(data.root, "n", "int32");
  // @ts-expect-error -- library values are tagged with their type
  Library.fromConstants("Gecode", { max_int: 2 });
  // @ts-expect-error -- an int value is a bigint
  Library.fromConstants("Gecode", { max_int: { type: "int", value: 2 } });
  // @ts-expect-error -- libraries are Library objects, not [text, origin] pairs
  Spec.parse("", "s", { libraries: [["library Gecode\n", "gecode"]] });
  // @ts-expect-error -- a work budget is a number or a bigint
  Spec.parse("").read("", "input.txt", { maxWork: "10" });
  // @ts-expect-error -- a signal is an AbortSignal
  Spec.parse("").read("", "input.txt", { signal: true });
  // @ts-expect-error -- library constants are read-only
  Library.parse("library A\n").constants.set("x", { type: "bool", value: true });
  void [view, column, exact];
}

export function handleViews(data: Data): void {
  const durations = {
    path: ["jobs", "steps", "duration"],
    valueType: "int",
    depth: 2,
    presence: "required",
  } as const;
  const grid: number[][] = data.get(durations);
  const exactGrid: bigint[][] = data.get(durations, { bigint: true });
  const elevations: Handle<"int", 1, "maybe"> = {
    path: ["stations", "elevation"],
    valueType: "int",
    depth: 1,
    presence: "maybe",
  };
  const sparse: (number | null)[] | undefined = data.get(elevations);
  const cost: Handle<"intMatrix", 0, "required"> = {
    path: ["cost"],
    valueType: "intMatrix",
    depth: 0,
    presence: "required",
  };
  const rows: number[][] = data.get(cost);
  const formula: Handle<"record", 0, "required"> = {
    path: ["formula"],
    valueType: "record",
    depth: 0,
    presence: "required",
  };
  const arm: RecordValue = data.get(formula);
  const open: Handle<"int", null, "required"> = {
    path: ["deep"],
    valueType: "int",
    depth: null,
    presence: "required",
  };
  const anyDepth: Value = data.get(open);
  const deep: ViewOf<Handle<"bool", 8, "required">> = [[[[[[[[true]]]]]]]];
  const exactFlag: BigIntViewOf<Handle<"bool", 0, "maybe">> = undefined;
  // @ts-expect-error -- a maybe handle can give undefined
  const missing: (number | null)[] = data.get(elevations);
  // @ts-expect-error -- a required handle gives no null positions
  const holes: (number | null)[][] = data.get({ ...durations, presence: "maybe" });
  // @ts-expect-error -- a handle has a path, not a name
  data.get({ name: "n", valueType: "int", depth: 0, presence: "required" });
  // @ts-expect-error -- num is no value type
  const num: Handle<"num", 0, "required"> = {
    path: ["n"],
    valueType: "num",
    depth: 0,
    presence: "required",
  };
  void [grid, exactGrid, sparse, rows, arm, anyDepth, deep, exactFlag, missing, holes, num];
}
