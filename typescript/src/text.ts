// Checks of text that the package encodes as UTF-8 for the WebAssembly module.

export const utf8: TextEncoder = new TextEncoder();

/** The UTF-8 bytes of `source`, or `source` itself when it is bytes already. */
export function toBytes(source: string | Uint8Array, name: string): Uint8Array {
  if (source instanceof Uint8Array) {
    return source;
  }
  return utf8.encode(checkedText(source, name));
}

/** Rejects lone surrogates, which UTF-8 would otherwise replace with U+FFFD. */
export function checkedText(text: unknown, name: string): string {
  if (typeof text !== "string") {
    throw new TypeError(`${name} must be a string`);
  }
  if (!text.isWellFormed()) {
    throw new TypeError(`${name} is not well-formed Unicode`);
  }
  return text;
}
