package dev.gecode.iris.internal.syntax;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.internal.syntax.Token.Kind;
import java.util.ArrayList;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * Splits a reader spec into tokens by the terminals of {@code spec/1.0/grammar.lark}.
 *
 * <p>Spaces, tabs and comments separate tokens. A run of line breaks, with the padding and comments
 * between them, is one line break token; one that reaches the end of the reader spec is dropped, so
 * that a construct left open there is reported at the end. The first lexical error ends the tokens
 * with a {@link Kind#FAILURE} token, which the parser reports only if no syntax error comes first.
 */
final class Lexer {
  private final Text spec;
  private final byte[] bytes;
  private final List<Token> tokens = new ArrayList<>();
  private int offset;

  private Lexer(Text spec) {
    this.spec = spec;
    this.bytes = spec.bytes();
  }

  /**
   * The tokens of a reader spec and the lexical error that ends them, if any.
   *
   * @param tokens the tokens, ending with an {@link Kind#END} or a {@link Kind#FAILURE} token
   * @param failure the lexical error at the failure token, or null
   */
  record Lexed(List<Token> tokens, @Nullable IrisException failure) {}

  /** Returns the tokens of {@code spec}, whose bytes are valid UTF-8. */
  static Lexed lex(Text spec) {
    return new Lexer(spec).run();
  }

  private Lexed run() {
    try {
      while (offset < bytes.length) {
        LargeStack.stopIfInterrupted();
        next();
      }
    } catch (LexFailure failure) {
      tokens.add(new Token(Kind.FAILURE, failure.region.start(), failure.region.end(), null));
      return new Lexed(
          List.copyOf(tokens), spec.sourceError(failure.code, failure.reason, failure.region));
    }
    if (!tokens.isEmpty() && tokens.getLast().kind() == Kind.NEWLINE) {
      tokens.removeLast();
    }
    tokens.add(new Token(Kind.END, bytes.length, bytes.length, null));
    return new Lexed(List.copyOf(tokens), null);
  }

  /** A lexical error, which ends the tokens. */
  private static final class LexFailure extends RuntimeException {
    private static final long serialVersionUID = 1L;

    @SuppressWarnings("serial")
    private final ErrorCode code;

    private final String reason;

    @SuppressWarnings("serial")
    private final Region region;

    LexFailure(ErrorCode code, String reason, Region region) {
      super(reason, null, false, false);
      this.code = code;
      this.reason = reason;
      this.region = region;
    }
  }

  private void next() {
    int start = offset;
    int c = bytes[offset] & 0xff;
    switch (c) {
      case ' ', '\t' -> offset++;
      case '#' -> skipComment();
      case '\n' -> lineBreaks();
      case '\r' -> {
        if (at(offset + 1) == '\n') {
          lineBreaks();
        } else {
          throw character(start, start + 1);
        }
      }
      case '"' -> string();
      default -> {
        if (isDigit(c)) {
          number();
        } else if (isNameStart(c)) {
          while (offset < bytes.length && isNameCharacter(bytes[offset] & 0xff)) {
            offset++;
          }
          add(Kind.WORD, start, offset, text(start, offset));
        } else {
          punctuation();
        }
      }
    }
  }

  private void add(Kind kind, int start, int end, @Nullable String text) {
    tokens.add(new Token(kind, start, end, text));
  }

  /** Returns the byte at {@code at}, or -1 past the end. */
  private int at(int at) {
    return at < bytes.length ? bytes[at] & 0xff : -1;
  }

  private String text(int start, int end) {
    return new String(bytes, start, end - start, java.nio.charset.StandardCharsets.UTF_8);
  }

  /**
   * Skips a comment up to its line break. NUL, a vertical tab or a form feed cannot occur in a
   * reader spec, comments included.
   */
  private void skipComment() {
    while (offset < bytes.length && bytes[offset] != '\n' && bytes[offset] != '\r') {
      if (bytes[offset] == 0 || bytes[offset] == 0x0b || bytes[offset] == '\f') {
        throw character(offset, offset + 1);
      }
      offset++;
    }
  }

  /** Scans a run of line breaks with the padding and comments between them. */
  private void lineBreaks() {
    int start = offset;
    int firstEnd = bytes[offset] == '\r' ? offset + 2 : offset + 1;
    while (true) {
      if (at(offset) == '\n') {
        offset++;
      } else if (at(offset) == '\r' && at(offset + 1) == '\n') {
        offset += 2;
      } else {
        break;
      }
      while (at(offset) == ' ' || at(offset) == '\t') {
        offset++;
      }
      if (at(offset) == '#') {
        skipComment();
      }
    }
    add(Kind.NEWLINE, start, firstEnd, null);
  }

  private void number() {
    int start = offset;
    while (isDigit(at(offset))) {
      offset++;
    }
    if (at(offset) == 'n') {
      offset++;
      add(Kind.BIG, start, offset, text(start, offset));
      return;
    }
    boolean isFloat = false;
    if (at(offset) == '.' && isDigit(at(offset + 1))) {
      offset++;
      while (isDigit(at(offset))) {
        offset++;
      }
      isFloat = true;
    }
    int exponent = exponentEnd(offset);
    if (exponent > offset) {
      offset = exponent;
      isFloat = true;
    }
    add(isFloat ? Kind.FLOAT : Kind.INT, start, offset, text(start, offset));
  }

  /** Returns the end of an exponent {@code [eE][+-]?[0-9]+} at {@code at}, or {@code at}. */
  private int exponentEnd(int at) {
    if (at(at) != 'e' && at(at) != 'E') {
      return at;
    }
    int digits = at(at + 1) == '+' || at(at + 1) == '-' ? at + 2 : at + 1;
    if (!isDigit(at(digits))) {
      return at;
    }
    int end = digits;
    while (isDigit(at(end))) {
      end++;
    }
    return end;
  }

  private void punctuation() {
    int start = offset;
    for (Kind kind : MULTI_BYTE) {
      String spelling = kind.spelling();
      if (startsWith(spelling)) {
        offset += spelling.length();
        add(kind, start, offset, null);
        return;
      }
    }
    Kind kind =
        switch (bytes[offset]) {
          case ':' -> Kind.COLON;
          case '=' -> Kind.EQUALS;
          case ',' -> Kind.COMMA;
          case '{' -> Kind.OPEN_BRACE;
          case '}' -> Kind.CLOSE_BRACE;
          case '[' -> Kind.OPEN_BRACKET;
          case ']' -> Kind.CLOSE_BRACKET;
          case '(' -> Kind.OPEN_PAREN;
          case ')' -> Kind.CLOSE_PAREN;
          case '.' -> Kind.DOT;
          case '<' -> Kind.LESS;
          case '>' -> Kind.GREATER;
          case '+' -> Kind.PLUS;
          case '-' -> Kind.MINUS;
          case '*' -> Kind.STAR;
          case '/' -> Kind.SLASH;
          case '%' -> Kind.PERCENT;
          case '!' -> Kind.BANG;
          case '|' -> Kind.BAR;
          default -> null;
        };
    if (kind == null) {
      throw character(start, start + Utf8.sequenceLength(bytes, start, bytes.length));
    }
    offset++;
    add(kind, start, offset, null);
  }

  /** The tokens of more than one byte, longest first where one starts another. */
  private static final List<Kind> MULTI_BYTE =
      List.of(
          Kind.RANGE_BELOW,
          Kind.RANGE,
          Kind.EQUAL,
          Kind.NOT_EQUAL,
          Kind.LESS_EQUAL,
          Kind.GREATER_EQUAL,
          Kind.AND,
          Kind.OR,
          Kind.ARROW);

  private boolean startsWith(String spelling) {
    if (offset + spelling.length() > bytes.length) {
      return false;
    }
    for (int k = 0; k < spelling.length(); k++) {
      if (bytes[offset + k] != spelling.charAt(k)) {
        return false;
      }
    }
    return true;
  }

  /**
   * Scans a string literal and decodes its escapes. An invalid escape or character fails from the
   * opening quote through it; an unclosed string fails from the opening quote to the end.
   */
  private void string() {
    int start = offset;
    offset++;
    StringBuilder value = new StringBuilder();
    while (true) {
      int c = at(offset);
      if (c == '"') {
        offset++;
        add(Kind.STRING, start, offset, value.toString());
        return;
      }
      if (c == -1 || c == '\n' || (c == '\r' && at(offset + 1) == '\n')) {
        throw new LexFailure(
            ErrorCode.E_SOURCE_STRING, "unterminated string", new Region(start, bytes.length));
      }
      if (c == 0) {
        throw character(offset, offset + 1);
      }
      if (c < 0x20) {
        throw new LexFailure(
            ErrorCode.E_SOURCE_STRING,
            "control character in a string; use \\n, \\r, \\t or \\u{...}",
            new Region(start, offset + 1));
      }
      if (c == '\\') {
        escape(start, value);
      } else {
        int length = Utf8.sequenceLength(bytes, offset, bytes.length);
        value.append(text(offset, offset + length));
        offset += length;
      }
    }
  }

  /** Decodes the escape at the backslash at {@code offset} of the string from {@code start}. */
  private void escape(int start, StringBuilder value) {
    int c = at(offset + 1);
    switch (c) {
      case 'n' -> value.append('\n');
      case 'r' -> value.append('\r');
      case 't' -> value.append('\t');
      case '\\' -> value.append('\\');
      case '"' -> value.append('"');
      case 'u' -> {
        unicodeEscape(start, value);
        return;
      }
      default -> {
        if (c == -1 || c == '\n' || c == '\r') {
          throw new LexFailure(
              ErrorCode.E_SOURCE_STRING, "unterminated string", new Region(start, bytes.length));
        }
        throw badEscape(start, offset + 1 + Utf8.sequenceLength(bytes, offset + 1, bytes.length));
      }
    }
    offset += 2;
  }

  /** Decodes {@code \\u{h...}}: one to six hex digits naming a Unicode scalar value. */
  private void unicodeEscape(int start, StringBuilder value) {
    int brace = offset + 2;
    if (at(brace) != '{') {
      throw badEscape(start, brace);
    }
    int end = brace + 1;
    while (isHexDigit(at(end))) {
      end++;
    }
    if (at(end) != '}') {
      int c = at(end);
      throw badEscape(start, c == -1 || c == '"' || c == '\n' || c == '\r' ? end : end + 1);
    }
    int digits = end - brace - 1;
    int scalar = digits >= 1 && digits <= 6 ? Integer.parseInt(text(brace + 1, end), 16) : -1;
    if (scalar < 0 || scalar > 0x10ffff || (scalar >= 0xd800 && scalar <= 0xdfff)) {
      throw badEscape(start, end + 1);
    }
    value.appendCodePoint(scalar);
    offset = end + 1;
  }

  private LexFailure badEscape(int start, int end) {
    return new LexFailure(
        ErrorCode.E_SOURCE_STRING,
        "invalid escape in a string; use \\n, \\r, \\t, \\\\, \\\" or \\u{...} for one Unicode"
            + " scalar value",
        new Region(start, end));
  }

  private LexFailure character(int start, int end) {
    String shown =
        bytes[start] == 0
            ? "NUL"
            : bytes[start] == '\r' ? "a lone carriage return" : "'" + text(start, end) + "'";
    return new LexFailure(
        ErrorCode.E_SOURCE_CHARACTER, "unexpected character " + shown, new Region(start, end));
  }

  private static boolean isDigit(int c) {
    return c >= '0' && c <= '9';
  }

  private static boolean isHexDigit(int c) {
    return isDigit(c) || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F');
  }

  private static boolean isNameStart(int c) {
    return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '_';
  }

  private static boolean isNameCharacter(int c) {
    return isNameStart(c) || isDigit(c);
  }
}
