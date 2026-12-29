package dev.gecode.iris.build;

/** A reader of the characters of a line, {@code chars}, as an array of strings. */
public final class Chars extends Reader<ValueKind.Text> {
  Chars(String text) {
    super((block, place, site) -> block.text(text));
  }

  /**
   * {@return a reader of each character's position in the alphabet instead, {@code as indices from
   * base}}
   *
   * @param base the position of the first character of the alphabet
   */
  public Reader<ValueKind.Int> asIndicesFrom(long base) {
    return new Reader<>((block, place, site) -> {
      body.write(block, place, site);
      block.text(" as indices from " + base);
    });
  }
}
