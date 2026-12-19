// The result schema of a reader spec, as the Specification's data chapter
// describes it, and its canonical JSON text.

/**
 * The schema of a value. An `int` with `places` holds exact decimals in
 * units of `10 ** -places`; `places` is `null` for a plain int. A `matrix`
 * holds int, decimal, float or bigint cells. A `variant` is one of its
 * tagged arms, each a record.
 */
export type Schema =
  | { readonly kind: "int"; readonly places: number | null }
  | { readonly kind: "bigint" | "float" | "bool" | "string" }
  | { readonly kind: "optional" | "array" | "matrix"; readonly element: Schema }
  | RecordSchema
  | VariantSchema;

/** A record: its fields, as name and schema, in declaration order. */
export interface RecordSchema {
  readonly kind: "record";
  readonly fields: readonly (readonly [name: string, schema: Schema])[];
}

/** A variant: its arms, as tag and record schema, in declaration order. */
export interface VariantSchema {
  readonly kind: "variant";
  readonly arms: readonly (readonly [tag: string, record: RecordSchema])[];
}

/** The canonical JSON text of `schema`, as the `schema` member of a data document. */
export function schemaJSON(schema: Schema): string {
  const parts: string[] = [];
  writeSchema(schema, parts);
  return parts.join("");
}

/** Appends the canonical JSON of `schema`. The recursion is as deep as the schema. */
function writeSchema(schema: Schema, parts: string[]): void {
  switch (schema.kind) {
    case "int":
      parts.push(schema.places === null ? '"int"' : `{"type":"int","places":${schema.places}}`);
      return;
    case "bigint":
    case "float":
    case "bool":
    case "string":
      parts.push(`"${schema.kind}"`);
      return;
    case "optional":
    case "array":
    case "matrix":
      parts.push(`{"${schema.kind}":`);
      writeSchema(schema.element, parts);
      parts.push("}");
      return;
    case "record":
      parts.push('{"record":');
      writeNamed(schema.fields, parts);
      parts.push("}");
      return;
    case "variant":
      parts.push('{"variant":');
      writeNamed(schema.arms, parts);
      parts.push("}");
      return;
  }
}

/** Appends `[[name, schema], ...]`. */
function writeNamed(named: readonly (readonly [string, Schema])[], parts: string[]): void {
  parts.push("[");
  named.forEach(([name, schema], index) => {
    parts.push(`${index === 0 ? "" : ","}[${JSON.stringify(name)},`);
    writeSchema(schema, parts);
    parts.push("]");
  });
  parts.push("]");
}
