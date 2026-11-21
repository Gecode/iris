import { formats } from '../generated/formats';
export { formats };

export type ReadResult =
  | { kind: 'success'; json: string; dzn: string; summary: string }
  | { kind: 'error'; json: string; diagnostic: string };
export interface FormatCase {
  id: string;
  title: string;
  /** A catalog case shows `iris list`, without a JSON command or a playground link. */
  operation: 'read' | 'catalog';
  input: { path: string; text: string };
  params: readonly { name: string; value: string }[];
  commands: { readJson: string | null; readDzn: string; readSummary: string; errorJson: string | null };
  result: ReadResult;
  catalog: { command: string; text: string; dznCommand: string; dzn: string } | null;
  downloads: Readonly<Record<string, string>>;
}
export interface Format {
  id: string;
  slug: string;
  title: string;
  description: string;
  spec: { path: string; text: string };
  readme: { path: string; text: string; html: string };
  /** The pinned Gecode source of a copied reader spec, or null for one written for this repository. */
  provenance: { url: string; commit: string } | null;
  homeCase: string | null;
  cases: readonly FormatCase[];
}
export function formatBySlug(slug: string): Format {
  const format = formats.find(format => format.slug === slug);
  if (!format) throw new Error(`Unknown format: ${slug}`);
  return format;
}
export function caseById(format: Format, id: string): FormatCase {
  const example = format.cases.find(example => example.id === id);
  if (!example) throw new Error(`Unknown case: ${format.id}/${id}`);
  return example;
}
