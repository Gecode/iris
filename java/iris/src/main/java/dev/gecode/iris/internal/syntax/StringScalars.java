package dev.gecode.iris.internal.syntax;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/** Splits a string literal into its Unicode scalars, each with the region that spells it. */
final class StringScalars {
  private StringScalars() {}

  /**
   * Returns the scalars that the string token {@code string} of {@code spec} decodes to, in order.
   * The region of a scalar is its escape, or the scalar itself, inside the quotes.
   */
  static List<Ast.Literal> of(Text spec, Token string) {
    byte[] bytes = spec.bytes();
    List<Ast.Literal> scalars = new ArrayList<>();
    int at = string.start() + 1;
    int end = string.end() - 1;
    while (at < end) {
      int next;
      String value;
      if (bytes[at] != '\\') {
        next = at + Utf8.sequenceLength(bytes, at, end);
        value = new String(bytes, at, next - at, StandardCharsets.UTF_8);
      } else if (bytes[at + 1] == 'u') {
        int close = at + 3;
        while (bytes[close] != '}') {
          close++;
        }
        String digits = new String(bytes, at + 3, close - at - 3, StandardCharsets.US_ASCII);
        value = Character.toString(Integer.parseInt(digits, 16));
        next = close + 1;
      } else {
        value =
            switch (bytes[at + 1]) {
              case 'n' -> "\n";
              case 'r' -> "\r";
              case 't' -> "\t";
              default -> String.valueOf((char) bytes[at + 1]);
            };
        next = at + 2;
      }
      scalars.add(new Ast.Literal(value, new Region(at, next)));
      at = next;
    }
    return List.copyOf(scalars);
  }
}
