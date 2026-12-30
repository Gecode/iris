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

/// The option words and `else`, which end a range that can stay open
/// (spec/1.0/reading.md, source)
constexpr std::array<std::string_view, 6> option_words{
    "subtract", "layout", "strict", "wrapped", "default", "else"};

/// The settings, which come before the statements that read
constexpr std::array<std::string_view, 5> setting_words{
    "format", "comment", "stop", "ignore", "separators"};

/// The scalar readers that are one keyword, which an adjustment may follow
/// after `int`
struct ScalarWord {
  std::string_view word;
  ReaderKind kind;
};
constexpr std::array<ScalarWord, 6> scalar_words{
    {{.word = "int", .kind = ReaderKind::Int},
     {.word = "float", .kind = ReaderKind::Float},
     {.word = "bigint", .kind = ReaderKind::BigInt},
     {.word = "word", .kind = ReaderKind::Word},
     {.word = "rest", .kind = ReaderKind::Rest},
     {.word = "raw", .kind = ReaderKind::Raw}}};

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
      if (syntax.instances && (at_declaration() || !at_name("format")))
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
    const Depth depth(depth_);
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
    if (at_declaration())
      return declaration();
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
        (std::ranges::find(setting_words, word) != setting_words.end()))
      return misplaced_setting();
    take();
    syntax("expected `:` or `=` after the name");
  }

  /// Parse `NAME: reader` or `NAME = expression`
  Node<Stmt> declaration() {
    auto stmt = make_filled<Stmt>([&](Stmt &made) { made.name = name(); });
    const bool read = text(take()) == ":";
    skip_break();
    if (read) {
      stmt->kind = StmtKind::Read;
      stmt->reader = reader();
    } else {
      stmt->kind = StmtKind::Compute;
      stmt->expr = expression();
    }
    return stmt;
  }

  /// Parse and reject the setting at the cursor, which is in a block
  Node<Stmt> misplaced_setting() {
    const Bytes keyword = peek().range;
    defer(ErrorCode::SourceContext, "a setting cannot occur inside a reader",
          keyword);
    SpecSyntax ignored;
    Placement placement;
    setting(ignored, placement);
    return rejected(keyword);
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
    Node<Stmt> stmt = sections_header();
    skip_break();
    while (!at_punct("}")) {
      if (peek().kind == TokenKind::End)
        syntax("expected `}`");
      arm(stmt->arms.emplace_back());
      separator(true);
    }
    take();
    return stmt;
  }

  /// Parse `sections` up to the brace that opens its arms
  Node<Stmt> sections_header() {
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
    return stmt;
  }

  /// Parse an arm of `sections` into `arm`
  void arm(Arm &arm) {
    const Depth depth(depth_);
    arm_header(arm);
    // Only an inline arm of a scalar has a default
    const bool default_allowed = !arm.after && at_scalar();
    arm.reader = reader();
    if (default_allowed && at_name("default"))
      arm_default(arm);
  }

  /// Parse the arm `arm` up to its reader. The words
  /// `optional`, `many` and `required` start it as modifiers.
  void arm_header(Arm &arm) {
    if (at_name("optional") || at_name("many")) {
      arm.modifier =
          at_name("optional") ? ArmModifier::Optional : ArmModifier::Many;
      arm.modifier_range = take().range;
    } else if (at_name("required")) {
      arm.modifier = ArmModifier::RequiredWhen;
      arm.modifier_range = take().range;
      if (!at_name("when"))
        syntax("expected `when`");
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
      return;
    }
    arm.labels = labels();
    if (at_name("keyed")) {
      arm.keyed = take().range;
      arm.lower = sum();
      expect("..");
      arm.upper = sum();
      expect_word("of");
    }
  }

  /// Parse `default ATOM` of the arm `arm`, of which preparation accepts
  /// only a bare literal
  void arm_default(Arm &arm) {
    take();
    const std::size_t start = peek().range.start;
    arm.default_value = atom();
    arm.default_range = {.start = start, .end = taken_end()};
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

  /// Return whether the grammar takes the next token as the start of a
  /// scalar reader. The name of a reader is one, whose definition preparation
  /// checks.
  [[nodiscard]] bool at_scalar() const {
    static constexpr std::array<std::string_view, 7> others{
        "line", "matrix", "if", "keyed", "choice", "chars", "raw"};
    return !at_punct("[") && !at_punct("{") &&
           ((peek().kind != TokenKind::Name) ||
            (std::ranges::find(others, text(peek())) == others.end()));
  }

  /// Parse a reader of one scalar, where the grammar takes no other
  Node<Reader> scalar() {
    if (!at_scalar())
      syntax("expected a scalar reader");
    return reader();
  }

  /// Parse one reader of any form
  Node<Reader> reader_body() {
    const Depth depth(depth_);
    const Token &first = peek();
    if (first.kind == TokenKind::Name) {
      const std::string_view word = text(first);
      if (word == "choice")
        return choice();
      if (word == "if")
        return conditional();
      if (word == "keyed")
        return keyed();
      if (word == "line")
        return line();
      if (word == "matrix")
        return matrix();
      if (Node<Reader> scalar = this->scalar(word))
        return scalar;
    }
    if (at_punct("{"))
      return block();
    if (at_punct("["))
      return repeat();
    return named_or_range();
  }

  /// Parse the scalar reader or `chars` that the keyword `word` at the
  /// cursor starts, or return null if it starts none
  Node<Reader> scalar(std::string_view word) {
    if (word == "decimal")
      return decimal();
    if (word == "layouts")
      return layouts();
    if (word == "one")
      return vocabulary();
    if (word == "chars")
      return chars();
    const auto known = std::ranges::find(scalar_words, word, &ScalarWord::word);
    if (known == scalar_words.end())
      return nullptr;
    auto reader = make_filled<Reader>([&](Reader &made) {
      made.kind = known->kind;
      made.range = take().range;
    });
    if (known->kind == ReaderKind::Int)
      adjustment(*reader);
    return reader;
  }

  /// Parse the name of a reader, or a range with or without a lower bound
  Node<Reader> named_or_range() {
    if (at_range())
      return range(nullptr);
    const TokenKind first = peek().kind;
    if (at_punct(",") || at_punct("}") || at_punct("]") || at_punct(")") ||
        (first == TokenKind::End) || (first == TokenKind::Break))
      syntax("expected a reader");
    Node<Expr> lower = sum();
    if (at_range())
      return range(std::move(lower));
    // A parenthesised name is an expression, not the name of a reader
    if ((first == TokenKind::Name) && (lower->kind == ExprKind::Path) &&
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
      branch(reader->branches.emplace_back());
      separator(true);
    }
    reader->range = {keyword.start, take().range.end};
    return reader;
  }

  /// Parse `["line"] "pattern" => tag { ... }` or `otherwise => tag { ... }`
  void branch(Branch &branch) {
    const Depth depth(depth_);
    branch_header(branch);
    branch.body = std::move(block()->body);
  }

  /// Parse the branch `branch` up to its block
  void branch_header(Branch &branch) {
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
    {
      const Depth depth(depth_);
      reader->element = block();
    }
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

  /// Return whether the upper bound of a range follows. An option word or
  /// `else` ends a range that can stay open; where a bound is `required`, a
  /// word is its name.
  [[nodiscard]] bool upper_ahead(bool required) const {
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
      return required || (std::ranges::find(option_words, text(token)) ==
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
    const bool required = exclusive || !lower;
    const Bytes op_range = op.range;
    Node<Expr> upper;
    if (upper_ahead(required))
      upper = sum();
    else if (required)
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

  /// How tightly the operators bind, from the loosest
  enum class Binding { Or, And, Compare, Sum, Product };

  Node<Expr> expression() { return operation(Binding::Or); }
  Node<Expr> sum() { return operation(Binding::Sum); }

  /// The operator at the cursor, a comparison operator or `is` included, and
  /// how tightly it binds
  struct Operator {
    Binding binding{};
    Comparison comparison{};
    Arithmetic arithmetic{};
    bool tag_test = false;
  };

  /// Return the binary operator at the cursor, if there is one
  [[nodiscard]] std::optional<Operator> operator_ahead() const {
    if (at_name("is"))
      return Operator{.binding = Binding::Compare, .tag_test = true};
    if (peek().kind != TokenKind::Punct)
      return std::nullopt;
    if (at_punct("||"))
      return Operator{.binding = Binding::Or};
    if (at_punct("&&"))
      return Operator{.binding = Binding::And};
    if (const std::optional<Comparison> op = comparison_ahead())
      return Operator{.binding = Binding::Compare, .comparison = *op};
    if (at_punct("+"))
      return Operator{.binding = Binding::Sum, .arithmetic = Arithmetic::Add};
    if (at_punct("-"))
      return Operator{.binding = Binding::Sum,
                      .arithmetic = Arithmetic::Subtract};
    if (at_punct("*"))
      return Operator{.binding = Binding::Product,
                      .arithmetic = Arithmetic::Multiply};
    if (at_punct("/"))
      return Operator{.binding = Binding::Product,
                      .arithmetic = Arithmetic::Divide};
    if (at_punct("%"))
      return Operator{.binding = Binding::Product,
                      .arithmetic = Arithmetic::Remainder};
    return std::nullopt;
  }

  /// Parse operands joined by operators that bind at least as tightly as
  /// `loosest`. All of them associate to the left, except that comparisons
  /// and tag tests do not chain. One function parses every operator, so that
  /// an expression in parentheses takes few frames of the stack. The range of
  /// an operation covers the parentheses around its operands.
  Node<Expr> operation(Binding loosest) {
    const std::size_t start = peek().range.start;
    Node<Expr> left = unary();
    // What follows an operation binds no tighter than its operator
    Binding tightest = Binding::Product;
    while (const std::optional<Operator> op = operator_ahead()) {
      if ((op->binding < loosest) || (op->binding > tightest))
        break;
      bound_nesting(depth_, left->height + 1);
      const Bytes op_range = take().range;
      skip_break();
      if (op->tag_test) {
        left = tag_test(op_range, std::move(left));
      } else {
        // The operators of the right operand bind tighter than this one
        const Depth depth(depth_);
        left = binary(*op, op_range, std::move(left),
                      (op->binding == Binding::Product)
                          ? unary()
                          : operation(static_cast<Binding>(
                                std::to_underlying(op->binding) + 1)));
      }
      left->range = {start, taken_end()};
      tightest = op->binding;
      if (op->binding == Binding::Compare) {
        if (comparison_ahead())
          syntax("comparisons do not chain");
        tightest = Binding::And;
      }
    }
    return left;
  }

  /// Return the operation `op`, which stands at `range`, on `left` and
  /// `right`
  [[nodiscard]] static Node<Expr> binary(const Operator &op, Bytes range,
                                         Node<Expr> left, Node<Expr> right) {
    auto e = make_filled<Expr>([&](Expr &made) {
      made.kind = (op.binding <= Binding::And)       ? ExprKind::Logical
                  : (op.binding == Binding::Compare) ? ExprKind::Compare
                                                     : ExprKind::Arithmetic;
      made.op = range;
      made.logical = (op.binding == Binding::Or) ? Logical::Or : Logical::And;
      made.comparison = op.comparison;
      made.arithmetic = op.arithmetic;
      made.height = std::max(left->height, right->height) + 1;
    });
    e->left = std::move(left);
    e->right = std::move(right);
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

  /// Parse the tag of `operand is tag`, whose `is` stands at `is`
  Node<Expr> tag_test(Bytes is, Node<Expr> operand) {
    Name tag = name();
    auto e = make_filled<Expr>([&](Expr &made) {
      made.kind = ExprKind::TagTest;
      made.head = std::move(tag);
      made.op = is;
      made.height = operand->height + 1;
    });
    e->left = std::move(operand);
    return e;
  }

  Node<Expr> unary() {
    if (at_punct("("))
      return parenthesised();
    if (!at_punct("!") && !at_punct("-"))
      return atom();
    const bool negative = at_punct("-");
    const Bytes op = take().range;
    const Depth depth(depth_);
    if (negative &&
        ((peek().kind == TokenKind::Int) || (peek().kind == TokenKind::Big) ||
         (peek().kind == TokenKind::Float)))
      return negative_literal(op);
    Node<Expr> e =
        negation(negative ? ExprKind::Negate : ExprKind::Not, op, unary());
    e->range = {op.start, taken_end()};
    return e;
  }

  /// Return the operation `kind`, whose operator stands at `op`, on
  /// `operand`
  [[nodiscard]] static Node<Expr> negation(ExprKind kind, Bytes op,
                                           Node<Expr> operand) {
    auto e = make_filled<Expr>([&](Expr &made) {
      made.kind = kind;
      made.op = op;
      made.height = operand->height + 1;
    });
    e->left = std::move(operand);
    return e;
  }

  /// Parse the number after the minus sign at `minus`, which is part of the
  /// literal and yet a level around the number
  Node<Expr> negative_literal(Bytes minus) {
    bound_nesting(depth_);
    const TokenKind kind = peek().kind;
    const Bytes digits = take().range;
    Node<Expr> literal;
    if (kind == TokenKind::Int) {
      literal = integer(digits, minus.start, true);
    } else if (kind == TokenKind::Big) {
      literal = big(digits, minus.start, true);
    } else {
      // The sign is part of the literal, so `-0.0` keeps it
      literal = floating(digits, minus.start);
      literal->number = -literal->number;
    }
    literal->height++;
    return literal;
  }

  /// Parse `( expression )`
  Node<Expr> parenthesised() {
    take();
    const Depth depth(depth_);
    Node<Expr> e = operation(Binding::Or);
    expect(")");
    e->height++;
    return e;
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

  /// Return the float literal of the digits at `digits`, whose text starts at
  /// `start`; it must not overflow binary64, but a subnormal value and
  /// underflow to zero are kept (spec/1.0/values.md, numbers)
  [[nodiscard]] Node<Expr> floating(Bytes digits, std::size_t start) {
    const std::string_view spelling =
        spec_.bytes.substr(digits.start, digits.end - digits.start);
    const std::optional<double> value = parse_float(spelling);
    const Bytes range{start, digits.end};
    if (!value)
      defer(ErrorCode::SourceNumber, "the float is outside the binary64 range",
            range);
    return make_filled<Expr>([&](Expr &made) {
      made.kind = ExprKind::Float;
      made.range = range;
      made.number = value.value_or(0.0);
    });
  }

  Node<Expr> atom() {
    bound_nesting(depth_);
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
    case TokenKind::Float: {
      const Bytes digits = take().range;
      return floating(digits, digits.start);
    }
    case TokenKind::String: {
      Token &literal = take();
      return make_filled<Expr>([&](Expr &made) {
        made.kind = ExprKind::String;
        made.range = literal.range;
        made.text = std::move(literal.text);
      });
    }
    case TokenKind::Punct:
      if (at_punct("("))
        return parenthesised();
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
    Node<Expr> e = called();
    const bool quantifier =
        (e->function == Function::All) || (e->function == Function::Any);
    // Any call may have the binder form or arguments, whose number and
    // form are then checked
    if ((peek().kind == TokenKind::Name) && !at_name("true") &&
        !at_name("false") && at_name("in", 1)) {
      if (!quantifier && (e->function != Function::Sum))
        reject(*e, ErrorCode::SourceType, "the function takes no binder");
      binder(*e);
    } else {
      if (quantifier)
        reject(*e, ErrorCode::SourceType,
               "the function needs a binder, as in `all(x in a: p)`");
      e->left = part(*e);
      if (at_punct(","))
        reject(*e, ErrorCode::SourceType, "the function takes one argument");
      while (at_punct(",")) {
        take();
        static_cast<void>(part(*e));
      }
    }
    e->range = {e->op.start, expect(")").range.end};
    return e;
  }

  /// Parse the function name and the opening parenthesis of a call
  Node<Expr> called() {
    const Token &called = take();
    const std::string_view word = text(called);
    take();
    // A span, since an array's iterators are pointers only in some libraries
    const std::span<const NamedFunction> all(functions);
    const auto known = std::ranges::find(all, word, &NamedFunction::name);
    auto e = make_filled<Expr>([&](Expr &made) {
      made.kind = ExprKind::Call;
      made.function = (known == all.end()) ? Function::Size : known->function;
      made.op = called.range;
    });
    if (known == all.end())
      reject(*e, ErrorCode::SourceName, "unknown function");
    return e;
  }

  /// Defer an error at the name of the call `e`, whose type is then unknown,
  /// so that preparation stops at it
  void reject(Expr &e, ErrorCode code, std::string_view message) {
    e.rejected = true;
    defer(code, message, e.op);
  }

  /// Parse an argument or another part of the call `e`, which is a level
  /// around it
  Node<Expr> part(Expr &e) {
    const Depth depth(depth_);
    Node<Expr> parsed = operation(Binding::Or);
    e.height = std::max(e.height, parsed->height + 1);
    return parsed;
  }

  /// Parse `x in a [where p]: q` of a quantifier or sum `e`
  void binder(Expr &e) {
    e.binder = name();
    take();
    e.left = part(e);
    if (at_name("where")) {
      take();
      e.filter = part(e);
    }
    expect(":");
    e.right = part(e);
  }

  Node<Expr> path() {
    auto e = make_filled<Expr>([&](Expr &made) { made.kind = ExprKind::Path; });
    e->head = name();
    std::size_t end = e->head.range.end;
    while (at_punct(".") || at_punct("[")) {
      bound_nesting(depth_, e->height + 1);
      if (at_punct("."))
        field(*e);
      else
        subscript(*e);
      end = e->steps.back().range.end;
    }
    e->range = {e->head.range.start, end};
    return e;
  }

  /// Parse the field `.name` of the path `e`
  void field(Expr &e) {
    take();
    Name field = name();
    const Bytes range = field.range;
    e.steps.push_back({.field = std::move(field), .range = range});
    e.height++;
  }

  /// Parse the subscript `[expression]` of the path `e`
  void subscript(Expr &e) {
    const std::size_t open = take().range.start;
    const std::size_t height = e.height + 1;
    PathStep &step = e.steps.emplace_back();
    step.subscript = part(e);
    e.height = std::max(e.height, height);
    step.range = {open, expect("]").range.end};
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

void stop_nesting() { throw ResourceStop("the reader spec nests too deeply"); }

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
