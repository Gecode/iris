#include "syntax.hpp"

#include "bigint.hpp"
#include "lexer.hpp"
#include "numbers.hpp"
#include "pattern.hpp"
#include "text.hpp"

#include <algorithm>
#include <array>
#include <charconv>
#include <initializer_list>
#include <limits>
#include <optional>
#include <span>
#include <string>
#include <string_view>
#include <utility>

namespace iris::detail {

namespace {

/// Words that start a statement or setting, which never start an upper
/// bound (spec/1.0/reading.md, source)
constexpr std::array<std::string_view, 15> statement_words{
    "let",    "type",       "check",  "expect",    "skip",
    "line",   "sections",   "format", "comment",   "stop",
    "ignore", "separators", "param",  "instances", "until"};

/// Option words and the words of a conditional, which end an open range
constexpr std::array<std::string_view, 8> option_words{
    "as", "layout", "subtract", "strict", "wrapped", "default", "then", "else"};

/// The settings, which come before the statements that read
constexpr std::array<std::string_view, 5> setting_words{
    "format", "comment", "stop", "ignore", "separators"};

/// A function and its name
struct NamedFunction {
  std::string_view name;
  Function function;
};

/// The functions
constexpr std::array<NamedFunction, 12> functions{{
    {"size", Function::Size},
    {"sum", Function::Sum},
    {"min", Function::Min},
    {"max", Function::Max},
    {"distinct", Function::Distinct},
    {"present", Function::Present},
    {"flatten", Function::Flatten},
    {"all", Function::All},
    {"any", Function::Any},
    {"floor", Function::Floor},
    {"ceil", Function::Ceil},
    {"round", Function::Round},
}};

/// Where the settings of a reader spec may still come
/// (spec/1.0/reading.md, source)
struct Placement {
  /// The settings seen so far
  Seq<std::string_view> seen;
  /// The comment and stop prefixes, none of which starts another
  Set<String> prefixes;
  /// Whether a setting or statement came before
  bool preceded = false;
  /// Whether a statement that reads or computes came before: anything but
  /// a named reader
  bool started = false;
};

class Parser {
public:
  /// Parse `tokens` of `spec` at the nesting `depth` of what contains them
  Parser(const Text &spec, Seq<Token> tokens, std::size_t depth = 0)
      : spec_(spec), tokens_(std::move(tokens)), depth_(depth) {}

  SpecSyntax spec() {
    SpecSyntax syntax;
    Placement placement;
    skip_break();
    while (peek().kind != TokenKind::End) {
      // Only a misplaced format, which says where it belongs, may follow
      if (syntax.instances && !at_name("format"))
        defer(ErrorCode::SourceContext,
              "'instances' must be the last statement of the spec",
              syntax.instances->keyword);
      if (at_name("instances") && !at_declaration()) {
        syntax.instances = instances();
      } else if (at_setting()) {
        setting(syntax, placement);
      } else {
        Node<Stmt> stmt = statement(false);
        if ((stmt->kind == StmtKind::Param) && placement.started)
          defer(ErrorCode::SourceContext,
                "parameters come before the first executable statement",
                stmt->keyword);
        placement.started =
            placement.started ||
            ((stmt->kind != StmtKind::Type) && (stmt->kind != StmtKind::Param));
        syntax.body.push_back(std::move(stmt));
      }
      placement.preceded = true;
      separator(false);
    }
    syntax.deferred = std::move(deferred_);
    return syntax;
  }

  /// Parse `instances [COUNT] [key PATH] { ... }`. Only a bare `key`
  /// starts the key path, so `instances (key)` counts with a value called
  /// key.
  InstanceBlock instances() {
    InstanceBlock block{.keyword = take().range};
    if (!at_punct("{") && !at_name("key"))
      block.count = atom();
    if (at_name("key")) {
      take();
      block.key = path();
    }
    if (!at_punct("{"))
      syntax("expected the block of the instances");
    block.body = std::move(this->block()->body);
    block.close = tokens_[at_ - 1].range.start;
    return block;
  }

  /// Parse the reader of a capture, which takes all of the tokens, and put
  /// the error of its first unrepresentable number in `number` if that is
  /// empty
  Node<Reader> capture_reader(std::optional<Error> &number) {
    Node<Reader> reader = this->reader();
    if (peek().kind != TokenKind::End)
      throw source_error(ErrorCode::SourcePattern,
                         "unexpected text after the reader of the capture",
                         spec_, peek().range);
    if (!deferred_)
      return reader;
    if (deferred_->code() != ErrorCode::SourceNumber)
      throw Error(std::move(*deferred_));
    if (!number)
      number = std::move(deferred_);
    return reader;
  }

private:
  [[nodiscard]] const Token &peek(std::size_t ahead = 0) const {
    return tokens_[std::min(at_ + ahead, tokens_.size() - 1)];
  }
  Token &take() { return tokens_[std::min(at_++, tokens_.size() - 1)]; }
  /// Skip the line break at the cursor, if there is one. Everywhere else a
  /// Break is an unexpected token.
  void skip_break() {
    if (peek().kind == TokenKind::Break)
      at_++;
  }
  [[nodiscard]] std::string_view text(const Token &token) const {
    return spec_.bytes.substr(token.range.start,
                              token.range.end - token.range.start);
  }
  [[nodiscard]] bool at_punct(std::string_view p, std::size_t ahead = 0) const {
    const Token &token = peek(ahead);
    return (token.kind == TokenKind::Punct) && (text(token) == p);
  }
  [[nodiscard]] bool at_name(std::string_view word,
                             std::size_t ahead = 0) const {
    const Token &token = peek(ahead);
    return (token.kind == TokenKind::Name) && (text(token) == word);
  }
  [[nodiscard]] bool at_range() const {
    return at_punct("..") || at_punct("..<");
  }
  /// Return whether the next tokens declare a name, as in `x:` or `x =`
  [[nodiscard]] bool at_declaration() const {
    return (peek().kind == TokenKind::Name) &&
           (at_punct(":", 1) || at_punct("=", 1));
  }
  /// Return whether the next token is a setting keyword
  [[nodiscard]] bool at_setting() const {
    return (peek().kind == TokenKind::Name) && !at_declaration() &&
           (std::ranges::find(setting_words, text(peek())) !=
            setting_words.end());
  }

  [[noreturn]] void syntax(std::string_view message) const {
    throw source_error(ErrorCode::SourceSyntax, message, spec_, peek().range);
  }
  /// Keep the source error `code` at `range` of a well-formed construct,
  /// unless one that starts no later is kept. Parsing goes on, so that a
  /// later syntax error comes first (spec/1.0/errors.md).
  void defer(ErrorCode code, std::string_view message, Bytes range) {
    if (deferred_ && (range.start >= deferred_start_))
      return;
    deferred_ = source_error(code, message, spec_, range);
    deferred_start_ = range.start;
  }
  /// Return the parts of the pattern at `literal`; a malformed pattern is
  /// deferred, as its syntax is the string's, and has no parts. An
  /// unrepresentable number in a capture is deferred as well.
  Seq<PatternPart> pattern(Bytes literal) {
    std::optional<Error> found;
    Seq<PatternPart> parts;
    try {
      parts = parse_pattern(spec_, literal, depth_, found);
    } catch (const Error &error) {
      found = error;
    }
    if (found) {
      const auto &span = found->spec_span();
      const std::size_t start = span ? span->start : 0;
      if (!deferred_ || (start < deferred_start_)) {
        deferred_ = std::move(found);
        deferred_start_ = start;
      }
    }
    return parts;
  }
  /// Return a statement in place of one that a deferred error rejects
  [[nodiscard]] static Node<Stmt> rejected(Bytes keyword) {
    return make_filled<Stmt>([&](Stmt &made) {
      made.kind = StmtKind::SkipBlankLines;
      made.keyword = keyword;
    });
  }
  Token &expect(std::string_view p) {
    if (!at_punct(p))
      syntax("expected `" + std::string(p) + "`");
    return take();
  }
  /// Consume the word `word`
  void expect_word(std::string_view word) {
    if (!at_name(word))
      syntax("expected `" + std::string(word) + "`");
    take();
  }
  Token &string() {
    if (peek().kind != TokenKind::String)
      syntax("expected a string");
    return take();
  }
  Name name() {
    if (peek().kind != TokenKind::Name)
      syntax("expected a name");
    const Token &token = take();
    return {.text = String(text(token)), .range = token.range};
  }

  /// Parse a setting at the top level
  void setting(SpecSyntax &syntax, Placement &placement) {
    const Bytes keyword = take().range;
    const std::string_view word =
        spec_.bytes.substr(keyword.start, keyword.end - keyword.start);
    if (word == "format") {
      format(syntax, keyword, placement.preceded);
      return;
    }
    Seq<Token *> strings;
    if (word == "ignore") {
      expect_word("blank");
      expect_word("lines");
    } else {
      strings.push_back(&string());
      while ((word == "comment") && (peek().kind == TokenKind::String))
        strings.push_back(&take());
    }
    if (std::ranges::find(placement.seen, word) != placement.seen.end())
      defer(ErrorCode::SourceDuplicate, "each setting occurs at most once",
            keyword);
    if (placement.started)
      defer(ErrorCode::SourceContext,
            "settings come before the first executable statement", keyword);
    placement.seen.push_back(word);
    InputSettings &input = syntax.input;
    if (word == "ignore") {
      // A misplaced setting has no effect on the statements before it
      input.ignore_blank_lines |= !placement.started;
    } else if (word == "separators") {
      separators(input, *strings.front());
    } else {
      for (Token *prefix : strings) {
        line_prefix(placement, *prefix);
        if (word == "stop")
          input.stop = std::move(prefix->text);
        else
          input.comments.push_back(std::move(prefix->text));
      }
    }
  }

  /// Parse the rest of `format "name"`, which comes first and once
  void format(SpecSyntax &syntax, Bytes keyword, bool preceded) {
    Token &value = string();
    if (syntax.format)
      defer(ErrorCode::SourceDuplicate, "the format is already set", keyword);
    if (preceded)
      defer(ErrorCode::SourceContext, "the format setting must come first",
            keyword);
    syntax.format = std::move(value.text);
  }

  /// Check the comment or stop prefix `prefix` against the prefixes before
  /// it
  void line_prefix(Placement &placement, const Token &prefix) {
    const std::string_view text = prefix.text;
    if (text.empty()) {
      defer(ErrorCode::SourcePattern, "a line prefix is empty", prefix.range);
      return;
    }
    // Between a prefix and the texts it starts, the order has only other
    // texts it starts, so an overlap shows at a neighbour
    const auto next = placement.prefixes.lower_bound(text);
    if (((next != placement.prefixes.end()) && next->starts_with(text)) ||
        ((next != placement.prefixes.begin()) &&
         text.starts_with(*std::prev(next))))
      defer(ErrorCode::SourceDuplicate,
            "the line prefix overlaps an earlier prefix", prefix.range);
    placement.prefixes.insert(next, String(text));
  }

  /// Add the scalars of `symbols` to the separators
  void separators(InputSettings &input, const Token &symbols) {
    std::string_view text = symbols.text;
    if (text.empty())
      defer(ErrorCode::SourceContext, "no separators are given", symbols.range);
    while (!text.empty()) {
      const std::string_view symbol = first_character(text);
      if (std::ranges::find(input.separators, symbol) != input.separators.end())
        defer(ErrorCode::SourceDuplicate, "the separator is repeated",
              symbols.range);
      input.separators.emplace_back(symbol);
      text.remove_prefix(symbol.size());
    }
  }

  /// Consume the separator after a statement, if one is needed
  void separator(bool in_block) {
    const TokenKind kind = peek().kind;
    if ((kind == TokenKind::End) || (in_block && at_punct("}")))
      return;
    if ((kind != TokenKind::Break) && !at_punct(","))
      syntax("expected a newline or `,` after the statement");
    // A break may follow a comma, but not come before one
    take();
    if (kind != TokenKind::Break)
      skip_break();
  }

  Node<Stmt> statement(bool in_block) {
    const Token &first = peek();
    if (first.kind != TokenKind::Name)
      syntax("expected a statement");
    if (at_declaration()) {
      Name declared = name();
      const bool read = text(take()) == ":";
      skip_break();
      auto stmt = make_filled<Stmt>([&](Stmt &made) {
        made.kind = read ? StmtKind::Read : StmtKind::Compute;
        made.name = std::move(declared);
      });
      if (read)
        stmt->reader = reader();
      else
        stmt->expr = expression();
      return stmt;
    }
    const std::string_view word = text(first);
    if (word == "let")
      return let();
    if (word == "param") {
      if (!in_block)
        return param();
      defer(ErrorCode::SourceContext, "parameters belong at the top level",
            first.range);
      return rejected(param()->keyword);
    }
    if (word == "check")
      return check();
    if (word == "type")
      return type();
    if (word == "expect")
      return expect_literal();
    if (word == "skip")
      return skip();
    if (word == "line")
      return line_statement();
    if (word == "sections")
      return sections();
    // The grammar admits the items of the top level in a block
    if (word == "instances") {
      defer(ErrorCode::SourceContext,
            "'instances' must be at the top level of the spec", first.range);
      return rejected(instances().keyword);
    }
    if (in_block &&
        (std::ranges::find(setting_words, word) != setting_words.end())) {
      const Bytes keyword = first.range;
      defer(ErrorCode::SourceContext, "a setting cannot occur inside a reader",
            keyword);
      SpecSyntax ignored;
      Placement placement;
      setting(ignored, placement);
      return rejected(keyword);
    }
    take();
    syntax("expected `:` or `=` after the name");
  }

  Node<Stmt> let() {
    take();
    Name declared = name();
    expect("=");
    skip_break();
    auto stmt = make_filled<Stmt>([&](Stmt &made) {
      made.kind = StmtKind::Let;
      made.name = std::move(declared);
    });
    stmt->expr = expression();
    return stmt;
  }

  /// Parse `param NAME: reader [= default]`
  Node<Stmt> param() {
    const Bytes keyword = take().range;
    Name declared = name();
    expect(":");
    skip_break();
    auto stmt = make_filled<Stmt>([&](Stmt &made) {
      made.kind = StmtKind::Param;
      made.name = std::move(declared);
      made.keyword = keyword;
    });
    stmt->reader = scalar();
    if (at_punct("=")) {
      take();
      skip_break();
      stmt->expr = expression();
    }
    return stmt;
  }

  Node<Stmt> check() {
    const Bytes keyword = take().range;
    auto stmt = make_filled<Stmt>([&](Stmt &made) {
      made.kind = StmtKind::Check;
      made.keyword = keyword;
    });
    stmt->expr = expression();
    if (at_name("at")) {
      take();
      stmt->at = path();
    }
    skip_break();
    if (peek().kind != TokenKind::String)
      syntax("expected the message of the check");
    stmt->message = std::move(take().text);
    return stmt;
  }

  /// Parse `type Name = reader`
  Node<Stmt> type() {
    const Bytes keyword = take().range;
    Name declared = name();
    expect("=");
    skip_break();
    auto stmt = make_filled<Stmt>([&](Stmt &made) {
      made.kind = StmtKind::Type;
      made.name = std::move(declared);
      made.keyword = keyword;
    });
    stmt->reader = reader();
    return stmt;
  }

  /// Parse `expect "literal"`
  Node<Stmt> expect_literal() {
    const Bytes keyword = take().range;
    Token &literal = string();
    return make_filled<Stmt>([&](Stmt &made) {
      made.kind = StmtKind::Expect;
      made.keyword = keyword;
      made.text = std::move(literal.text);
      made.literal = literal.range;
    });
  }

  /// Parse `skip blank lines`
  Node<Stmt> skip() {
    const Bytes keyword = take().range;
    expect_word("blank");
    expect_word("lines");
    return make_filled<Stmt>([&](Stmt &made) {
      made.kind = StmtKind::SkipBlankLines;
      made.keyword = keyword;
    });
  }

  /// Parse `line of "*"`, `line "pattern"` or `line { ... }` as a statement
  Node<Stmt> line_statement() {
    const Bytes keyword = peek().range;
    if (at_name("of", 1)) {
      take();
      take();
      Token &literal = string();
      return make_filled<Stmt>([&](Stmt &made) {
        made.kind = StmtKind::LineOf;
        made.keyword = keyword;
        made.text = std::move(literal.text);
        made.literal = literal.range;
      });
    }
    if ((peek(1).kind != TokenKind::String) && !at_punct("{", 1)) {
      take();
      syntax("expected a pattern, a block or `of` after `line`");
    }
    auto stmt = make_filled<Stmt>([&](Stmt &made) {
      made.kind = StmtKind::Line;
      made.keyword = keyword;
    });
    stmt->reader = line();
    return stmt;
  }

  /// Parse `sections until (eof | "pattern") [skip other] { arms }`
  Node<Stmt> sections() {
    auto stmt = make_filled<Stmt>([&](Stmt &made) {
      made.kind = StmtKind::Sections;
      made.keyword = take().range;
    });
    if (!at_name("until"))
      syntax("expected `until`");
    stmt->until = take().range;
    if (at_name("eof")) {
      take();
    } else {
      const Bytes literal = string().range;
      stmt->terminator = make_filled<Reader>([&](Reader &made) {
        made.kind = ReaderKind::Pattern;
        made.range = stmt->until;
        made.literal = literal;
        made.parts = pattern(literal);
      });
    }
    if (at_name("skip")) {
      take();
      expect_word("other");
      stmt->skip_other = true;
    }
    expect("{");
    skip_break();
    while (!at_punct("}")) {
      if (peek().kind == TokenKind::End)
        syntax("expected `}`");
      stmt->arms.push_back(arm());
      separator(true);
    }
    take();
    return stmt;
  }

  /// Parse an arm of `sections`. Its modifiers are contextual: a field may
  /// be named `optional` or `many`.
  Arm arm() {
    const Depth depth(depth_);
    Arm arm;
    if ((at_name("optional") || at_name("many")) &&
        (peek(1).kind == TokenKind::Name)) {
      arm.modifier =
          at_name("optional") ? ArmModifier::Optional : ArmModifier::Many;
      arm.modifier_range = take().range;
    } else if (at_name("required") && at_name("when", 1)) {
      arm.modifier = ArmModifier::RequiredWhen;
      arm.modifier_range = take().range;
      take();
      arm.condition = expression();
    }
    arm.name = name();
    expect(":");
    if (at_name("after")) {
      take();
      arm.after = true;
      arm.labels = labels();
      skip_break();
      arm.reader = reader();
      return arm;
    }
    arm.labels = labels();
    if (at_name("keyed")) {
      arm.keyed = take().range;
      arm.lower = sum();
      expect("..");
      arm.upper = sum();
      expect_word("of");
    }
    if (at_punct("{")) {
      arm.reader = reader();
      return arm;
    }
    arm.reader = scalar();
    if (at_name("default")) {
      take();
      // An atom, of which preparation accepts only a bare literal
      const std::size_t start = peek().range.start;
      arm.default_value = atom();
      arm.default_range = {.start = start, .end = tokens_[at_ - 1].range.end};
    }
    return arm;
  }

  /// Parse one or more strings separated by `|`
  Seq<Label> labels() {
    Seq<Label> labels;
    do {
      if (!labels.empty()) {
        take();
        skip_break();
      }
      Token &label = string();
      labels.push_back({.text = std::move(label.text), .range = label.range});
    } while (at_punct("|"));
    return labels;
  }

  /// Parse one reader and record its extent
  Node<Reader> reader() {
    const std::size_t start = peek().range.start;
    auto parsed = reader_body();
    parsed->extent = {start,
                      tokens_[std::min(at_, tokens_.size()) - 1].range.end};
    return parsed;
  }

  /// Parse a reader of one scalar, where the grammar takes no other. The
  /// name of a reader is one, whose definition preparation checks.
  Node<Reader> scalar() {
    static constexpr std::array<std::string_view, 7> others{
        "line", "matrix", "if", "keyed", "choice", "chars", "raw"};
    if (at_punct("[") || at_punct("{") ||
        ((peek().kind == TokenKind::Name) &&
         (std::ranges::find(others, text(peek())) != others.end())))
      syntax("expected a scalar reader");
    return reader();
  }

  /// Parse one reader of any form
  Node<Reader> reader_body() {
    const Depth depth(depth_);
    const Token &first = peek();
    if (first.kind == TokenKind::Name) {
      const std::string_view word = text(first);
      if (word == "int") {
        auto reader = make_filled<Reader>([&](Reader &made) {
          made.kind = ReaderKind::Int;
          made.range = take().range;
        });
        adjustment(*reader);
        return reader;
      }
      if (word == "float")
        return make_filled<Reader>([&](Reader &made) {
          made.kind = ReaderKind::Float;
          made.range = take().range;
        });
      if (word == "bigint")
        return make_filled<Reader>([&](Reader &made) {
          made.kind = ReaderKind::BigInt;
          made.range = take().range;
        });
      if (word == "choice")
        return choice();
      if (word == "decimal")
        return decimal();
      if (word == "layouts")
        return layouts();
      if (word == "if")
        return conditional();
      if (word == "keyed")
        return keyed();
      if (word == "word")
        return make_filled<Reader>([&](Reader &made) {
          made.kind = ReaderKind::Word;
          made.range = take().range;
        });
      if (word == "rest")
        return make_filled<Reader>([&](Reader &made) {
          made.kind = ReaderKind::Rest;
          made.range = take().range;
        });
      if (word == "raw")
        return make_filled<Reader>([&](Reader &made) {
          made.kind = ReaderKind::Raw;
          made.range = take().range;
        });
      if (word == "line")
        return line();
      if (word == "matrix")
        return matrix();
      if (word == "one")
        return vocabulary();
      if (word == "chars")
        return chars();
    }
    if (at_punct("{"))
      return block();
    if (at_punct("["))
      return repeat();
    if (at_range())
      return range(nullptr);
    if (at_punct(",") || at_punct("}") || at_punct("]") || at_punct(")") ||
        (first.kind == TokenKind::End) || (first.kind == TokenKind::Break))
      syntax("expected a reader");
    const TokenKind first_kind = first.kind;
    Node<Expr> lower = sum();
    if (at_range())
      return range(std::move(lower));
    // A parenthesised name is an expression, not the name of a reader
    if ((first_kind == TokenKind::Name) && (lower->kind == ExprKind::Path) &&
        lower->steps.empty())
      return make_filled<Reader>([&](Reader &made) {
        made.kind = ReaderKind::Named;
        made.range = lower->range;
        made.name = std::move(lower->head);
      });
    // Any other expression is the lower bound of a range
    syntax("expected `..` or `..<` after the lower bound");
  }

  /// Parse `choice { BRANCH ... }`, whose branches newlines or commas
  /// separate
  Node<Reader> choice() {
    const Bytes keyword = take().range;
    auto reader = make_filled<Reader>([&](Reader &made) {
      made.kind = ReaderKind::Choice;
      made.keyword = keyword;
    });
    expect("{");
    skip_break();
    while (!at_punct("}")) {
      if (peek().kind == TokenKind::End)
        syntax("expected `}`");
      reader->branches.push_back(branch());
      separator(true);
    }
    reader->range = {keyword.start, take().range.end};
    return reader;
  }

  /// Parse `["line"] "pattern" => tag { ... }` or `otherwise => tag { ... }`
  Branch branch() {
    const Depth depth(depth_);
    Branch branch;
    if (at_name("otherwise")) {
      branch.fallback = take().range;
    } else {
      if (at_name("line"))
        branch.line = take().range;
      branch.literal = string().range;
      branch.parts = pattern(branch.literal);
    }
    expect("=>");
    branch.tag = name();
    if (!at_punct("{"))
      syntax("expected the block of the branch");
    branch.body = std::move(block()->body);
    return branch;
  }

  /// Parse `one of "a" | "b"`
  Node<Reader> vocabulary() {
    const std::size_t start = take().range.start;
    expect_word("of");
    auto reader = make_filled<Reader>([&](Reader &made) {
      made.kind = ReaderKind::Vocabulary;
      made.words = labels();
    });
    index_base(*reader);
    reader->range = {start, taken_end()};
    return reader;
  }

  /// Parse `chars`, which an alphabet string may follow, and then
  /// `as indices from INT`
  Node<Reader> chars() {
    const std::size_t start = take().range.start;
    auto reader = make_filled<Reader>(
        [&](Reader &made) { made.kind = ReaderKind::Chars; });
    if (peek().kind == TokenKind::String) {
      reader->literal = peek().range;
      reader->words = symbols(take());
      index_base(*reader);
    } else if (at_name("as")) {
      syntax("'chars' needs an alphabet string before 'as indices'");
    }
    reader->range = {start, taken_end()};
    return reader;
  }

  /// Return the Unicode scalar values of the string `token`, each with its
  /// spelling in the string, an escape or a character
  [[nodiscard]] Seq<Label> symbols(const Token &token) const {
    Seq<Label> symbols;
    std::string_view text = token.text;
    std::size_t at = token.range.start + 1;
    while (!text.empty()) {
      const std::string_view symbol = first_character(text);
      std::size_t end = at + first_character(spec_.bytes.substr(at)).size();
      if (spec_.bytes[at] == '\\')
        end = (spec_.bytes[at + 1] == 'u') ? spec_.bytes.find('}', at) + 1
                                           : at + 2;
      symbols.push_back({.text = String(symbol), .range = {at, end}});
      text.remove_prefix(symbol.size());
      at = end;
    }
    return symbols;
  }

  /// Parse `as indices from INT` after a vocabulary or alphabet, if it
  /// follows on the same line
  void index_base(Reader &reader) {
    if (!at_name("as"))
      return;
    reader.index_keyword = take().range;
    expect_word("indices");
    expect_word("from");
    if (peek().kind != TokenKind::Int)
      syntax("expected the integer the indices start from");
    reader.index_range = take().range;
    reader.index_base =
        integer(reader.index_range, reader.index_range.start, false)->value;
  }

  /// Return the end of the last token taken
  [[nodiscard]] std::size_t taken_end() const {
    return tokens_[at_ - 1].range.end;
  }

  /// Parse `decimal places p`, which a comparison `> e`, `>= e`, `< e` or
  /// `<= e`, or `in lo..hi` or `in lo..<hi`, may follow on the same line
  Node<Reader> decimal() {
    const std::size_t start = take().range.start;
    expect_word("places");
    if (peek().kind != TokenKind::Int)
      syntax("expected the number of places");
    auto reader = make_filled<Reader>([&](Reader &made) {
      made.kind = ReaderKind::Decimal;
      made.places = take().range;
    });
    const std::optional<Comparison> op = comparison_ahead();
    const bool ordered =
        op && (*op != Comparison::Equal) && (*op != Comparison::NotEqual);
    if (ordered) {
      take();
      Node<Expr> bound = sum();
      if ((*op == Comparison::Greater) || (*op == Comparison::GreaterEqual)) {
        reader->lower = std::move(bound);
        reader->lower_exclusive = *op == Comparison::Greater;
      } else {
        reader->upper = std::move(bound);
        reader->exclusive = *op == Comparison::Less;
      }
    } else if (at_name("in")) {
      take();
      reader->lower = sum();
      if (!at_range())
        syntax("expected a range with both ends");
      reader->exclusive = text(take()) == "..<";
      reader->upper = sum();
    }
    reader->range = {start, taken_end()};
    return reader;
  }

  /// Parse `layouts { "W" => order, ... }`, whose entries newlines or
  /// commas separate
  Node<Reader> layouts() {
    const std::size_t start = take().range.start;
    expect("{");
    skip_break();
    auto reader = make_filled<Reader>(
        [&](Reader &made) { made.kind = ReaderKind::Layouts; });
    while (!at_punct("}")) {
      if (peek().kind == TokenKind::End)
        syntax("expected `}`");
      reader->layouts.push_back(layout_entry());
      separator(true);
    }
    reader->range = {start, take().range.end};
    return reader;
  }

  /// Parse `"W" => full` or `"W" => lower|upper [diagonal] by rows|columns`
  LayoutEntry layout_entry() {
    Token &word = string();
    LayoutEntry entry{.word = std::move(word.text), .range = word.range};
    expect("=>");
    if (at_name("full")) {
      take();
      return entry;
    }
    if (!at_name("lower") && !at_name("upper"))
      syntax("expected `full`, `lower` or `upper`");
    entry.order.full = false;
    entry.order.triangle = at_name("lower") ? Triangle::Lower : Triangle::Upper;
    take();
    if (at_name("diagonal")) {
      take();
      entry.order.diagonal = true;
    }
    expect_word("by");
    if (!at_name("rows") && !at_name("columns"))
      syntax("expected `rows` or `columns`");
    entry.order.by_columns = at_name("columns");
    take();
    return entry;
  }

  /// Parse `if c then R else R`
  Node<Reader> conditional() {
    const Bytes keyword = take().range;
    auto reader = make_filled<Reader>([&](Reader &made) {
      made.kind = ReaderKind::Conditional;
      made.keyword = keyword;
    });
    reader->condition = expression();
    expect_word("then");
    reader->element = this->reader();
    expect_word("else");
    reader->otherwise = this->reader();
    reader->range = {keyword.start, taken_end()};
    return reader;
  }

  /// Parse `keyed n by key from base line { ... }`
  Node<Reader> keyed() {
    const Bytes keyword = take().range;
    auto reader = make_filled<Reader>([&](Reader &made) {
      made.kind = ReaderKind::Keyed;
      made.keyword = keyword;
    });
    reader->count = atom();
    expect_word("by");
    reader->key = name();
    expect_word("from");
    if (peek().kind != TokenKind::Int)
      syntax("expected the integer the keys start from");
    const Bytes base = take().range;
    reader->base = integer(base, base.start, false)->value;
    reader->base_range = base;
    if (!at_name("line"))
      syntax("expected `line`");
    reader->line_keyword = take().range;
    if (!at_punct("{"))
      syntax("expected the block of a row");
    reader->element = block();
    reader->range = {keyword.start, taken_end()};
    return reader;
  }

  /// Parse the adjustment `subtract k` of an integer reader, if it has one
  void adjustment(Reader &reader) {
    if (!at_name("subtract"))
      return;
    reader.subtract = take().range;
    reader.adjustment = atom();
  }

  /// Parse `line reader` or `line "pattern"`
  Node<Reader> line() {
    const Bytes keyword = take().range;
    if (peek().kind == TokenKind::String) {
      const Bytes literal = take().range;
      return make_filled<Reader>([&](Reader &made) {
        made.kind = ReaderKind::Pattern;
        made.range = keyword;
        made.literal = literal;
        made.parts = pattern(literal);
      });
    }
    auto line = make_filled<Reader>([&](Reader &made) {
      made.kind = ReaderKind::Line;
      made.range = keyword;
    });
    line->element = reader();
    return line;
  }

  /// Parse `matrix[rows, columns] element`, which a row boundary `strict`
  /// or `wrapped` may follow on the same line
  Node<Reader> matrix() {
    const Bytes keyword = take().range;
    auto matrix = make_filled<Reader>(
        [&](Reader &made) { made.kind = ReaderKind::Matrix; });
    expect("[");
    matrix->row_count = expression();
    expect(",");
    matrix->column_count = expression();
    matrix->range = {keyword.start, expect("]").range.end};
    matrix->element = scalar();
    if (at_name("strict") || at_name("wrapped")) {
      matrix->boundary =
          at_name("strict") ? RowBoundary::Strict : RowBoundary::Wrapped;
      matrix->boundary_keyword = take().range;
    } else if (at_name("layout")) {
      matrix->layout_keyword = take().range;
      matrix->layout = path();
    }
    return matrix;
  }

  Node<Reader> block() {
    const std::size_t open = take().range.start;
    auto block = make_filled<Reader>(
        [&](Reader &made) { made.kind = ReaderKind::Block; });
    skip_break();
    while (!at_punct("}")) {
      if (peek().kind == TokenKind::End)
        syntax("expected `}`");
      block->body.push_back(statement(true));
      separator(true);
    }
    block->range = {open, take().range.end};
    return block;
  }

  Node<Reader> repeat() {
    const Bytes open = take().range;
    auto repeat = make_filled<Reader>(
        [&](Reader &made) { made.kind = ReaderKind::Repeat; });
    if (at_punct("]")) {
      repeat->form = RepeatForm::Open;
    } else if (at_name("until")) {
      until(*repeat);
    } else if (at_range()) {
      repeat->form = RepeatForm::CountRange;
      repeat->count_reader = range(nullptr);
    } else {
      Node<Expr> count = expression();
      if (at_range()) {
        repeat->form = RepeatForm::CountRange;
        repeat->count_reader = range(std::move(count));
      } else {
        repeat->count = std::move(count);
        if (at_name("as")) {
          take();
          repeat->index = name();
        }
      }
    }
    repeat->range = {open.start, expect("]").range.end};
    repeat->element = reader();
    return repeat;
  }

  /// Parse the `until` form of a repetition
  void until(Reader &repeat) {
    repeat.until = take().range;
    if (at_name("blank")) {
      take();
      repeat.form = RepeatForm::UntilBlank;
      if (at_name("or")) {
        take();
        expect_word("eof");
        repeat.form = RepeatForm::UntilBlankOrEof;
      }
      return;
    }
    repeat.form = RepeatForm::UntilSentinel;
    if (peek().kind == TokenKind::String) {
      Token &literal = take();
      repeat.sentinel = make_filled<Expr>([&](Expr &made) {
        made.kind = ExprKind::String;
        made.range = literal.range;
        made.text = std::move(literal.text);
      });
      return;
    }
    const std::size_t start = peek().range.start;
    const bool negative = at_punct("-");
    if (negative)
      take();
    if (peek().kind == TokenKind::Big) {
      repeat.sentinel = big(take().range, start, negative);
      return;
    }
    if (peek().kind != TokenKind::Int)
      syntax("expected an integer or a string as the sentinel");
    repeat.sentinel = integer(take().range, start, negative);
  }

  /// Return whether an upper bound follows an open range
  [[nodiscard]] bool upper_ahead() const {
    const Token &token = peek();
    switch (token.kind) {
    case TokenKind::Int:
    case TokenKind::Big:
    case TokenKind::Float:
    case TokenKind::String:
      return true;
    case TokenKind::Punct:
      return at_punct("(") || at_punct("-") || at_punct("!");
    case TokenKind::Name:
      return !at_declaration() &&
             (std::ranges::find(statement_words, text(token)) ==
              statement_words.end()) &&
             (std::ranges::find(option_words, text(token)) ==
              option_words.end());
    case TokenKind::Break:
    case TokenKind::End:
      return false;
    }
    return false;
  }

  Node<Reader> range(Node<Expr> lower) {
    const Token &op = take();
    const bool exclusive = text(op) == "..<";
    const Bytes op_range = op.range;
    Node<Expr> upper;
    if (upper_ahead())
      upper = sum();
    else if (exclusive || !lower)
      syntax("expected the upper bound of the range");
    const Bytes range{lower ? lower->range.start : op_range.start,
                      upper ? upper->range.end : op_range.end};
    auto reader = make_filled<Reader>([&](Reader &made) {
      made.kind = ReaderKind::Int;
      made.range = range;
      made.exclusive = exclusive;
    });
    reader->lower = std::move(lower);
    reader->upper = std::move(upper);
    adjustment(*reader);
    return reader;
  }

  Node<Expr> expression() {
    const Depth depth(depth_);
    return logical(Logical::Or);
  }

  /// Parse operands joined by `op`: `||` of conjunctions, or `&&` of
  /// comparisons
  Node<Expr> logical(Logical op) {
    const std::string_view spelling = (op == Logical::Or) ? "||" : "&&";
    const auto operand = [&] {
      return (op == Logical::Or) ? logical(Logical::And) : comparison();
    };
    Node<Expr> left = operand();
    while (at_punct(spelling)) {
      const Bytes op_range = take().range;
      skip_break();
      left = binary(ExprKind::Logical, op_range, std::move(left), operand());
      left->logical = op;
    }
    return left;
  }

  /// Return the operation `kind` at `op` on `left` and `right`
  [[nodiscard]] Node<Expr> binary(ExprKind kind, Bytes op, Node<Expr> left,
                                  Node<Expr> right) const {
    auto e = make_filled<Expr>([&](Expr &made) {
      made.kind = kind;
      made.range = {left->range.start, right->range.end};
      made.op = op;
    });
    e->left = std::move(left);
    e->right = std::move(right);
    return nest(std::move(e));
  }

  /// Return the operation, call or path `e` with its height, which with
  /// the nesting around it may not exceed max_nesting. A chain of binary
  /// operators nests one level per operator, as its tree does.
  [[nodiscard]] Node<Expr> nest(Node<Expr> e) const {
    std::size_t below = 0;
    for (const Node<Expr> *operand : {&e->left, &e->right, &e->filter})
      if (*operand)
        below = std::max(below, (*operand)->height);
    for (const PathStep &step : e->steps)
      if (step.subscript)
        below = std::max(below, step.subscript->height);
    e->height = below + 1;
    if (depth_ + e->height > max_nesting)
      throw ResourceStop("the reader spec nests too deeply");
    return e;
  }

  /// Return the comparison operator at the cursor, if there is one
  [[nodiscard]] std::optional<Comparison> comparison_ahead() const {
    if (peek().kind != TokenKind::Punct)
      return std::nullopt;
    const std::string_view op = text(peek());
    if (op == "==")
      return Comparison::Equal;
    if (op == "!=")
      return Comparison::NotEqual;
    if (op == "<")
      return Comparison::Less;
    if (op == ">")
      return Comparison::Greater;
    if (op == "<=")
      return Comparison::LessEqual;
    if (op == ">=")
      return Comparison::GreaterEqual;
    return std::nullopt;
  }

  Node<Expr> comparison() {
    Node<Expr> left = sum();
    if (at_name("is"))
      return tag_test(std::move(left));
    const std::optional<Comparison> op = comparison_ahead();
    if (!op)
      return left;
    const Bytes op_range = take().range;
    skip_break();
    Node<Expr> right = sum();
    if (comparison_ahead())
      syntax("comparisons do not chain");
    Node<Expr> e =
        binary(ExprKind::Compare, op_range, std::move(left), std::move(right));
    e->comparison = *op;
    return e;
  }

  /// Parse the rest of `operand is tag`
  Node<Expr> tag_test(Node<Expr> operand) {
    const Bytes is = take().range;
    skip_break();
    Name tag = name();
    auto e = make_filled<Expr>([&](Expr &made) {
      made.kind = ExprKind::TagTest;
      made.range = {operand->range.start, tag.range.end};
      made.head = std::move(tag);
      made.op = is;
    });
    e->left = std::move(operand);
    if (comparison_ahead())
      syntax("comparisons do not chain");
    return nest(std::move(e));
  }

  /// Return the operator at the cursor among those of a product if
  /// `product`, or else of a sum, if there is one
  [[nodiscard]] std::optional<Arithmetic> arithmetic_ahead(bool product) const {
    if (product) {
      if (at_punct("*"))
        return Arithmetic::Multiply;
      if (at_punct("/"))
        return Arithmetic::Divide;
      if (at_punct("%"))
        return Arithmetic::Remainder;
      return std::nullopt;
    }
    if (at_punct("+"))
      return Arithmetic::Add;
    if (at_punct("-"))
      return Arithmetic::Subtract;
    return std::nullopt;
  }

  Node<Expr> sum() { return arithmetic(false); }

  /// Parse a product of unary expressions if `product`, or else a sum of
  /// products
  Node<Expr> arithmetic(bool product) {
    const auto operand = [&] { return product ? unary() : arithmetic(true); };
    Node<Expr> left = operand();
    while (const std::optional<Arithmetic> op = arithmetic_ahead(product)) {
      const Bytes op_range = take().range;
      skip_break();
      left = binary(ExprKind::Arithmetic, op_range, std::move(left), operand());
      left->arithmetic = *op;
    }
    return left;
  }

  Node<Expr> unary() {
    const Depth depth(depth_);
    if (at_punct("!")) {
      const Bytes bang = take().range;
      Node<Expr> operand = unary();
      auto e = make_filled<Expr>([&](Expr &made) {
        made.kind = ExprKind::Not;
        made.range = {bang.start, operand->range.end};
        made.op = bang;
      });
      e->left = std::move(operand);
      return nest(std::move(e));
    }
    if (!at_punct("-"))
      return atom();
    const Bytes minus = take().range;
    if (peek().kind == TokenKind::Int)
      return integer(take().range, minus.start, true);
    if (peek().kind == TokenKind::Big)
      return big(take().range, minus.start, true);
    if (peek().kind == TokenKind::Float) {
      // The sign is part of the literal, so `-0.0` keeps it
      Node<Expr> literal = floating(take().range);
      literal->number = -literal->number;
      literal->range.start = minus.start;
      return literal;
    }
    Node<Expr> operand = unary();
    auto e = make_filled<Expr>([&](Expr &made) {
      made.kind = ExprKind::Negate;
      made.range = {minus.start, operand->range.end};
      made.op = minus;
    });
    e->left = std::move(operand);
    return nest(std::move(e));
  }

  /// Return the literal of the digits at `digits`, negated if `negative`,
  /// whose text starts at `start`
  [[nodiscard]] Node<Expr> integer(Bytes digits, std::size_t start,
                                   bool negative) {
    const std::string_view spelling =
        spec_.bytes.substr(digits.start, digits.end - digits.start);
    std::uint64_t magnitude = 0;
    const auto [end, ec] = std::from_chars(
        spelling.data(), spelling.data() + spelling.size(), magnitude);
    constexpr auto max =
        static_cast<std::uint64_t>(std::numeric_limits<std::int64_t>::max());
    const Bytes range{start, digits.end};
    if ((ec != std::errc()) || (magnitude > max + (negative ? 1 : 0))) {
      defer(ErrorCode::SourceNumber,
            "the integer is outside the signed 64-bit range", range);
      magnitude = 0;
    }
    const std::int64_t value = negative
                                   ? static_cast<std::int64_t>(0 - magnitude)
                                   : static_cast<std::int64_t>(magnitude);
    return make_filled<Expr>([&](Expr &made) {
      made.kind = ExprKind::Int;
      made.range = range;
      made.value = value;
    });
  }

  /// Return the bigint literal of the digits and suffix at `digits`, negated
  /// if `negative`, whose text starts at `start`
  [[nodiscard]] Node<Expr> big(Bytes digits, std::size_t start,
                               bool negative) const {
    const std::string_view spelling =
        spec_.bytes.substr(digits.start, digits.end - digits.start - 1);
    // The lexer took one or more digits before the suffix
    std::optional<String> parsed = parse_bigint(spelling);
    if (!parsed)
      std::unreachable();
    String text = std::move(*parsed);
    if (negative)
      text = negate_bigint(text);
    return make_filled<Expr>([&](Expr &made) {
      made.kind = ExprKind::BigInt;
      made.range = {start, digits.end};
      made.text = std::move(text);
    });
  }

  /// Return the float literal at `digits`, which must not overflow
  /// binary64; a subnormal value and underflow to zero are kept
  /// (spec/1.0/values.md, numbers)
  [[nodiscard]] Node<Expr> floating(Bytes digits) {
    const std::string_view spelling =
        spec_.bytes.substr(digits.start, digits.end - digits.start);
    const std::optional<double> value = parse_float(spelling);
    if (!value)
      defer(ErrorCode::SourceNumber, "the float is outside the binary64 range",
            digits);
    return make_filled<Expr>([&](Expr &made) {
      made.kind = ExprKind::Float;
      made.range = digits;
      made.number = value.value_or(0.0);
    });
  }

  Node<Expr> atom() {
    const Token &token = peek();
    switch (token.kind) {
    case TokenKind::Int: {
      const Bytes digits = take().range;
      return integer(digits, digits.start, false);
    }
    case TokenKind::Big: {
      const Bytes digits = take().range;
      return big(digits, digits.start, false);
    }
    case TokenKind::Float:
      return floating(take().range);
    case TokenKind::String: {
      Token &literal = take();
      return make_filled<Expr>([&](Expr &made) {
        made.kind = ExprKind::String;
        made.range = literal.range;
        made.text = std::move(literal.text);
      });
    }
    case TokenKind::Punct:
      if (at_punct("(")) {
        take();
        Node<Expr> e = expression();
        expect(")");
        return e;
      }
      break;
    case TokenKind::Name:
      if (at_name("true") || at_name("false")) {
        const bool truth = at_name("true");
        return make_filled<Expr>([&](Expr &made) {
          made.kind = ExprKind::Bool;
          made.range = take().range;
          made.truth = truth;
        });
      }
      if (at_punct("(", 1))
        return call();
      return path();
    case TokenKind::Break:
    case TokenKind::End:
      break;
    }
    syntax("expected an expression");
  }

  Node<Expr> call() {
    const Token &called = take();
    const std::string_view word = text(called);
    const Bytes name_range = called.range;
    take();
    // A span, since an array's iterators are pointers only in some libraries
    const std::span<const NamedFunction> all(functions);
    const auto known = std::ranges::find(all, word, &NamedFunction::name);
    const Function function =
        (known == all.end()) ? Function::Size : known->function;
    auto e = make_filled<Expr>([&](Expr &made) {
      made.kind = ExprKind::Call;
      made.function = function;
      made.op = name_range;
    });
    // The type of a rejected call is unknown, so preparation stops at it
    const auto reject = [&](ErrorCode code, std::string_view message) {
      e->rejected = true;
      defer(code, message, name_range);
    };
    if (known == all.end())
      reject(ErrorCode::SourceName, "unknown function");
    const bool quantifier =
        (function == Function::All) || (function == Function::Any);
    // Any call may have the binder form or arguments, whose number and
    // form are then checked
    if ((peek().kind == TokenKind::Name) && !at_name("true") &&
        !at_name("false") && at_name("in", 1)) {
      if (!quantifier && (function != Function::Sum))
        reject(ErrorCode::SourceType, "the function takes no binder");
      binder(*e);
    } else {
      if (quantifier)
        reject(ErrorCode::SourceType,
               "the function needs a binder, as in `all(x in a: p)`");
      e->left = expression();
      if (at_punct(","))
        reject(ErrorCode::SourceType, "the function takes one argument");
      while (at_punct(",")) {
        take();
        static_cast<void>(expression());
      }
    }
    e->range = {name_range.start, expect(")").range.end};
    return nest(std::move(e));
  }

  /// Parse `x in a [where p]: q` of a quantifier or sum `e`
  void binder(Expr &e) {
    e.binder = name();
    take();
    e.left = expression();
    if (at_name("where")) {
      take();
      e.filter = expression();
    }
    expect(":");
    e.right = expression();
  }

  Node<Expr> path() {
    auto e = make_filled<Expr>([&](Expr &made) { made.kind = ExprKind::Path; });
    e->head = name();
    std::size_t end = e->head.range.end;
    while (at_punct(".") || at_punct("[")) {
      if (at_punct(".")) {
        take();
        Name field = name();
        const Bytes range = field.range;
        e->steps.push_back({.field = std::move(field), .range = range});
      } else {
        const std::size_t open = take().range.start;
        Node<Expr> subscript = expression();
        const Bytes range{open, expect("]").range.end};
        e->steps.push_back({.subscript = std::move(subscript), .range = range});
      }
      end = e->steps.back().range.end;
    }
    e->range = {e->head.range.start, end};
    return nest(std::move(e));
  }

  const Text &spec_;
  Seq<Token> tokens_;
  std::size_t at_ = 0;
  std::size_t depth_ = 0;
  /// The first error of a well-formed construct, reported when there is no
  /// syntax error
  std::optional<Error> deferred_;
  /// Where the construct of `deferred_` starts
  std::size_t deferred_start_ = 0;
};

} // namespace

SpecSyntax parse_spec(const Text &spec) {
  return Parser(spec, tokenize(spec)).spec();
}

Node<Reader> parse_capture_reader(const Text &spec, Bytes range,
                                  std::size_t depth,
                                  std::optional<Error> &number) {
  return Parser(spec, tokenize(spec, range), depth).capture_reader(number);
}

Node<Reader> parse_capture_reader(const Text &spec, std::string_view decoded,
                                  std::span<const std::size_t> offsets,
                                  std::size_t depth,
                                  std::optional<Error> &number) {
  // Lex the decoded text, whose strings carry their decoded text, then move
  // every token to the reader-spec bytes it was decoded from
  Seq<Token> tokens = tokenize(Text{.origin = spec.origin, .bytes = decoded});
  for (Token &token : tokens)
    token.range = {.start = offsets[token.range.start],
                   .end = offsets[token.range.end]};
  return Parser(spec, std::move(tokens), depth).capture_reader(number);
}

} // namespace iris::detail
