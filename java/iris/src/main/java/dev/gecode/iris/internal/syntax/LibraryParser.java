package dev.gecode.iris.internal.syntax;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.internal.syntax.Token.Kind;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * Parses a library declaration: the line {@code library NAME} and constants {@code let NAME =
 * literal}, with the same tokens and separators as a reader spec. A constant stays on one line.
 *
 * <p>Any text that is no declaration is a syntax error of the library, invalid characters and
 * strings included. A constant with a reserved or repeated name or a literal that is not
 * representable is reported only once the whole declaration has parsed.
 */
public final class LibraryParser {
  private final Text text;
  private final List<Token> tokens;
  private int position;

  /** The first error in a constant, which a syntax error anywhere comes before. */
  private @Nullable IrisException deferred;

  private LibraryParser(Text text, List<Token> tokens) {
    this.text = text;
    this.tokens = tokens;
  }

  /**
   * Parses {@code text}, whose bytes are valid UTF-8.
   *
   * @throws IrisException for the first syntax error, or else the first error in a constant
   */
  public static Declaration parse(Text text) {
    List<Token> tokens;
    try {
      tokens = Lexer.lex(text);
    } catch (IrisException e) {
      IrisError error = e.error();
      throw new IrisException(
          new IrisError(
              ErrorCode.E_LIBRARY_SYNTAX,
              error.message(),
              error.specSpan(),
              null,
              null,
              null,
              List.of()));
    }
    return new LibraryParser(text, tokens).declaration();
  }

  private Declaration declaration() {
    if (at(Kind.NEWLINE)) {
      position++;
    }
    expectWord("library");
    Ast.Name name = name();
    separator();
    List<Declaration.Constant> constants = new ArrayList<>();
    Set<String> names = new HashSet<>();
    while (!at(Kind.END)) {
      expectWord("let");
      Ast.Name constant = name();
      expect(Kind.EQUALS);
      if (constant.text().equals("_") || Names.isReserved(constant.text())) {
        defer("'" + constant.text() + "' is reserved and cannot name a constant", constant);
      } else if (!names.add(constant.text())) {
        defer("the library has a constant '" + constant.text() + "' already", constant);
      }
      constants.add(new Declaration.Constant(constant, literal()));
      if (!at(Kind.END)) {
        separator();
      }
    }
    if (deferred != null) {
      throw deferred;
    }
    return new Declaration(text, name, constants);
  }

  private void separator() {
    if (at(Kind.COMMA)) {
      position++;
      if (at(Kind.NEWLINE)) {
        position++;
      }
    } else {
      expect(Kind.NEWLINE);
    }
  }

  private Ast.Name name() {
    Token token = expect(Kind.WORD);
    return new Ast.Name(token.value(), token.region());
  }

  private Ast.Expression literal() {
    Token first = tokens.get(position);
    if (at(Kind.STRING)) {
      position++;
      return new Ast.StringLiteral(first.value(), first.region());
    }
    if (first.isWord("true") || first.isWord("false")) {
      position++;
      return new Ast.BoolLiteral(first.isWord("true"), first.region());
    }
    boolean negative = at(Kind.MINUS);
    if (negative || at(Kind.PLUS)) {
      position++;
    }
    if (!at(Kind.INT) && !at(Kind.BIG) && !at(Kind.FLOAT)) {
      throw unexpected();
    }
    Token number = tokens.get(position++);
    Region region = new Region(first.start(), number.end());
    String spelled = negative ? "-" + number.value() : number.value();
    return switch (number.kind()) {
      case INT -> new Ast.IntLiteral(checkedInt(spelled, region), region);
      case BIG -> {
        BigInteger value = BigIntegers.parse(spelled.substring(0, spelled.length() - 1));
        yield new Ast.BigLiteral(value, region);
      }
      default -> {
        double value = Double.parseDouble(spelled);
        if (Double.isInfinite(value)) {
          defer("the float literal rounds to infinity", region);
        }
        yield new Ast.FloatLiteral(spelled, value, region);
      }
    };
  }

  private long checkedInt(String spelled, Region region) {
    try {
      return Long.parseLong(spelled);
    } catch (NumberFormatException e) {
      defer("the integer literal is not a signed 64-bit integer", region);
      return 0;
    }
  }

  private void defer(String message, Ast.Name name) {
    defer(message, name.region());
  }

  private void defer(String message, Region region) {
    if (deferred == null) {
      deferred = text.sourceError(ErrorCode.E_LIBRARY_CONSTANT, message, region);
    }
  }

  private boolean at(Kind kind) {
    return tokens.get(position).kind() == kind;
  }

  private void expectWord(String word) {
    if (!tokens.get(position).isWord(word)) {
      throw unexpected();
    }
    position++;
  }

  private Token expect(Kind kind) {
    if (!at(kind)) {
      throw unexpected();
    }
    return tokens.get(position++);
  }

  private IrisException unexpected() {
    Token token = tokens.get(position);
    return text.sourceError(
        ErrorCode.E_LIBRARY_SYNTAX, "unexpected " + token.shown(), token.region());
  }
}
