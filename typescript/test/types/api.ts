// Type tests for the published declarations, checked by `npm run test:types`
// and never run. Each @ts-expect-error line must report an error.
import {
  Catalog,
  Data,
  Instances,
  initialize,
  IrisError,
  IrisInternalError,
  Spec,
  type BigIntRecordValue,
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
  void [entries, key, rejection, instances, selectors, every.toJSON(), catalog.toJSON()];
  const present: boolean = data.has("row");
  const path: Path = ["jobs", 0, "steps", -1];
  const value: Value = data.get(path);
  const tag: Value = data.get(["formula", "$tag"]);
  const exactValue: BigIntValue = data.get(["n"], { bigint: true });
  const projected: Value = data.project(["jobs", "steps", "duration"]);
  const exactProjected: BigIntValue = data.project(["jobs", "m"], { bigint: true });
  const object: RecordValue = data.toObject();
  const exactObject: BigIntRecordValue = data.toObject({ bigint: true });
  const field: Value | undefined = object["row"];
  const json: string = data.toJSON();
  void [present, value, tag, exactValue, projected, exactProjected, field, exactObject, json];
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
    const text: string = error.diagnostic + error.toJSON() + error.message;
    void [code, where, path, instance, context, text];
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
  const narrow: number = data.get(["n"], { bigint: true });
  // @ts-expect-error -- fields are readonly
  error.code = "E-OTHER";
  // @ts-expect-error -- paths are readonly
  error.path?.push(0);
  // @ts-expect-error -- spans are readonly
  if (error.inputSpan !== null) error.inputSpan.start = 0;
  void [spec, constructed, empty, narrow];
}
