#include "syntax.hpp"

#include "lexer.hpp"
#include "text.hpp"

#include <algorithm>
#include <array>
#include <charconv>
#include <limits>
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

/// Option words, which end an open range
constexpr std::array<std::string_view, 6> option_words{
    "as", "layout", "subtract", "strict", "wrapped", "default"};

/// A reader, statement or setting keyword whose construct is still to come,
/// and the task that owns it
struct Pending {
  std::string_view word;
  std::string_view what;
  std::string_view task;
};

/// Readers that start with a keyword and are still to come
constexpr std::array<Pending, 13> pending_readers{{
    {"word", "the `word` reader", "v1-029"},
    {"rest", "the `rest` reader", "v1-029"},
    {"raw", "the `raw` reader", "v1-029"},
    {"one", "a vocabulary reader", "v1-031"},
    {"matrix", "a matrix reader", "v1-030"},
    {"float", "the `float` reader", "v1-032"},
    {"decimal", "the `decimal` reader", "v1-032"},
    {"layouts", "a layout reader", "v1-032"},
    {"if", "a conditional reader", "v1-032"},
    {"keyed", "a keyed reader", "v1-032"},
    {"bigint", "the `bigint` reader", "v1-033"},
    {"choice", "a choice reader", "v1-033"},
    {"chars", "the `chars` reader", "v1-034"},
}};

/// Statements and settings that start with a keyword and are still to come
constexpr std::array<Pending, 12> pending_statements{{
    {"type", "a named reader", "v1-029"},
    {"expect", "an `expect` statement", "v1-029"},
    {"skip", "a `skip blank lines` statement", "v1-029"},
    {"line", "a line pattern or line block statement", "v1-029"},
    {"comment", "the `comment` setting", "v1-029"},
    {"stop", "the `stop` setting", "v1-029"},
    {"ignore", "the `ignore blank lines` setting", "v1-029"},
    {"separators", "the `separators` setting", "v1-029"},
    {"sections", "a `sections` statement", "v1-031"},
    {"instances", "an `instances` block", "v1-034"},
    {"param", "a parameter", "v1-035"},
    {"library", "a library declaration", "v1-035"},
}};

/// Functions that are still to come
constexpr std::array<Pending, 11> pending_functions{{
    {"size", "the function `size`", "v1-029"},
    {"sum", "the function `sum`", "v1-029"},
    {"min", "the function `min`", "v1-029"},
    {"max", "the function `max`", "v1-029"},
    {"present", "the function `present`", "v1-031"},
    {"flatten", "the function `flatten`", "v1-031"},
    {"all", "the function `all`", "v1-031"},
    {"any", "the function `any`", "v1-031"},
    {"floor", "the function `floor`", "v1-032"},
    {"ceil", "the function `ceil`", "v1-032"},
    {"round", "the function `round`", "v1-032"},
}};

/// Return the entry of `word` in `table`, or null
template <std::size_t N>
const Pending *find_pending(const std::array<Pending, N> &table,
                            std::string_view word) {
  const auto *it = std::ranges::find(table, word, &Pending::word);
  return (it == table.end()) ? nullptr : it;
}

/// Counts the nesting of the construct being parsed
class Depth {
public:
  explicit Depth(std::size_t &depth) : depth_(depth) {
    if (++depth_ > max_nesting)
      throw ResourceStop("the reader spec nests too deeply");
  }
  ~Depth() { depth_--; }
  Depth(const Depth &) = delete;
  Depth &operator=(const Depth &) = delete;
  Depth(Depth &&) = delete;
  Depth &operator=(Depth &&) = delete;

private:
  std::size_t &depth_;
};

class Parser {
public:
  Parser(const Text &spec, Seq<Token> tokens)
      : spec_(spec), tokens_(std::move(tokens)) {}

  SpecSyntax spec() {
    SpecSyntax syntax;
    bool first = true;
    while (peek().kind != TokenKind::End) {
      if (at_setting("format")) {
        format(syntax, first);
      } else {
        syntax.body.push_back(statement());
      }
      first = false;
      separator(false);
    }
    return syntax;
  }

private:
  [[nodiscard]] const Token &peek(std::size_t ahead = 0) const {
    return tokens_[std::min(at_ + ahead, tokens_.size() - 1)];
  }
  Token &take() { return tokens_[std::min(at_++, tokens_.size() - 1)]; }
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
  /// Return whether the next tokens declare a name, as in `x:` or `x =`
  [[nodiscard]] bool at_declaration() const {
    return (peek().kind == TokenKind::Name) &&
           (at_punct(":", 1) || at_punct("=", 1));
  }
  /// Return whether the next token is the setting keyword `word`
  [[nodiscard]] bool at_setting(std::string_view word) const {
    return at_name(word) && !at_declaration();
  }

  [[noreturn]] void syntax(std::string_view message) const {
    throw source_error(ErrorCode::SourceSyntax, message, spec_, peek().range);
  }
  [[noreturn]] void pending(const Pending &entry, Bytes range) const {
    throw unsupported(entry.what, entry.task, spec_, range);
  }
  Token &expect(std::string_view p) {
    if (!at_punct(p))
      syntax("expected `" + std::string(p) + "`");
    return take();
  }
  Name name() {
    if (peek().kind != TokenKind::Name)
      syntax("expected a name");
    const Token &token = take();
    return {.text = String(text(token)), .range = token.range};
  }

  /// Parse `format "name"`, which comes first and once
  void format(SpecSyntax &syntax, bool first) {
    const Bytes keyword = take().range;
    if (peek().kind != TokenKind::String)
      syntax_error_string();
    Token &value = take();
    const Bytes setting{keyword.start, value.range.end};
    if (syntax.format)
      throw source_error(ErrorCode::SourceDuplicate,
                         "the format is already set", spec_, setting);
    if (!first)
      throw source_error(ErrorCode::SourceContext,
                         "the format setting must come first", spec_, setting);
    syntax.format = std::move(value.text);
  }
  [[noreturn]] void syntax_error_string() const { syntax("expected a string"); }

  /// Consume the separator after a statement, if one is needed
  void separator(bool in_block) {
    const Token &token = peek();
    if ((token.kind == TokenKind::End) || (in_block && at_punct("}")))
      return;
    if (at_punct(",")) {
      take();
      return;
    }
    if (!token.after_break)
      syntax("expected a newline or `,` after the statement");
  }

  Node<Stmt> statement() {
    const Token &first = peek();
    if (first.kind != TokenKind::Name)
      syntax("expected a statement");
    if (at_declaration()) {
      Name declared = name();
      const bool read = text(take()) == ":";
      auto stmt = make_node<Stmt>(
          Stmt{.kind = read ? StmtKind::Read : StmtKind::Compute,
               .name = std::move(declared)});
      if (read)
        stmt->reader = reader();
      else
        stmt->expr = expression();
      return stmt;
    }
    const std::string_view word = text(first);
    if (word == "let")
      return let();
    if (word == "check")
      return check();
    if (word == "format")
      throw source_error(ErrorCode::SourceContext,
                         "a setting cannot occur inside a reader", spec_,
                         first.range);
    if (const Pending *entry = find_pending(pending_statements, word))
      pending(*entry, first.range);
    take();
    syntax("expected `:` or `=` after the name");
  }

  Node<Stmt> let() {
    take();
    Name declared = name();
    expect("=");
    auto stmt = make_node<Stmt>(
        Stmt{.kind = StmtKind::Let, .name = std::move(declared)});
    stmt->expr = expression();
    return stmt;
  }

  Node<Stmt> check() {
    const Bytes keyword = take().range;
    auto stmt =
        make_node<Stmt>(Stmt{.kind = StmtKind::Check, .keyword = keyword});
    stmt->expr = expression();
    if (at_name("at"))
      pending({"at", "an explicit check location", "v1-030"}, peek().range);
    if (peek().kind != TokenKind::String)
      syntax("expected the message of the check");
    stmt->message = std::move(take().text);
    return stmt;
  }

  Node<Reader> reader() {
    const Depth depth(depth_);
    const Token &first = peek();
    if (first.kind == TokenKind::Name) {
      const std::string_view word = text(first);
      if (word == "int") {
        const Bytes range = take().range;
        no_adjustment();
        return make_node<Reader>(
            Reader{.kind = ReaderKind::Int, .range = range});
      }
      if (word == "line")
        return line();
      if (const Pending *entry = find_pending(pending_readers, word))
        pending(*entry, first.range);
    }
    if (at_punct("{"))
      return block();
    if (at_punct("["))
      return repeat();
    if (at_punct("..") || at_punct("..<"))
      return range(nullptr);
    if (at_punct(",") || at_punct("}") || at_punct("]") || at_punct(")") ||
        (first.kind == TokenKind::End) || first.after_break)
      syntax("expected a reader");
    Node<Expr> lower = sum();
    if (at_punct("..") || at_punct("..<"))
      return range(std::move(lower));
    if ((lower->kind == ExprKind::Path) && (lower->path.size() == 1))
      pending({"", "a named reader", "v1-029"}, lower->range);
    syntax("expected a reader");
  }

  /// Reject an adjustment after a scalar reader
  void no_adjustment() const {
    if (at_name("subtract"))
      pending({"subtract", "an adjustment", "v1-030"}, peek().range);
  }

  Node<Reader> line() {
    const Bytes keyword = take().range;
    if (peek().kind == TokenKind::String)
      pending({"line", "a line pattern", "v1-029"}, peek().range);
    if (at_name("of"))
      pending({"of", "a `line of` statement", "v1-029"}, keyword);
    auto line =
        make_node<Reader>(Reader{.kind = ReaderKind::Line, .range = keyword});
    line->element = reader();
    return line;
  }

  Node<Reader> block() {
    const std::size_t open = take().range.start;
    auto block = make_node<Reader>(Reader{.kind = ReaderKind::Block});
    while (!at_punct("}")) {
      if (peek().kind == TokenKind::End)
        syntax("expected `}`");
      block->body.push_back(statement());
      separator(true);
    }
    block->range = {open, take().range.end};
    return block;
  }

  Node<Reader> repeat() {
    const Bytes open = take().range;
    if (at_punct("]"))
      pending({"[]", "an open repetition", "v1-029"},
              {open.start, peek().range.end});
    if (at_name("until"))
      pending({"until", "a delimited repetition", "v1-029"}, peek().range);
    if (at_punct("..") || at_punct("..<"))
      pending({"..", "a count read from the input", "v1-029"}, peek().range);
    auto repeat = make_node<Reader>(Reader{.kind = ReaderKind::Repeat});
    repeat->count = expression();
    if (at_punct("..") || at_punct("..<"))
      pending({"..", "a count read from the input", "v1-029"},
              {repeat->count->range.start, peek().range.end});
    if (at_name("as"))
      pending({"as", "an index binding", "v1-029"}, peek().range);
    repeat->range = {open.start, expect("]").range.end};
    repeat->element = reader();
    return repeat;
  }

  /// Return whether an upper bound follows an open range
  [[nodiscard]] bool upper_ahead() const {
    const Token &token = peek();
    if (token.after_break)
      return false;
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
    no_adjustment();
    auto reader = make_node<Reader>(Reader{
        .kind = ReaderKind::Int, .range = range, .exclusive = exclusive});
    reader->lower = std::move(lower);
    reader->upper = std::move(upper);
    return reader;
  }

  Node<Expr> expression() {
    const Depth depth(depth_);
    Node<Expr> e = comparison();
    if (at_punct("&&") || at_punct("||"))
      pending({"&&", "a logical operator", "v1-031"}, peek().range);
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
      pending({"is", "a tag test", "v1-033"}, peek().range);
    const std::optional<Comparison> op = comparison_ahead();
    if (!op)
      return left;
    const Bytes op_range = take().range;
    Node<Expr> right = sum();
    if (comparison_ahead())
      syntax("comparisons do not chain");
    auto e =
        make_node<Expr>(Expr{.kind = ExprKind::Compare,
                             .range = {left->range.start, right->range.end},
                             .comparison = *op,
                             .op = op_range});
    e->left = std::move(left);
    e->right = std::move(right);
    return e;
  }

  Node<Expr> sum() {
    Node<Expr> e = unary();
    if (at_punct("+") || at_punct("-") || at_punct("*") || at_punct("/") ||
        at_punct("%"))
      pending({"+", "arithmetic", "v1-029"}, peek().range);
    return e;
  }

  Node<Expr> unary() {
    const Depth depth(depth_);
    if (at_punct("!"))
      pending({"!", "negation", "v1-031"}, peek().range);
    if (!at_punct("-"))
      return atom();
    const Bytes minus = take().range;
    if (peek().kind != TokenKind::Int)
      pending({"-", "unary minus on an expression", "v1-029"}, minus);
    return integer(take().range, minus.start, true);
  }

  /// Return the literal of the digits at `digits`, negated if `negative`,
  /// whose text starts at `start`
  [[nodiscard]] Node<Expr> integer(Bytes digits, std::size_t start,
                                   bool negative) const {
    const std::string_view spelling =
        spec_.bytes.substr(digits.start, digits.end - digits.start);
    std::uint64_t magnitude = 0;
    const auto [end, ec] = std::from_chars(
        spelling.data(), spelling.data() + spelling.size(), magnitude);
    constexpr auto max =
        static_cast<std::uint64_t>(std::numeric_limits<std::int64_t>::max());
    const Bytes range{start, digits.end};
    if ((ec != std::errc()) || (magnitude > max + (negative ? 1 : 0)))
      throw source_error(ErrorCode::SourceNumber,
                         "the integer is outside the signed 64-bit range",
                         spec_, range);
    const std::int64_t value = negative
                                   ? static_cast<std::int64_t>(0 - magnitude)
                                   : static_cast<std::int64_t>(magnitude);
    return make_node<Expr>(
        Expr{.kind = ExprKind::Int, .range = range, .value = value});
  }

  Node<Expr> atom() {
    const Token &token = peek();
    switch (token.kind) {
    case TokenKind::Int: {
      const Bytes digits = take().range;
      return integer(digits, digits.start, false);
    }
    case TokenKind::Big:
      pending({"", "a bigint literal", "v1-033"}, token.range);
    case TokenKind::Float:
      pending({"", "a float literal", "v1-032"}, token.range);
    case TokenKind::String:
      pending({"", "a string expression", "v1-032"}, token.range);
    case TokenKind::Punct:
      if (at_punct("(")) {
        take();
        Node<Expr> e = expression();
        expect(")");
        return e;
      }
      break;
    case TokenKind::Name:
      if (at_name("true") || at_name("false"))
        pending({"", "a boolean literal", "v1-031"}, token.range);
      if (at_punct("(", 1))
        return call();
      return path();
    case TokenKind::End:
      break;
    }
    syntax("expected an expression");
  }

  Node<Expr> call() {
    const Token &function = take();
    const std::string_view word = text(function);
    const Bytes name_range = function.range;
    take();
    if (word != "distinct") {
      if (const Pending *entry = find_pending(pending_functions, word))
        pending(*entry, name_range);
      throw source_error(ErrorCode::SourceName, "unknown function", spec_,
                         name_range);
    }
    if ((peek().kind == TokenKind::Name) && at_name("in", 1))
      pending({"", "an expression binder", "v1-031"}, peek().range);
    auto e =
        make_node<Expr>(Expr{.kind = ExprKind::Distinct, .op = name_range});
    e->left = expression();
    if (at_punct(","))
      throw source_error(ErrorCode::SourceType, "`distinct` takes one array",
                         spec_, name_range);
    e->range = {name_range.start, expect(")").range.end};
    return e;
  }

  Node<Expr> path() {
    auto e = make_node<Expr>(Expr{.kind = ExprKind::Path});
    e->path.push_back(name());
    while (at_punct(".")) {
      take();
      e->path.push_back(name());
    }
    if (at_punct("["))
      pending({"", "indexing", "v1-029"}, peek().range);
    e->range = {e->path.front().range.start, e->path.back().range.end};
    return e;
  }

  const Text &spec_;
  Seq<Token> tokens_;
  std::size_t at_ = 0;
  std::size_t depth_ = 0;
};

} // namespace

SpecSyntax parse_spec(const Text &spec) {
  return Parser(spec, tokenize(spec)).spec();
}

} // namespace iris::detail
