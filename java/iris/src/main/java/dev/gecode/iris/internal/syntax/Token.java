package dev.gecode.iris.internal.syntax;

import org.jspecify.annotations.Nullable;

/**
 * A token of a reader spec.
 *
 * @param kind what the token is
 * @param start the offset of its first byte
 * @param end the offset after its last byte; a line break token covers only its first break
 * @param text the spelling of a word or number, the decoded value of a string, and otherwise null
 */
record Token(Kind kind, int start, int end, @Nullable String text) {
  /** The kinds of token, with the spelling of each fixed one. */
  enum Kind {
    WORD("name"),
    INT("integer"),
    BIG("big integer"),
    FLOAT("float"),
    STRING("string"),
    NEWLINE("line break"),
    COLON(":"),
    EQUALS("="),
    COMMA(","),
    OPEN_BRACE("{"),
    CLOSE_BRACE("}"),
    OPEN_BRACKET("["),
    CLOSE_BRACKET("]"),
    OPEN_PAREN("("),
    CLOSE_PAREN(")"),
    DOT("."),
    RANGE(".."),
    RANGE_BELOW("..<"),
    EQUAL("=="),
    NOT_EQUAL("!="),
    LESS("<"),
    GREATER(">"),
    LESS_EQUAL("<="),
    GREATER_EQUAL(">="),
    PLUS("+"),
    MINUS("-"),
    STAR("*"),
    SLASH("/"),
    PERCENT("%"),
    BANG("!"),
    AND("&&"),
    OR("||"),
    BAR("|"),
    ARROW("=>"),
    /** The end of the reader spec. */
    END("end of the reader spec");

    private final String spelling;

    Kind(String spelling) {
      this.spelling = spelling;
    }

    /** {@return the spelling of a fixed token, or a description of a variable one} */
    String spelling() {
      return spelling;
    }
  }

  /** {@return the region of the token} */
  Region region() {
    return new Region(start, end);
  }

  /** Returns whether the token is the word {@code word}. */
  boolean isWord(String word) {
    return kind == Kind.WORD && word.equals(text);
  }

  /** {@return how an error names the token: its text, or a description of its kind} */
  String shown() {
    return switch (kind) {
      case WORD, INT, BIG, FLOAT -> "'" + value() + "'";
      case STRING, NEWLINE, END -> kind.spelling();
      default -> "'" + kind.spelling() + "'";
    };
  }

  /** {@return the text of a word, number or string token} */
  String value() {
    if (text == null) {
      throw new IllegalStateException(kind + " has no text");
    }
    return text;
  }
}
