package dev.gecode.iris.internal.syntax;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.internal.syntax.Ast.Expression;
import dev.gecode.iris.internal.syntax.Ast.Name;
import dev.gecode.iris.internal.syntax.Ast.Pending;
import dev.gecode.iris.internal.syntax.Ast.Reader;
import dev.gecode.iris.internal.syntax.Ast.Statement;
import dev.gecode.iris.internal.syntax.Token.Kind;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * Parses a reader spec by recursive descent over the productions of {@code spec/1.0/grammar.lark}.
 *
 * <p>Words are keywords only where a production expects them: at the start of a statement, a
 * reader, a scalar, a section arm, and after the keyword that introduces an option. Elsewhere a
 * word is a name, which resolution later rejects if it is reserved. The first token that no
 * production accepts is a syntax error, or the lexical error that ended the tokens there. Numeric
 * literals are checked for representability as they are parsed, with a minus sign directly before
 * one folded into it, and the first that is not representable is reported once the whole reader
 * spec has parsed, since a syntax error anywhere comes first.
 *
 * <p>Readers, blocks, expressions and the operands of prefix operators nest at most {@code
 * MAX_NESTING} deep. Deeper nesting is a resource stop, reported as an {@link
 * IllegalStateException}, so that preparation and reading never recurse deeper than the parser.
 */
public final class Parser {
  /** The option words that end an open range, as {@code 0..} before {@code subtract}. */
  private static final Set<String> OPTIONS =
      Set.of("subtract", "layout", "strict", "wrapped", "default");

  /** The deepest nesting of readers, blocks, expressions and prefix operators. */
  static final int MAX_NESTING = 256;

  private final Text spec;
  private final List<Token> tokens;
  private final @Nullable IrisException lexFailure;
  private int position;
  private int previousEnd;
  private int depth;

  /** The first number error, which a syntax error anywhere in the reader spec comes before. */
  private @Nullable IrisException numberFailure;

  private Parser(Text spec, Lexer.Lexed lexed) {
    this.spec = spec;
    this.tokens = lexed.tokens();
    this.lexFailure = lexed.failure();
  }

  /**
   * Parses {@code spec}, whose bytes are valid UTF-8.
   *
   * @throws IrisException for the first lexical or syntax error, or else the first number error, in
   *     source order
   * @throws IllegalStateException for a resource stop, when the reader spec nests more than {@code
   *     MAX_NESTING} deep
   */
  public static Ast.Program parse(Text spec) {
    var parser = new Parser(spec, Lexer.lex(spec));
    Ast.Program program = parser.program();
    if (parser.numberFailure != null) {
      throw parser.numberFailure;
    }
    return program;
  }

  /** Enters a nesting level, or stops if the reader spec nests too deeply. */
  private void enter() {
    if (++depth > MAX_NESTING) {
      throw new IllegalStateException(
          "resource stop: the reader spec nests more than " + MAX_NESTING + " deep");
    }
  }

  private void leave() {
    depth--;
  }

  // Tokens.

  private Token peek() {
    return tokens.get(position);
  }

  private Token peek(int ahead) {
    return tokens.get(Math.min(position + ahead, tokens.size() - 1));
  }

  private boolean at(Kind kind) {
    return peek().kind() == kind;
  }

  private boolean atWord(String word) {
    return peek().isWord(word);
  }

  private Token advance() {
    LargeStack.stopIfInterrupted();
    Token token = peek();
    if (token.kind() == Kind.END || token.kind() == Kind.FAILURE) {
      throw unexpected();
    }
    position++;
    previousEnd = token.end();
    return token;
  }

  private Token expect(Kind kind) {
    if (!at(kind)) {
      throw unexpected();
    }
    return advance();
  }

  private void expectWord(String word) {
    if (!atWord(word)) {
      throw unexpected();
    }
    advance();
  }

  private Name name() {
    Token token = expect(Kind.WORD);
    return new Name(token.value(), token.region());
  }

  private void skipNewline() {
    if (at(Kind.NEWLINE)) {
      advance();
    }
  }

  /** Returns the region from {@code start} to the end of the last token consumed. */
  private Region from(int start) {
    return new Region(start, previousEnd);
  }

  /** Returns the error for the next token, which no production accepts. */
  private IrisException unexpected() {
    Token token = peek();
    if (token.kind() == Kind.FAILURE && lexFailure != null) {
      return lexFailure;
    }
    String shown =
        switch (token.kind()) {
          case WORD, INT, BIG, FLOAT -> "'" + token.value() + "'";
          case STRING, NEWLINE, END, FAILURE -> token.kind().spelling();
          default -> "'" + token.kind().spelling() + "'";
        };
    return spec.sourceError(ErrorCode.E_SOURCE_SYNTAX, "unexpected " + shown, token.region());
  }

  private static Pending pending(String feature, Step step, Region region) {
    return new Pending(feature, step, region);
  }

  // Statements.

  private Ast.Program program() {
    skipNewline();
    List<Statement> statements = new ArrayList<>();
    while (!at(Kind.END)) {
      statements.add(item(true));
      if (at(Kind.END)) {
        break;
      }
      separator();
    }
    return new Ast.Program(List.copyOf(statements));
  }

  private void separator() {
    if (at(Kind.NEWLINE)) {
      advance();
    } else if (at(Kind.COMMA)) {
      advance();
      skipNewline();
    } else {
      throw unexpected();
    }
  }

  private Ast.Block block() {
    enter();
    try {
      return blockBody();
    } finally {
      leave();
    }
  }

  private Ast.Block blockBody() {
    int start = expect(Kind.OPEN_BRACE).start();
    skipNewline();
    List<Statement> statements = new ArrayList<>();
    while (!at(Kind.CLOSE_BRACE)) {
      statements.add(item(false));
      if (at(Kind.CLOSE_BRACE)) {
        break;
      }
      separator();
    }
    advance();
    return new Ast.Block(List.copyOf(statements), from(start));
  }

  /** Parses a statement, or at the top level also a setting. */
  private Statement item(boolean topLevel) {
    Token first = peek();
    if (first.kind() != Kind.WORD) {
      throw unexpected();
    }
    Kind second = peek(1).kind();
    if (second == Kind.COLON) {
      Name name = name();
      advance();
      return new Ast.FieldDeclaration(name, reader());
    }
    if (second == Kind.EQUALS) {
      advance();
      advance();
      expression();
      return pending("a computed field", Step.ONE, from(first.start()));
    }
    Statement statement = keywordStatement(first.value(), first.start());
    if (statement == null && topLevel) {
      statement = setting(first.value(), first.start());
    }
    if (statement == null) {
      advance();
      throw unexpected();
    }
    return statement;
  }

  private @Nullable Statement keywordStatement(String keyword, int start) {
    return switch (keyword) {
      case "let" -> {
        advance();
        name();
        expect(Kind.EQUALS);
        expression();
        yield pending("a local value", Step.ONE, from(start));
      }
      case "type" -> {
        advance();
        name();
        expect(Kind.EQUALS);
        reader();
        yield pending("a named reader", Step.ONE, from(start));
      }
      case "check" -> check();
      case "expect" -> {
        advance();
        expect(Kind.STRING);
        yield pending("an expected literal", Step.ONE, from(start));
      }
      case "skip" -> {
        advance();
        expectWord("blank");
        expectWord("lines");
        yield pending("skipping blank lines", Step.ONE, from(start));
      }
      case "line" -> {
        advance();
        if (at(Kind.STRING)) {
          advance();
        } else if (atWord("of")) {
          advance();
          expect(Kind.STRING);
        } else {
          block();
        }
        yield pending("a line pattern or bare line block", Step.ONE, from(start));
      }
      case "sections" -> {
        sections();
        yield pending("sections", Step.THREE, from(start));
      }
      default -> null;
    };
  }

  private @Nullable Statement setting(String keyword, int start) {
    switch (keyword) {
      case "format", "stop", "separators" -> {
        advance();
        expect(Kind.STRING);
      }
      case "comment" -> {
        advance();
        expect(Kind.STRING);
        while (at(Kind.STRING)) {
          advance();
        }
      }
      case "ignore" -> {
        advance();
        expectWord("blank");
        expectWord("lines");
      }
      case "param" -> {
        advance();
        name();
        expect(Kind.COLON);
        scalar();
        if (at(Kind.EQUALS)) {
          advance();
          expression();
        }
        return pending("parameters", Step.SEVEN, from(start));
      }
      case "instances" -> {
        advance();
        if (!atWord("key") && !at(Kind.OPEN_BRACE)) {
          atom();
        }
        if (atWord("key")) {
          advance();
          path();
        }
        block();
        return pending("instances", Step.SIX, from(start));
      }
      default -> {
        return null;
      }
    }
    return pending("reader settings", Step.ONE, from(start));
  }

  private Statement check() {
    Token keyword = advance();
    Expression condition = expression();
    boolean located = atWord("at");
    if (located) {
      advance();
      path();
    }
    String message = expect(Kind.STRING).value();
    if (located) {
      return pending("an explicit check location", Step.TWO, from(keyword.start()));
    }
    return new Ast.Check(keyword.region(), condition, message);
  }

  private void sections() {
    advance();
    expectWord("until");
    if (at(Kind.STRING)) {
      advance();
    } else {
      expectWord("eof");
    }
    if (atWord("skip")) {
      advance();
      expectWord("other");
    }
    expect(Kind.OPEN_BRACE);
    skipNewline();
    while (!at(Kind.CLOSE_BRACE)) {
      arm();
      if (at(Kind.CLOSE_BRACE)) {
        break;
      }
      separator();
    }
    advance();
  }

  private void arm() {
    boolean modified = true;
    if (atWord("optional") || atWord("many")) {
      advance();
    } else if (atWord("required")) {
      advance();
      expectWord("when");
      expression();
    } else {
      modified = false;
    }
    name();
    expect(Kind.COLON);
    if (atWord("after")) {
      advance();
      labels();
      skipNewline();
      reader();
      return;
    }
    labels();
    if (!modified && atWord("keyed")) {
      advance();
      sum();
      expect(Kind.RANGE);
      sum();
      expectWord("of");
    }
    if (at(Kind.OPEN_BRACE)) {
      block();
    } else {
      scalar();
      if (atWord("default")) {
        advance();
        atom();
      }
    }
  }

  private void labels() {
    expect(Kind.STRING);
    while (at(Kind.BAR)) {
      advance();
      expect(Kind.STRING);
    }
  }

  // Readers.

  private Reader reader() {
    if (at(Kind.OPEN_BRACE)) {
      return block();
    }
    enter();
    try {
      return nonBlockReader();
    } finally {
      leave();
    }
  }

  private Reader nonBlockReader() {
    Token first = peek();
    int start = first.start();
    if (first.kind() == Kind.OPEN_BRACKET) {
      return array();
    }
    if (first.kind() != Kind.WORD) {
      return scalar();
    }
    return switch (first.value()) {
      case "if" -> {
        advance();
        expression();
        expectWord("then");
        reader();
        expectWord("else");
        reader();
        yield pending("a conditional reader", Step.FOUR, from(start));
      }
      case "line" -> {
        advance();
        if (at(Kind.STRING)) {
          advance();
          yield pending("a line pattern", Step.ONE, from(start));
        }
        Reader body = reader();
        yield new Ast.Line(first.region(), body, from(start));
      }
      case "raw" -> {
        advance();
        yield pending("a raw line", Step.ONE, from(start));
      }
      case "chars" -> {
        advance();
        if (at(Kind.STRING)) {
          advance();
          if (atWord("as")) {
            indices();
          }
        }
        yield pending("a character row", Step.SIX, from(start));
      }
      case "keyed" -> {
        advance();
        atom();
        expectWord("by");
        name();
        expectWord("from");
        Token offset = expect(Kind.INT);
        checkedInt(offset, offset.start(), false);
        expectWord("line");
        block();
        yield pending("dense keyed rows", Step.FOUR, from(start));
      }
      case "matrix" -> {
        matrix();
        yield pending("a matrix", Step.TWO, from(start));
      }
      case "choice" -> {
        choice();
        yield pending("an ordered choice", Step.FIVE, from(start));
      }
      default -> scalar();
    };
  }

  private void indices() {
    expectWord("as");
    expectWord("indices");
    expectWord("from");
    Token number = expect(Kind.INT);
    checkedInt(number, number.start(), false);
  }

  private void matrix() {
    advance();
    expect(Kind.OPEN_BRACKET);
    expression();
    expect(Kind.COMMA);
    expression();
    expect(Kind.CLOSE_BRACKET);
    scalar();
    if (atWord("strict") || atWord("wrapped")) {
      advance();
    } else if (atWord("layout")) {
      advance();
      path();
    }
  }

  private void choice() {
    advance();
    expect(Kind.OPEN_BRACE);
    skipNewline();
    while (!at(Kind.CLOSE_BRACE)) {
      if (atWord("otherwise")) {
        advance();
      } else {
        if (atWord("line")) {
          advance();
        }
        expect(Kind.STRING);
      }
      expect(Kind.ARROW);
      name();
      block();
      if (at(Kind.CLOSE_BRACE)) {
        break;
      }
      separator();
    }
    advance();
  }

  /** Parses a reader that starts with an opening bracket. */
  private Reader array() {
    int start = advance().start();
    if (at(Kind.CLOSE_BRACKET)) {
      advance();
      reader();
      return pending("an array without a count", Step.ONE, from(start));
    }
    if (atWord("until")) {
      advance();
      if (atWord("blank")) {
        advance();
        if (atWord("or")) {
          advance();
          expectWord("eof");
        }
        expect(Kind.CLOSE_BRACKET);
        reader();
        return pending("an array until a blank line", Step.ONE, from(start));
      }
      if (at(Kind.STRING)) {
        advance();
      } else {
        int signStart = peek().start();
        boolean negative = at(Kind.MINUS);
        if (negative) {
          advance();
        }
        if (at(Kind.INT)) {
          checkedInt(advance(), signStart, negative);
        } else {
          expect(Kind.BIG);
        }
      }
      expect(Kind.CLOSE_BRACKET);
      scalar();
      return pending("an array until a sentinel", Step.ONE, from(start));
    }
    if (at(Kind.RANGE) || at(Kind.RANGE_BELOW)) {
      rangeFrom(null, start);
    } else {
      Expression first = sum();
      if (at(Kind.RANGE) || at(Kind.RANGE_BELOW)) {
        rangeFrom(first, start);
      } else {
        Expression count = expressionFrom(first);
        boolean named = atWord("as");
        if (named) {
          advance();
          name();
        }
        expect(Kind.CLOSE_BRACKET);
        Reader element = reader();
        if (named) {
          return pending("a named array index", Step.ONE, from(start));
        }
        return new Ast.Counted(count, element, from(start));
      }
    }
    expect(Kind.CLOSE_BRACKET);
    reader();
    return pending("an array with an anonymous count", Step.ONE, from(start));
  }

  private Reader scalar() {
    Token first = peek();
    int start = first.start();
    if (first.kind() == Kind.WORD) {
      switch (first.value()) {
        case "int" -> {
          advance();
          return adjusted(new Ast.IntReader(first.region()), start);
        }
        case "float" -> {
          advance();
          return pending("a float reader", Step.FOUR, from(start));
        }
        case "bigint" -> {
          advance();
          return pending("a big integer reader", Step.FIVE, from(start));
        }
        case "decimal" -> {
          decimal();
          return pending("an exact decimal reader", Step.FOUR, from(start));
        }
        case "word", "rest" -> {
          advance();
          return pending("a text reader", Step.ONE, from(start));
        }
        case "one" -> {
          advance();
          expectWord("of");
          labels();
          if (atWord("as")) {
            indices();
          }
          return pending("a closed vocabulary", Step.THREE, from(start));
        }
        case "layouts" -> {
          layouts();
          return pending("matrix layouts", Step.FOUR, from(start));
        }
        default -> {
          // A range bound or the name of a reader.
        }
      }
    }
    if (at(Kind.RANGE) || at(Kind.RANGE_BELOW)) {
      return adjusted(rangeFrom(null, start), start);
    }
    if (!startsSum(peek())) {
      throw unexpected();
    }
    Expression low = sum();
    if (at(Kind.RANGE) || at(Kind.RANGE_BELOW)) {
      return adjusted(rangeFrom(low, start), start);
    }
    if (low instanceof Ast.PathExpression path && path.names().size() == 1) {
      return pending("a named reader", Step.ONE, from(start));
    }
    throw unexpected();
  }

  /** Parses the rest of a range from its {@code ..} or {@code ..<}, after {@code low}. */
  private Ast.RangeReader rangeFrom(@Nullable Expression low, int start) {
    boolean exclusive = advance().kind() == Kind.RANGE_BELOW;
    Expression high = null;
    if (exclusive || low == null || startsOpenUpperBound(peek())) {
      high = sum();
    }
    return new Ast.RangeReader(low, high, exclusive, from(start));
  }

  /** Parses an optional {@code subtract} adjustment after an integer reader. */
  private Reader adjusted(Reader reader, int start) {
    if (!atWord("subtract")) {
      return reader;
    }
    advance();
    atom();
    return pending("an adjustment", Step.TWO, from(start));
  }

  private void decimal() {
    advance();
    expectWord("places");
    Token places = expect(Kind.INT);
    checkedInt(places, places.start(), false);
    if (at(Kind.LESS) || at(Kind.GREATER) || at(Kind.LESS_EQUAL) || at(Kind.GREATER_EQUAL)) {
      advance();
      sum();
    } else if (atWord("in")) {
      advance();
      sum();
      if (!at(Kind.RANGE) && !at(Kind.RANGE_BELOW)) {
        throw unexpected();
      }
      advance();
      sum();
    }
  }

  private void layouts() {
    advance();
    expect(Kind.OPEN_BRACE);
    skipNewline();
    while (!at(Kind.CLOSE_BRACE)) {
      expect(Kind.STRING);
      expect(Kind.ARROW);
      if (atWord("full")) {
        advance();
      } else {
        if (!atWord("lower") && !atWord("upper")) {
          throw unexpected();
        }
        advance();
        if (atWord("diagonal")) {
          advance();
        }
        expectWord("by");
        if (!atWord("rows") && !atWord("columns")) {
          throw unexpected();
        }
        advance();
      }
      if (at(Kind.CLOSE_BRACE)) {
        break;
      }
      separator();
    }
    advance();
  }

  private static boolean startsSum(Token token) {
    return switch (token.kind()) {
      case INT, BIG, FLOAT, STRING, WORD, OPEN_PAREN, MINUS, BANG -> true;
      default -> false;
    };
  }

  /**
   * Returns whether {@code token} starts the upper bound of an open range. A line break, comma,
   * closing delimiter or option word ends the range instead.
   */
  private static boolean startsOpenUpperBound(Token token) {
    return startsSum(token) && !(token.kind() == Kind.WORD && OPTIONS.contains(token.value()));
  }

  // Expressions.

  private Expression expression() {
    enter();
    try {
      return expressionFrom(sum());
    } finally {
      leave();
    }
  }

  /** Parses the rest of an expression whose first sum is {@code first}. */
  private Expression expressionFrom(Expression first) {
    Expression left = conjunctionFrom(comparisonFrom(first));
    if (!at(Kind.OR)) {
      return left;
    }
    while (at(Kind.OR)) {
      advance();
      conjunctionFrom(comparisonFrom(sum()));
    }
    return pending("a disjunction", Step.ONE, from(left.region().start()));
  }

  private Expression conjunctionFrom(Expression first) {
    if (!at(Kind.AND)) {
      return first;
    }
    while (at(Kind.AND)) {
      advance();
      comparisonFrom(sum());
    }
    return pending("a conjunction", Step.ONE, from(first.region().start()));
  }

  private Expression comparisonFrom(Expression left) {
    Ast.Operator operator =
        switch (peek().kind()) {
          case EQUAL -> Ast.Operator.EQUAL;
          case NOT_EQUAL -> Ast.Operator.NOT_EQUAL;
          case LESS -> Ast.Operator.LESS;
          case GREATER -> Ast.Operator.GREATER;
          case LESS_EQUAL -> Ast.Operator.LESS_EQUAL;
          case GREATER_EQUAL -> Ast.Operator.GREATER_EQUAL;
          default -> null;
        };
    if (operator != null) {
      Token token = advance();
      Expression right = sum();
      return new Ast.Comparison(left, operator, token.region(), right, from(left.region().start()));
    }
    if (atWord("is")) {
      advance();
      name();
      return pending("a variant test", Step.FIVE, from(left.region().start()));
    }
    return left;
  }

  private Expression sum() {
    Expression left = product();
    if (!at(Kind.PLUS) && !at(Kind.MINUS)) {
      return left;
    }
    while (at(Kind.PLUS) || at(Kind.MINUS)) {
      advance();
      product();
    }
    return pending("arithmetic", Step.ONE, from(left.region().start()));
  }

  private Expression product() {
    Expression left = unary();
    if (!at(Kind.STAR) && !at(Kind.SLASH) && !at(Kind.PERCENT)) {
      return left;
    }
    while (at(Kind.STAR) || at(Kind.SLASH) || at(Kind.PERCENT)) {
      advance();
      unary();
    }
    return pending("arithmetic", Step.ONE, from(left.region().start()));
  }

  private Expression unary() {
    if (at(Kind.MINUS)) {
      int start = advance().start();
      if (at(Kind.INT) || at(Kind.BIG) || at(Kind.FLOAT)) {
        return number(advance(), start, true);
      }
      operand();
      return pending("arithmetic", Step.ONE, from(start));
    }
    if (at(Kind.BANG)) {
      int start = advance().start();
      operand();
      return pending("a negation", Step.ONE, from(start));
    }
    return atom();
  }

  /** Parses the operand of a prefix operator, one level deeper. */
  private void operand() {
    enter();
    try {
      unary();
    } finally {
      leave();
    }
  }

  private Expression atom() {
    Token token = peek();
    return switch (token.kind()) {
      case INT, BIG, FLOAT -> number(advance(), token.start(), false);
      case STRING -> {
        advance();
        yield pending("a string value", Step.ONE, token.region());
      }
      case OPEN_PAREN -> {
        advance();
        Expression inner = expression();
        expect(Kind.CLOSE_PAREN);
        yield new Ast.Grouped(inner, from(token.start()));
      }
      case WORD -> {
        if (token.isWord("true") || token.isWord("false")) {
          advance();
          yield pending("a boolean literal", Step.ONE, token.region());
        }
        if (peek(1).kind() == Kind.OPEN_PAREN) {
          yield call();
        }
        yield path();
      }
      default -> throw unexpected();
    };
  }

  private Expression call() {
    Name function = name();
    advance();
    if (at(Kind.WORD) && peek(1).isWord("in")) {
      advance();
      advance();
      expression();
      if (atWord("where")) {
        advance();
        expression();
      }
      expect(Kind.COLON);
      expression();
      expect(Kind.CLOSE_PAREN);
      return pending("an aggregate over a binder", Step.ONE, from(function.region().start()));
    }
    List<Expression> arguments = new ArrayList<>();
    arguments.add(expression());
    while (at(Kind.COMMA)) {
      advance();
      arguments.add(expression());
    }
    expect(Kind.CLOSE_PAREN);
    return new Ast.Call(function, List.copyOf(arguments), from(function.region().start()));
  }

  private Expression path() {
    Name first = name();
    List<Name> names = new ArrayList<>(List.of(first));
    boolean subscripted = false;
    while (at(Kind.DOT) || at(Kind.OPEN_BRACKET)) {
      if (advance().kind() == Kind.DOT) {
        names.add(name());
      } else {
        expression();
        expect(Kind.CLOSE_BRACKET);
        subscripted = true;
      }
    }
    Region region = from(first.region().start());
    if (subscripted) {
      return pending("a subscript", Step.ONE, region);
    }
    return new Ast.PathExpression(List.copyOf(names), region);
  }

  /** Returns the literal {@code number}, written from {@code start} with a sign if negative. */
  private Expression number(Token number, int start, boolean negative) {
    Region region = new Region(start, number.end());
    return switch (number.kind()) {
      case INT -> new Ast.IntLiteral(checkedInt(number, start, negative), region);
      case BIG -> pending("a big integer", Step.FIVE, region);
      default -> {
        if (Double.isInfinite(Double.parseDouble(number.value()))) {
          deferNumber(
              spec.sourceError(
                  ErrorCode.E_SOURCE_NUMBER, "the float literal rounds to infinity", region));
        }
        yield pending("a float value", Step.FOUR, region);
      }
    };
  }

  /**
   * Returns the value of an integer literal, which must be a signed 64-bit integer. Another is a
   * number error, reported after parsing, and stands for 0 until then.
   */
  private long checkedInt(Token number, int start, boolean negative) {
    try {
      return Long.parseLong(negative ? "-" + number.value() : number.value());
    } catch (NumberFormatException e) {
      deferNumber(
          spec.sourceError(
              ErrorCode.E_SOURCE_NUMBER,
              "the integer literal is not a signed 64-bit integer",
              new Region(start, number.end())));
      return 0;
    }
  }

  /** Records {@code failure} unless an earlier number error was recorded. */
  private void deferNumber(IrisException failure) {
    if (numberFailure == null) {
      numberFailure = failure;
    }
  }
}
