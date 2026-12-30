package dev.gecode.iris.internal.syntax;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.ResourceStopException;
import dev.gecode.iris.internal.syntax.Ast.Expression;
import dev.gecode.iris.internal.syntax.Ast.Literal;
import dev.gecode.iris.internal.syntax.Ast.Name;
import dev.gecode.iris.internal.syntax.Ast.Reader;
import dev.gecode.iris.internal.syntax.Ast.Statement;
import dev.gecode.iris.internal.syntax.Token.Kind;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.function.Consumer;
import org.jspecify.annotations.Nullable;

/**
 * Parses a reader spec by recursive descent over the productions of {@code spec/1.0/grammar.lark}.
 *
 * <p>Words are keywords only where a production expects them: at the start of a statement, a
 * reader, a scalar, a section arm, and after the keyword that introduces an option. Elsewhere a
 * word is a name, which resolution later rejects if it is reserved. The first token that no
 * production accepts is a syntax error. A minus sign directly before a numeric literal is folded
 * into it.
 *
 * <p>A numeric literal that is not representable and a malformed pattern are no syntax errors, and
 * a syntax error anywhere comes before them. The parser goes on after one and keeps the first in
 * the tree, for preparation to report in source order among the errors that it finds.
 *
 * <p>Line breaks inside parentheses and brackets are no tokens. Elsewhere one separates statements,
 * and {@link #skipNewline} accepts one where a statement cannot be complete.
 *
 * <p>A reader spec that nests deeper than {@link Nesting} allows is a resource stop, before any
 * work on its tree recurses as deep.
 */
public final class Parser {
  /** The words that end an open range, as {@code 0..} before {@code subtract}. */
  private static final Set<String> AFTER_RANGE =
      Set.of("subtract", "layout", "strict", "wrapped", "default", "else");

  /** The words that start a setting. */
  private static final Set<String> SETTINGS =
      Set.of("format", "comment", "stop", "ignore", "separators");

  private final Text spec;
  private final List<Token> tokens;
  private int position;
  private int previousEnd;

  /** The number of levels around the next token. */
  private int depth;

  /** The height of the last expression parsed, as {@link Nesting#height} has it. */
  private int height;

  /** The first number or pattern error, which a syntax error anywhere comes before. */
  private Ast.@Nullable Deferred deferred;

  private Parser(Text spec, List<Token> tokens, int depth) {
    this.spec = spec;
    this.depth = depth;
    this.tokens = tokens;
  }

  /**
   * Parses one scalar reader from {@code tokens}, which must end after it: the reader of a pattern
   * capture, whose tokens carry offsets into {@code spec}, inside {@code depth} levels.
   *
   * @param failures receives the first number error
   * @throws IrisException for the first syntax error
   */
  static Reader captureReader(
      Text spec, List<Token> tokens, int depth, Consumer<Ast.Deferred> failures) {
    Parser parser = new Parser(spec, tokens, depth);
    Reader reader = parser.scalarReader();
    if (!parser.at(Kind.END)) {
      throw parser.unexpected();
    }
    if (parser.deferred != null) {
      failures.accept(parser.deferred);
    }
    return reader;
  }

  /**
   * Parses {@code spec}, whose bytes are valid UTF-8.
   *
   * @return the tree, with the first number or pattern error
   * @throws IrisException for the first lexical or syntax error
   * @throws ResourceStopException when the reader spec nests more than {@link Nesting#MAX} levels
   *     deep
   */
  public static Ast.Program parse(Text spec) {
    return new Parser(spec, Lexer.lex(spec), 0).program();
  }

  /** Enters a level, or stops if what is one may not stand here. */
  private void enter() {
    Nesting.check(depth);
    depth++;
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
    if (token.kind() == Kind.END) {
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

  private Literal literal() {
    Token token = expect(Kind.STRING);
    return new Literal(token.value(), token.region());
  }

  /** Consumes a line break where a statement cannot be complete. */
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
    return spec.sourceError(
        ErrorCode.E_SOURCE_SYNTAX, "unexpected " + token.shown(), token.region());
  }

  // Statements.

  private Ast.Program program() {
    skipNewline();
    List<Statement> statements = new ArrayList<>();
    boolean started = false;
    int instances = -1;
    while (!at(Kind.END)) {
      Token keyword = peek();
      boolean declares = declares();
      // Only a misplaced format, which says where it belongs, may follow.
      if (instances >= 0
          && (declares || !keyword.isWord("format"))
          && statements.get(instances) instanceof Ast.Instances misplaced) {
        statements.set(
            instances,
            new Ast.Misplaced(
                misplaced.keyword(), "'instances' must be the last statement of the reader spec"));
      }
      Statement statement = item();
      if (!declares && keyword.isWord("param") && started) {
        statement =
            new Ast.Misplaced(
                keyword.region(), "parameters come before the first executable statement");
      }
      if (!declares && keyword.isWord("instances")) {
        instances = statements.size();
      }
      statements.add(statement);
      started |= declares || !preamble(keyword);
      if (at(Kind.END)) {
        break;
      }
      separator();
    }
    return new Ast.Program(List.copyOf(statements), deferred);
  }

  /** Returns whether {@code keyword} starts a statement that neither reads nor computes. */
  private static boolean preamble(Token keyword) {
    return keyword.isWord("param") || keyword.isWord("type") || SETTINGS.contains(keyword.value());
  }

  /** Returns whether the next tokens declare a field, as {@code x:} or {@code x =}. */
  private boolean declares() {
    Kind second = peek(1).kind();
    return at(Kind.WORD) && (second == Kind.COLON || second == Kind.EQUALS);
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

  /** Parses a block that is a level around its statements, as a reader or in a statement. */
  private Ast.Block innerBlock() {
    enter();
    try {
      return block();
    } finally {
      leave();
    }
  }

  private Ast.Block block() {
    int start = expect(Kind.OPEN_BRACE).start();
    skipNewline();
    List<Statement> statements = new ArrayList<>();
    while (!at(Kind.CLOSE_BRACE)) {
      Token keyword = peek();
      boolean misplaced =
          at(Kind.WORD)
              && !declares()
              && (SETTINGS.contains(keyword.value())
                  || keyword.isWord("param")
                  || keyword.isWord("instances"));
      Statement statement = item();
      statements.add(
          misplaced
              ? new Ast.Misplaced(
                  keyword.region(), "'" + keyword.value() + "' belongs at the top level")
              : statement);
      if (at(Kind.CLOSE_BRACE)) {
        break;
      }
      separator();
    }
    advance();
    return new Ast.Block(List.copyOf(statements), from(start));
  }

  /** Parses a statement or setting. */
  private Statement item() {
    Token first = peek();
    if (first.kind() != Kind.WORD) {
      throw unexpected();
    }
    Kind second = peek(1).kind();
    if (second == Kind.COLON) {
      Name name = name();
      advance();
      skipNewline();
      return new Ast.FieldDeclaration(name, reader());
    }
    if (second == Kind.EQUALS) {
      Name name = name();
      advance();
      skipNewline();
      return new Ast.Computed(name, expression());
    }
    Statement statement = keywordStatement(first.value());
    if (statement == null) {
      statement = setting(first.value());
    }
    if (statement == null) {
      advance();
      throw unexpected();
    }
    return statement;
  }

  private @Nullable Statement keywordStatement(String keyword) {
    return switch (keyword) {
      case "let" -> {
        advance();
        Name name = name();
        expect(Kind.EQUALS);
        skipNewline();
        yield new Ast.Local(name, expression());
      }
      case "type" -> {
        advance();
        Name name = name();
        expect(Kind.EQUALS);
        skipNewline();
        yield new Ast.TypeDefinition(name, reader());
      }
      case "check" -> check();
      case "expect" -> {
        advance();
        yield new Ast.Expect(literal());
      }
      case "skip" -> {
        Region skip = advance().region();
        expectWord("blank");
        expectWord("lines");
        yield new Ast.SkipBlankLines(skip);
      }
      case "line" -> {
        Region line = advance().region();
        if (at(Kind.STRING)) {
          yield new Ast.InlinePattern(line, pattern());
        }
        if (atWord("of")) {
          advance();
          yield new Ast.LineOf(line, literal());
        }
        yield new Ast.InlineLine(line, innerBlock());
      }
      case "sections" -> sections();
      default -> null;
    };
  }

  private @Nullable Statement setting(String keyword) {
    return switch (keyword) {
      case "format" -> new Ast.Format(advance().region(), literal());
      case "stop" -> new Ast.Stop(advance().region(), literal());
      case "separators" -> new Ast.Separators(advance().region(), literal());
      case "comment" -> comment();
      case "ignore" -> {
        Region ignore = advance().region();
        expectWord("blank");
        expectWord("lines");
        yield new Ast.IgnoreBlankLines(ignore);
      }
      case "param" -> {
        advance();
        Name name = name();
        expect(Kind.COLON);
        skipNewline();
        Reader reader = scalarReader();
        Expression fallback = null;
        if (at(Kind.EQUALS)) {
          advance();
          skipNewline();
          fallback = expression();
        }
        yield new Ast.Parameter(name, reader, fallback);
      }
      case "instances" -> {
        Region instances = advance().region();
        Expression count = atWord("key") || at(Kind.OPEN_BRACE) ? null : atom();
        Ast.Path key = null;
        if (atWord("key")) {
          advance();
          key = path();
        }
        yield new Ast.Instances(instances, count, key, innerBlock());
      }
      default -> null;
    };
  }

  private Statement comment() {
    Region comment = advance().region();
    List<Literal> prefixes = new ArrayList<>();
    prefixes.add(literal());
    while (at(Kind.STRING)) {
      prefixes.add(literal());
    }
    return new Ast.Comment(comment, List.copyOf(prefixes));
  }

  private Statement check() {
    Token keyword = advance();
    Expression condition = expression();
    Ast.Path at = null;
    if (atWord("at")) {
      advance();
      at = path();
    }
    skipNewline();
    String message = expect(Kind.STRING).value();
    return new Ast.Check(keyword.region(), condition, at, message);
  }

  private Statement sections() {
    Region keyword = advance().region();
    Region until = peek().region();
    expectWord("until");
    Ast.Pattern terminator = null;
    if (at(Kind.STRING)) {
      terminator = pattern();
    } else {
      expectWord("eof");
    }
    boolean skipOther = atWord("skip");
    if (skipOther) {
      advance();
      expectWord("other");
    }
    expect(Kind.OPEN_BRACE);
    skipNewline();
    List<Ast.Arm> arms = new ArrayList<>();
    while (!at(Kind.CLOSE_BRACE)) {
      arms.add(arm());
      if (at(Kind.CLOSE_BRACE)) {
        break;
      }
      separator();
    }
    advance();
    return new Ast.Sections(keyword, until, terminator, skipOther, List.copyOf(arms));
  }

  private Ast.Arm arm() {
    enter();
    try {
      return armBody();
    } finally {
      leave();
    }
  }

  private Ast.Arm armBody() {
    Ast.Occurs occurs = Ast.Occurs.ONCE;
    Region modifier = null;
    Expression condition = null;
    if (atWord("optional") || atWord("many")) {
      occurs = atWord("many") ? Ast.Occurs.MANY : Ast.Occurs.OPTIONAL;
      modifier = advance().region();
    } else if (atWord("required")) {
      occurs = Ast.Occurs.REQUIRED_WHEN;
      modifier = advance().region();
      expectWord("when");
      condition = expression();
    }
    Name name = name();
    expect(Kind.COLON);
    if (atWord("after")) {
      advance();
      List<Literal> labels = strings();
      skipNewline();
      return new Ast.Arm(occurs, modifier, condition, name, labels, true, null, reader(), null);
    }
    List<Literal> labels = strings();
    Ast.KeyRange keys = null;
    if (atWord("keyed")) {
      Region keyed = advance().region();
      Expression low = sum();
      expect(Kind.RANGE);
      keys = new Ast.KeyRange(keyed, low, sum());
      expectWord("of");
    }
    Reader reader;
    Expression fallback = null;
    if (at(Kind.OPEN_BRACE)) {
      reader = innerBlock();
    } else {
      reader = scalarReader();
      if (atWord("default")) {
        advance();
        fallback = atom();
      }
    }
    return new Ast.Arm(occurs, modifier, condition, name, labels, false, keys, reader, fallback);
  }

  /** Parses strings separated by bars: labels, or the words of a vocabulary. */
  private List<Literal> strings() {
    List<Literal> strings = new ArrayList<>();
    strings.add(literal());
    while (at(Kind.BAR)) {
      advance();
      skipNewline();
      strings.add(literal());
    }
    return List.copyOf(strings);
  }

  // Readers.

  private Reader reader() {
    enter();
    try {
      return at(Kind.OPEN_BRACE) ? block() : otherReader();
    } finally {
      leave();
    }
  }

  /** Parses a scalar reader where no other can stand. */
  private Reader scalarReader() {
    enter();
    try {
      return scalar();
    } finally {
      leave();
    }
  }

  private Reader otherReader() {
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
        Expression condition = expression();
        expectWord("then");
        Reader then = reader();
        expectWord("else");
        Reader otherwise = reader();
        yield new Ast.Conditional(first.region(), condition, then, otherwise, from(start));
      }
      case "line" -> {
        advance();
        if (at(Kind.STRING)) {
          Ast.Pattern pattern = pattern();
          yield new Ast.PatternLine(first.region(), pattern, from(start));
        }
        Reader body = reader();
        yield new Ast.Line(first.region(), body, from(start));
      }
      case "raw" -> {
        advance();
        yield new Ast.TextReader(Ast.TextForm.RAW, first.region());
      }
      case "chars" -> {
        advance();
        Ast.Alphabet alphabet = null;
        if (at(Kind.STRING)) {
          Token string = peek();
          Literal literal = literal();
          List<Literal> symbols = StringScalars.of(spec, string);
          alphabet = new Ast.Alphabet(literal, symbols, atWord("as") ? indices() : null);
        }
        yield new Ast.Characters(first.region(), alphabet, from(start));
      }
      case "keyed" -> {
        advance();
        Expression count = atom();
        expectWord("by");
        Name key = name();
        expectWord("from");
        Token number = expect(Kind.INT);
        long base = checkedInt(number, number.start(), false);
        Region line = peek().region();
        expectWord("line");
        Ast.Block block = innerBlock();
        yield new Ast.KeyedRows(first.region(), count, key, base, line, block, from(start));
      }
      case "matrix" -> matrix();
      case "choice" -> choice();
      default -> scalar();
    };
  }

  /** Parses the pattern that the next token, a string, holds. A malformed one has no parts. */
  private Ast.Pattern pattern() {
    Token string = advance();
    try {
      return PatternParser.parse(spec, string, depth, this::defer);
    } catch (IrisException e) {
      defer(new Ast.Deferred(string.region(), e));
      return new Ast.Pattern(new Literal(string.value(), string.region()), List.of());
    }
  }

  /** Parses {@code as indices from b} and returns b. */
  private Ast.IntLiteral indices() {
    expectWord("as");
    expectWord("indices");
    expectWord("from");
    Token number = expect(Kind.INT);
    return new Ast.IntLiteral(checkedInt(number, number.start(), false), number.region());
  }

  private Reader matrix() {
    int start = advance().start();
    expect(Kind.OPEN_BRACKET);
    Expression rows = expression();
    expect(Kind.COMMA);
    Expression columns = expression();
    expect(Kind.CLOSE_BRACKET);
    Region prefix = from(start);
    if (atOtherReader()) {
      throw unexpected();
    }
    Reader cell = reader();
    Ast.Layout layout = null;
    Ast.Rows boundary = Ast.Rows.FREE;
    Region keyword = null;
    if (atWord("layout")) {
      layout = new Ast.Layout(advance().region(), path());
    } else if (atWord("strict") || atWord("wrapped")) {
      boundary = atWord("strict") ? Ast.Rows.STRICT : Ast.Rows.WRAPPED;
      keyword = advance().region();
    }
    return new Ast.Matrix(rows, columns, cell, layout, boundary, keyword, prefix, from(start));
  }

  private Reader choice() {
    Region keyword = advance().region();
    expect(Kind.OPEN_BRACE);
    skipNewline();
    List<Ast.Branch> branches = new ArrayList<>();
    while (!at(Kind.CLOSE_BRACE)) {
      branches.add(branch());
      if (at(Kind.CLOSE_BRACE)) {
        break;
      }
      separator();
    }
    advance();
    return new Ast.Choice(keyword, List.copyOf(branches), from(keyword.start()));
  }

  private Ast.Branch branch() {
    enter();
    try {
      int start = peek().start();
      Region line = null;
      Ast.Pattern pattern = null;
      if (atWord("otherwise")) {
        advance();
      } else {
        if (atWord("line")) {
          line = advance().region();
        }
        if (!at(Kind.STRING)) {
          throw unexpected();
        }
        pattern = pattern();
      }
      Region head = from(start);
      expect(Kind.ARROW);
      Name tag = name();
      return new Ast.Branch(line, pattern, head, tag, block());
    } finally {
      leave();
    }
  }

  /** Parses a reader that starts with an opening bracket. */
  private Reader array() {
    int start = advance().start();
    if (at(Kind.CLOSE_BRACKET)) {
      Region brackets = new Region(start, advance().end());
      return new Ast.Repeat(new Ast.Open(brackets), reader(), brackets, from(start));
    }
    if (atWord("until")) {
      Region until = advance().region();
      if (atWord("blank")) {
        advance();
        boolean orEof = atWord("or");
        if (orEof) {
          advance();
          expectWord("eof");
        }
        expect(Kind.CLOSE_BRACKET);
        Region prefix = from(start);
        return new Ast.Repeat(new Ast.UntilBlank(until, orEof), reader(), prefix, from(start));
      }
      Expression sentinel = sentinel();
      expect(Kind.CLOSE_BRACKET);
      Region prefix = from(start);
      return new Ast.Repeat(new Ast.UntilSentinel(until, sentinel), reader(), prefix, from(start));
    }
    int countStart = peek().start();
    Ast.Count count;
    if (at(Kind.RANGE) || at(Kind.RANGE_BELOW)) {
      count = new Ast.ReadCount(rangeFrom(null, countStart));
    } else {
      Expression first = sum();
      if (at(Kind.RANGE) || at(Kind.RANGE_BELOW)) {
        count = new Ast.ReadCount(rangeFrom(first, countStart));
      } else {
        Expression times = expressionFrom(first);
        Name index = null;
        if (atWord("as")) {
          advance();
          index = name();
        }
        count = new Ast.Times(times, index);
      }
    }
    expect(Kind.CLOSE_BRACKET);
    Region prefix = from(start);
    return new Ast.Repeat(count, reader(), prefix, from(start));
  }

  /** Parses the sentinel of {@code [until s]}: a string or a signed integer literal. */
  private Expression sentinel() {
    if (at(Kind.STRING)) {
      Token string = advance();
      return new Ast.StringLiteral(string.value(), string.region());
    }
    int signStart = peek().start();
    boolean negative = at(Kind.MINUS);
    if (negative) {
      advance();
    }
    if (at(Kind.INT)) {
      Token number = advance();
      return new Ast.IntLiteral(checkedInt(number, signStart, negative), negative, from(signStart));
    }
    return number(expect(Kind.BIG), signStart, negative);
  }

  /** Returns whether a reader of another form than a scalar comes next. */
  private boolean atOtherReader() {
    Token next = peek();
    return switch (next.kind()) {
      case OPEN_BRACKET, OPEN_BRACE -> true;
      case WORD ->
          switch (next.value()) {
            case "line", "matrix", "if", "keyed", "choice", "chars", "raw" -> true;
            default -> false;
          };
      default -> false;
    };
  }

  private Reader scalar() {
    if (atOtherReader()) {
      throw unexpected();
    }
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
          return new Ast.FloatReader(first.region());
        }
        case "bigint" -> {
          advance();
          return new Ast.BigIntReader(first.region());
        }
        case "decimal" -> {
          return decimal();
        }
        case "word" -> {
          advance();
          return new Ast.TextReader(Ast.TextForm.WORD, first.region());
        }
        case "rest" -> {
          advance();
          return new Ast.TextReader(Ast.TextForm.REST, first.region());
        }
        case "one" -> {
          advance();
          expectWord("of");
          List<Literal> words = strings();
          Region conversion = atWord("as") ? peek().region() : null;
          Ast.IntLiteral base = conversion == null ? null : indices();
          return new Ast.Vocabulary(words, base, conversion, from(start));
        }
        case "layouts" -> {
          return layouts();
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
    if (low instanceof Ast.Path path && path.selectors().isEmpty()) {
      return new Ast.NamedReader(path.head());
    }
    throw unexpected();
  }

  /** Parses the rest of a range from its {@code ..} or {@code ..<}, after {@code low}. */
  private Ast.RangeReader rangeFrom(@Nullable Expression low, int start) {
    boolean exclusive = advance().kind() == Kind.RANGE_BELOW;
    Expression high = null;
    if (exclusive || low == null || startsUpperBound(peek())) {
      high = sum();
    }
    return new Ast.RangeReader(low, high, exclusive, from(start));
  }

  /** Parses an optional {@code subtract} adjustment after an integer reader. */
  private Reader adjusted(Reader reader, int start) {
    if (!atWord("subtract")) {
      return reader;
    }
    Region subtract = advance().region();
    Expression amount = atom();
    return new Ast.Adjusted(reader, subtract, amount, from(start));
  }

  private Reader decimal() {
    int start = advance().start();
    expectWord("places");
    Token number = expect(Kind.INT);
    var places = new Ast.IntLiteral(places(number), number.region());
    Expression low = null;
    Expression high = null;
    boolean lowExclusive = at(Kind.GREATER);
    boolean highExclusive = at(Kind.LESS);
    if (at(Kind.GREATER) || at(Kind.GREATER_EQUAL)) {
      advance();
      low = sum();
    } else if (at(Kind.LESS) || at(Kind.LESS_EQUAL)) {
      advance();
      high = sum();
    } else if (atWord("in")) {
      advance();
      low = sum();
      if (!at(Kind.RANGE) && !at(Kind.RANGE_BELOW)) {
        throw unexpected();
      }
      highExclusive = advance().kind() == Kind.RANGE_BELOW;
      high = sum();
    }
    return new Ast.DecimalReader(places, low, lowExclusive, high, highExclusive, from(start));
  }

  /**
   * Returns the number of places that a literal gives. One that is not a signed 64-bit integer is
   * out of range like 19 and stands for the largest, so that preparation reports both alike.
   */
  private static long places(Token number) {
    try {
      return Long.parseLong(number.value());
    } catch (NumberFormatException e) {
      return Long.MAX_VALUE;
    }
  }

  private Reader layouts() {
    int start = advance().start();
    expect(Kind.OPEN_BRACE);
    skipNewline();
    List<Ast.Packing> packings = new ArrayList<>();
    while (!at(Kind.CLOSE_BRACE)) {
      Literal word = literal();
      expect(Kind.ARROW);
      packings.add(new Ast.Packing(word, cellOrder()));
      if (at(Kind.CLOSE_BRACE)) {
        break;
      }
      separator();
    }
    advance();
    return new Ast.LayoutsReader(List.copyOf(packings), from(start));
  }

  private Ast.CellOrder cellOrder() {
    if (atWord("full")) {
      advance();
      return Ast.CellOrder.FULL;
    }
    boolean lower = wordOf("lower", "upper");
    boolean diagonal = atWord("diagonal");
    if (diagonal) {
      advance();
    }
    expectWord("by");
    return new Ast.CellOrder(false, lower, diagonal, wordOf("rows", "columns"));
  }

  /** Consumes one of two words and returns whether it is {@code first}. */
  private boolean wordOf(String first, String second) {
    if (!atWord(first) && !atWord(second)) {
      throw unexpected();
    }
    return advance().isWord(first);
  }

  private static boolean startsSum(Token token) {
    return switch (token.kind()) {
      case INT, BIG, FLOAT, STRING, WORD, OPEN_PAREN, MINUS, BANG -> true;
      default -> false;
    };
  }

  /**
   * Returns whether {@code token} starts the upper bound of a range that can stay open. A line
   * break, comma, closing delimiter, option word or {@code else} ends the range instead.
   */
  private static boolean startsUpperBound(Token token) {
    return startsSum(token) && !(token.kind() == Kind.WORD && AFTER_RANGE.contains(token.value()));
  }

  // Expressions.

  /**
   * Enters the level that a binary operator is around its second operand, and stops if it may not
   * stand around its first one, the last expression parsed.
   *
   * @return the height of the first operand
   */
  private int enterOperator() {
    Nesting.check(depth, height + 1);
    depth++;
    return height;
  }

  /** Leaves the level of a binary operator whose first operand has the height {@code before}. */
  private void leaveOperator(int before) {
    depth--;
    height = Math.max(before, height) + 1;
  }

  /** Parses an expression inside one level more, whose height counts that level. */
  private Expression innerExpression() {
    enter();
    Expression inner = expression();
    leave();
    height++;
    return inner;
  }

  private Expression expression() {
    return expressionFrom(sum());
  }

  /** Parses the rest of an expression whose first sum is {@code first}. */
  private Expression expressionFrom(Expression first) {
    Expression left = conjunctionFrom(comparisonFrom(first));
    while (at(Kind.OR)) {
      int before = enterOperator();
      Region operator = operator().region();
      Expression right = conjunctionFrom(comparisonFrom(sum()));
      leaveOperator(before);
      left = new Ast.Logical(left, false, operator, right, from(left.region().start()));
    }
    return left;
  }

  private Expression conjunctionFrom(Expression first) {
    Expression left = first;
    while (at(Kind.AND)) {
      int before = enterOperator();
      Region operator = operator().region();
      Expression right = comparisonFrom(sum());
      leaveOperator(before);
      left = new Ast.Logical(left, true, operator, right, from(left.region().start()));
    }
    return left;
  }

  /** Consumes a binary operator and the line break that may follow it. */
  private Token operator() {
    Token operator = advance();
    skipNewline();
    return operator;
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
      int before = enterOperator();
      Token token = operator();
      Expression right = sum();
      leaveOperator(before);
      return new Ast.Comparison(left, operator, token.region(), right, from(left.region().start()));
    }
    if (atWord("is")) {
      Nesting.check(depth, height + 1);
      operator();
      Name tag = name();
      height++;
      return new Ast.TagTest(left, tag, from(left.region().start()));
    }
    return left;
  }

  private Expression sum() {
    Expression left = product();
    while (at(Kind.PLUS) || at(Kind.MINUS)) {
      int before = enterOperator();
      Token operator = operator();
      Ast.ArithmeticOperator kind =
          operator.kind() == Kind.PLUS
              ? Ast.ArithmeticOperator.ADD
              : Ast.ArithmeticOperator.SUBTRACT;
      Expression right = product();
      leaveOperator(before);
      left = new Ast.Arithmetic(left, kind, operator.region(), right, from(left.region().start()));
    }
    return left;
  }

  private Expression product() {
    Expression left = unary();
    while (at(Kind.STAR) || at(Kind.SLASH) || at(Kind.PERCENT)) {
      int before = enterOperator();
      Token operator = operator();
      Ast.ArithmeticOperator kind =
          switch (operator.kind()) {
            case STAR -> Ast.ArithmeticOperator.MULTIPLY;
            case SLASH -> Ast.ArithmeticOperator.DIVIDE;
            default -> Ast.ArithmeticOperator.REMAINDER;
          };
      Expression right = unary();
      leaveOperator(before);
      left = new Ast.Arithmetic(left, kind, operator.region(), right, from(left.region().start()));
    }
    return left;
  }

  private Expression unary() {
    if (at(Kind.MINUS)) {
      Token minus = advance();
      if (at(Kind.INT) || at(Kind.BIG) || at(Kind.FLOAT)) {
        // The sign is part of the literal, and yet a level around the number.
        height = 2;
        Nesting.check(depth, height);
        return number(advance(), minus.start(), true);
      }
      Expression operand = operand();
      return new Ast.Negation(minus.region(), operand, from(minus.start()));
    }
    if (at(Kind.BANG)) {
      Token bang = advance();
      Expression operand = operand();
      return new Ast.Not(bang.region(), operand, from(bang.start()));
    }
    return atom();
  }

  /** Parses the operand of a prefix operator, one level deeper. */
  private Expression operand() {
    enter();
    Expression operand = unary();
    leave();
    height++;
    return operand;
  }

  private Expression atom() {
    Nesting.check(depth);
    height = 1;
    Token token = peek();
    return switch (token.kind()) {
      case INT, BIG, FLOAT -> number(advance(), token.start(), false);
      case STRING -> {
        advance();
        yield new Ast.StringLiteral(token.value(), token.region());
      }
      case OPEN_PAREN -> {
        advance();
        Expression inner = innerExpression();
        expect(Kind.CLOSE_PAREN);
        yield new Ast.Grouped(inner, from(token.start()));
      }
      case WORD -> {
        if (token.isWord("true") || token.isWord("false")) {
          advance();
          yield new Ast.BoolLiteral(token.isWord("true"), token.region());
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
    if (at(Kind.WORD) && !atWord("true") && !atWord("false") && peek(1).isWord("in")) {
      Name binder = name();
      advance();
      Expression collection = innerExpression();
      int highest = height;
      Expression filter = null;
      if (atWord("where")) {
        advance();
        filter = innerExpression();
        highest = Math.max(highest, height);
      }
      expect(Kind.COLON);
      Expression body = innerExpression();
      expect(Kind.CLOSE_PAREN);
      height = Math.max(highest, height);
      return new Ast.Aggregate(
          function, binder, collection, filter, body, from(function.region().start()));
    }
    List<Expression> arguments = new ArrayList<>();
    arguments.add(innerExpression());
    int highest = height;
    while (at(Kind.COMMA)) {
      advance();
      arguments.add(innerExpression());
      highest = Math.max(highest, height);
    }
    expect(Kind.CLOSE_PAREN);
    height = highest;
    return new Ast.Call(function, List.copyOf(arguments), from(function.region().start()));
  }

  private Ast.Path path() {
    Nesting.check(depth);
    Name head = name();
    List<Ast.Selector> selectors = new ArrayList<>();
    int highest = 1;
    while (at(Kind.DOT) || at(Kind.OPEN_BRACKET)) {
      // Each selector is a level around those before it.
      highest++;
      Nesting.check(depth, highest);
      Token token = advance();
      if (token.kind() == Kind.DOT) {
        selectors.add(new Ast.Member(name()));
      } else {
        Expression index = innerExpression();
        highest = Math.max(highest, height);
        expect(Kind.CLOSE_BRACKET);
        selectors.add(new Ast.Subscript(index, from(token.start())));
      }
    }
    height = highest;
    return new Ast.Path(head, List.copyOf(selectors), from(head.region().start()));
  }

  /** Returns the literal {@code number}, written from {@code start} with a sign if negative. */
  private Expression number(Token number, int start, boolean negative) {
    Region region = new Region(start, number.end());
    return switch (number.kind()) {
      case INT -> new Ast.IntLiteral(checkedInt(number, start, negative), negative, region);
      case BIG -> {
        String digits = number.value().substring(0, number.value().length() - 1);
        BigInteger value = BigIntegers.parse(digits);
        yield new Ast.BigLiteral(negative ? value.negate() : value, negative, region);
      }
      default -> {
        String text = negative ? "-" + number.value() : number.value();
        double value = Double.parseDouble(text);
        if (Double.isInfinite(value)) {
          deferNumber("the float literal rounds to infinity", region);
        }
        yield new Ast.FloatLiteral(text, value, region);
      }
    };
  }

  /**
   * Returns the value of an integer literal, which must be a signed 64-bit integer. Another is a
   * number error, reported after parsing, and stands for 0.
   */
  private long checkedInt(Token number, int start, boolean negative) {
    try {
      return Long.parseLong(negative ? "-" + number.value() : number.value());
    } catch (NumberFormatException e) {
      deferNumber(
          "the integer literal is not a signed 64-bit integer", new Region(start, number.end()));
      return 0;
    }
  }

  private void deferNumber(String message, Region region) {
    defer(new Ast.Deferred(region, spec.sourceError(ErrorCode.E_SOURCE_NUMBER, message, region)));
  }

  /** Keeps {@code failure} unless one that starts earlier is kept. */
  private void defer(Ast.Deferred failure) {
    if (deferred == null || failure.region().start() < deferred.region().start()) {
      deferred = failure;
    }
  }
}
