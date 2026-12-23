// The spelling of literals and names in Iris text.

/**
 * `text` as a string literal. Control characters, which a string cannot
 * hold raw, become escapes.
 */
export function quoted(text: string): string {
  let literal = '"';
  for (const character of text) {
    const code = character.codePointAt(0) ?? 0;
    literal += ESCAPES[character] ?? (code < 0x20 ? `\\u{${code.toString(16)}}` : character);
  }
  return `${literal}"`;
}

const ESCAPES: Readonly<Record<string, string>> = {
  '"': '\\"',
  "\\": "\\\\",
  "\n": "\\n",
  "\r": "\\r",
  "\t": "\\t",
};

/**
 * The magnitude of a float as an Iris literal, or `null` when the float is
 * not finite: the shortest spelling that reads back as the same float, with
 * a point or an exponent, as Rust's reference builder writes it (`1.0`,
 * `0.5`, `1e300`, `1.5e-7`). Magnitudes from 1e-4 up to 1e16 use a point.
 */
export function floatMagnitude(value: number): string | null {
  if (!Number.isFinite(value)) {
    return null;
  }
  const magnitude = Math.abs(value);
  // toExponential without digits gives the shortest round-trip digits.
  const [mantissa = "0", exponentText = "0"] = magnitude.toExponential().split("e");
  const exponent = Number(exponentText);
  const digits = mantissa.replace(".", "");
  if (magnitude !== 0 && (magnitude < 1e-4 || magnitude >= 1e16)) {
    const fraction = digits.slice(1);
    return `${digits.slice(0, 1)}${fraction === "" ? "" : `.${fraction}`}e${exponent}`;
  }
  if (exponent < 0) {
    return `0.${"0".repeat(-exponent - 1)}${digits}`;
  }
  const whole = digits.slice(0, exponent + 1).padEnd(exponent + 1, "0");
  const fraction = digits.slice(exponent + 1);
  return `${whole}.${fraction === "" ? "0" : fraction}`;
}

const NAME = /^[A-Za-z_][A-Za-z0-9_]*$/u;

/** Whether `name` is an Iris name other than `_`. */
export function isName(name: string): boolean {
  return NAME.test(name) && name !== "_";
}

/** Why `name` cannot be printed where a name is required, if it cannot: it is not an identifier, or it is `_`. */
export function nameProblem(name: string): string | null {
  return typeof name === "string" && isName(name)
    ? null
    : `${JSON.stringify(name)} is not a name; names are identifiers other than \`_\``;
}

/** The length of `text` in UTF-8 bytes. */
export function utf8Length(text: string): number {
  let length = 0;
  for (const character of text) {
    const code = character.codePointAt(0) ?? 0;
    length += code < 0x80 ? 1 : code < 0x800 ? 2 : code < 0x10000 ? 3 : 4;
  }
  return length;
}
