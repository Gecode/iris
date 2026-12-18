package dev.gecode.iris.internal.syntax;

/**
 * A half-open range of bytes in a reader spec.
 *
 * @param start the offset of the first byte
 * @param end the offset after the last byte
 */
public record Region(int start, int end) {
  /** Returns the region from the start of {@code first} to the end of {@code last}. */
  public static Region across(Region first, Region last) {
    return new Region(first.start, last.end);
  }
}
