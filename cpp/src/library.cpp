#include <iris/library.hpp>

#include "bigint.hpp"
#include "diagnostics.hpp"
#include "lexer.hpp"
#include "libraries.hpp"
#include "memory.hpp"
#include "numbers.hpp"
#include "text.hpp"

#include <algorithm>
#include <charconv>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <limits>
#include <memory_resource>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <variant>

namespace iris {

namespace {

/// Test whether `name` is an identifier
bool is_name(std::string_view name) {
  return !name.empty() && (detail::is_letter(name[0]) || (name[0] == '_')) &&
         std::ranges::all_of(name, detail::is_alnum);
}

/// Append the literal of `text`, which a declaration reads back as `text`
void append_string(std::string &out, std::string_view text) {
  out += '"';
  for (const char c : text) {
    switch (c) {
    case '"':
      out += "\\\"";
      break;
    case '\\':
      out += "\\\\";
      break;
    case '\n':
      out += "\\n";
      break;
    case '\r':
      out += "\\r";
      break;
    case '\t':
      out += "\\t";
      break;
    default:
      if (static_cast<unsigned char>(c) < 0x20) {
        static constexpr std::string_view hex = "0123456789abcdef";
        const auto code = static_cast<unsigned char>(c);
        out += "\\u{";
        if (code >= 0x10)
          out += hex[code >> 4];
        out += hex[code & 0xf];
        out += '}';
      } else {
        out += c;
      }
    }
  }
  out += '"';
}

/// Append the literal of `value`, which a declaration reads back as `value`
void append_literal(std::string &out, const Library::Value &value) {
  struct Writer {
    std::string &out;
    void operator()(std::int64_t v) const { out += std::to_string(v); }
    void operator()(const Library::BigInt &v) const {
      out += v.digits;
      out += 'n';
    }
    void operator()(double v) const {
      if (std::isfinite(v)) {
        detail::FloatBuffer buffer{};
        out += detail::write_float(v, buffer);
      } else {
        out += std::isnan(v) ? "NaN" : ((v > 0) ? "inf" : "-inf");
      }
    }
    void operator()(const std::string &v) const { append_string(out, v); }
    void operator()(bool v) const { out += v ? "true" : "false"; }
  };
  std::visit(Writer{out}, value);
}

/// Return the canonical bigint of `digits`, an optional minus sign and
/// decimal digits, or nothing if it is not one
std::optional<std::string> canonical_bigint(std::string_view digits) {
  const std::string_view magnitude =
      digits.starts_with('-') ? digits.substr(1) : digits;
  if (magnitude.empty() || !std::ranges::all_of(magnitude, detail::is_digit))
    return std::nullopt;
  const std::optional<detail::String> parsed = detail::parse_bigint(digits);
  if (!parsed)
    return std::nullopt;
  return std::string(*parsed);
}

} // namespace

namespace detail {

/// Parses a portable library declaration (the grammar's `library_file`)
class LibraryParser {
public:
  LibraryParser(const detail::Text &text, detail::Seq<detail::Token> tokens)
      : text_(text), tokens_(std::move(tokens)) {}

  Library parse(Library library) {
    skip_break();
    keyword("library");
    const detail::Bytes name = this->name();
    separator();
    library.name_ = spelling(name);
    library.name_start_ = name.start;
    while (peek().kind != detail::TokenKind::End) {
      keyword("let");
      const detail::Bytes member = this->name();
      const std::string_view member_name = spelling(member);
      if ((member_name == "_") || detail::is_reserved(member_name))
        defer("a library constant cannot have a reserved name", member);
      for (const Library::Constant &constant : library.constants_)
        if (constant.name == member_name)
          defer("the library already declares this constant", member);
      punctuation("=");
      detail::Bytes at{};
      Library::Value value = literal(at);
      library.constants_.push_back(
          {.name = std::string(member_name), .value = std::move(value)});
      library.locations_.push_back({.name_start = member.start,
                                    .name_end = member.end,
                                    .value_start = at.start,
                                    .value_end = at.end});
      if (peek().kind != detail::TokenKind::End)
        separator();
    }
    if (deferred_)
      throw Error(std::move(*deferred_));
    return library;
  }

private:
  [[nodiscard]] const detail::Token &peek() const { return tokens_[at_]; }
  [[nodiscard]] std::string_view spelling(detail::Bytes range) const {
    return text_.bytes.substr(range.start, range.end - range.start);
  }
  [[nodiscard]] bool at(detail::TokenKind kind, std::string_view word) const {
    return (peek().kind == kind) && (spelling(peek().range) == word);
  }

  [[noreturn]] void fail(ErrorCode code, std::string_view message,
                         detail::Bytes range) const {
    throw detail::source_error(code, message, text_, range);
  }
  /// Keep the E-LIBRARY-CONSTANT `message` at `range`, unless an earlier
  /// one is kept. Parsing goes on, so that a later syntax error comes
  /// first, and throws the kept error once the declaration is well formed.
  void defer(std::string_view message, detail::Bytes range) {
    if (!deferred_)
      deferred_ = detail::source_error(ErrorCode::LibraryConstant, message,
                                       text_, range);
  }
  /// Fail at the current token, or at the zero-width end of the declaration
  /// or of a line that cannot end there
  [[noreturn]] void unexpected(std::string_view message) const {
    fail(ErrorCode::LibrarySyntax, message, peek().range);
  }

  void keyword(std::string_view word) {
    if (!at(detail::TokenKind::Name, word))
      unexpected("expected '" + std::string(word) + "'");
    at_++;
  }
  void punctuation(std::string_view punct) {
    if (!at(detail::TokenKind::Punct, punct))
      unexpected("expected '" + std::string(punct) + "'");
    at_++;
  }
  detail::Bytes name() {
    if (peek().kind != detail::TokenKind::Name)
      unexpected("expected a name");
    return tokens_[at_++].range;
  }
  /// Skip the line break at the cursor, if there is one
  void skip_break() {
    if (peek().kind == detail::TokenKind::Break)
      at_++;
  }
  /// A new line, or a comma and an optional new line
  void separator() {
    if (at(detail::TokenKind::Punct, ","))
      at_++;
    else if (peek().kind != detail::TokenKind::Break)
      unexpected("expected a new line or a comma");
    skip_break();
  }

  /// Read a signed number, a string or a boolean on the line of its name,
  /// and set `range` to its text, sign included
  Library::Value literal(detail::Bytes &range) {
    const detail::Token &first = peek();
    if (first.kind == detail::TokenKind::Break)
      unexpected("expected a literal on the same line");
    range = first.range;
    if (first.kind == detail::TokenKind::String) {
      at_++;
      return Library::Value(std::in_place_type<std::string>,
                            std::string_view(first.text));
    }
    if (at(detail::TokenKind::Name, "true") ||
        at(detail::TokenKind::Name, "false")) {
      at_++;
      return spelling(first.range) == "true";
    }
    const bool has_sign =
        at(detail::TokenKind::Punct, "+") || at(detail::TokenKind::Punct, "-");
    const bool negative = has_sign && (spelling(first.range) == "-");
    if (has_sign)
      at_++;
    const detail::Token &number = peek();
    const bool numeric = (number.kind == detail::TokenKind::Int) ||
                         (number.kind == detail::TokenKind::Big) ||
                         (number.kind == detail::TokenKind::Float);
    if (!numeric)
      unexpected("expected a literal");
    range.end = number.range.end;
    const std::string_view digits = spelling(number.range);
    const auto unrepresentable = [&] {
      defer("the literal is not representable", range);
    };
    at_++;
    switch (number.kind) {
    case detail::TokenKind::Int: {
      std::uint64_t magnitude = 0;
      const auto [end, ec] = std::from_chars(
          digits.data(), digits.data() + digits.size(), magnitude);
      constexpr auto max =
          static_cast<std::uint64_t>(std::numeric_limits<std::int64_t>::max());
      if ((ec != std::errc()) || (magnitude > max + (negative ? 1 : 0))) {
        unrepresentable();
        return std::int64_t{0};
      }
      return negative ? static_cast<std::int64_t>(0 - magnitude)
                      : static_cast<std::int64_t>(magnitude);
    }
    case detail::TokenKind::Big: {
      std::optional<detail::String> parsed =
          detail::parse_bigint(digits.substr(0, digits.size() - 1));
      if (!parsed)
        unexpected("expected a literal");
      detail::String canonical =
          negative ? detail::negate_bigint(*parsed) : std::move(*parsed);
      return Library::BigInt{.digits = std::string(canonical)};
    }
    default: {
      if (const std::optional<double> value = detail::parse_float(digits))
        return negative ? -*value : *value;
      unrepresentable();
      return 0.0;
    }
    }
  }

  const detail::Text &text_;
  detail::Seq<detail::Token> tokens_;
  std::size_t at_ = 0;
  /// The first constant error, which parse throws if no syntax error comes
  std::optional<Error> deferred_;
};

} // namespace detail

/*
 * The typed builder
 */

Library::Library(std::string name)
    : name_(std::move(name)), declaration_("library " + name_ + '\n'),
      origin_("<library " + name_ + '>'), name_start_(8) {}

void Library::add(std::string name, Value value) {
  Location location{.name_start = declaration_.size() + 4};
  declaration_ += "let ";
  declaration_ += name;
  location.name_end = declaration_.size();
  declaration_ += " = ";
  location.value_start = declaration_.size();
  append_literal(declaration_, value);
  location.value_end = declaration_.size();
  declaration_ += '\n';
  constants_.push_back({.name = std::move(name), .value = std::move(value)});
  locations_.push_back(location);
}

void Library::add_unsigned(std::string name, std::uint64_t value) {
  // The value wraps, and Spec::parse rejects it at its literal
  add(std::move(name), static_cast<std::int64_t>(value));
  Location &location = locations_.back();
  const std::string digits = std::to_string(value);
  declaration_.replace(location.value_start,
                       location.value_end - location.value_start, digits);
  location.value_end = location.value_start + digits.size();
  location.unrepresentable = true;
}

void Library::add_bigint(std::string name, std::string_view digits) {
  const std::optional<std::string> canonical = canonical_bigint(digits);
  add(std::move(name),
      BigInt{.digits = canonical.value_or(std::string(digits))});
  locations_.back().unrepresentable = !canonical;
}

/*
 * The portable declaration
 */

Library Library::parse(std::string_view text, std::string_view origin) {
  // A library outlives any read, so it allocates from the global heap
  const detail::MemoryScope scope(*std::pmr::new_delete_resource());
  const detail::NearestRounding rounding;
  const detail::Text declaration{.origin = origin, .bytes = text};
  if (const std::optional<std::size_t> bad = detail::find_invalid_utf8(text)) {
    const std::size_t size = detail::decode_character(text.substr(*bad)).size;
    throw detail::source_error(ErrorCode::SpecUtf8,
                               "the library declaration is not valid UTF-8",
                               declaration, {*bad, *bad + size});
  }
  detail::Seq<detail::Token> tokens;
  try {
    tokens = detail::tokenize(declaration);
  } catch (const Error &error) {
    // A character or string the lexer rejects is unexpected
    const Span &at = *error.spec_span();
    throw detail::source_error(ErrorCode::LibrarySyntax, "expected a literal",
                               declaration, {at.start, at.end});
  }
  Library library;
  library.declaration_ = std::string(text);
  library.origin_ = std::string(origin);
  library.parsed_ = true;
  return detail::LibraryParser(declaration, std::move(tokens))
      .parse(std::move(library));
}

std::expected<Library, Error> Library::try_parse(std::string_view text,
                                                 std::string_view origin) {
  try {
    return parse(text, origin);
  } catch (const Error &error) {
    return std::unexpected(error);
  }
}

namespace detail {

void LibraryAccess::check_constants(const Library &library) {
  if (library.parsed_)
    return;
  const std::span<const Library::Constant> constants = library.constants();
  for (std::size_t i = 0; i < constants.size(); i++) {
    const Library::Constant &constant = constants[i];
    if (!is_name(constant.name))
      throw name_error(library, i, "a library constant must have a name");
    for (std::size_t j = 0; j < i; j++)
      if (constants[j].name == constant.name)
        throw name_error(library, i,
                         "the library already declares this constant");
    if (library.locations_[i].unrepresentable)
      throw value_error(library, i, "the literal is not representable");
    if (const double *number = std::get_if<double>(&constant.value)) {
      if (!std::isfinite(*number))
        throw value_error(library, i, "a library float must be finite");
    }
    if (const std::string *text = std::get_if<std::string>(&constant.value);
        (text != nullptr) && find_invalid_utf8(*text))
      throw value_error(library, i, "a library string must be valid UTF-8");
  }
}

} // namespace detail

} // namespace iris
