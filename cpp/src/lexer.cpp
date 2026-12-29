#include "lexer.hpp"

#include "text.hpp"

#include <array>
#include <cstdint>

namespace iris::detail {

namespace {

/// The punctuation of the grammar, longest first so that the first match is
/// the longest
constexpr std::array<std::string_view, 25> punctuation{
    "..<", "..", "==", "!=", "<=", ">=", "&&", "||", "=>", "{", "}", "[", "]",
    "(",   ")",  ",",  ":",  ".",  "=",  "<",  ">",  "+",  "-", "*", "/"};

/// Return the value of the hexadecimal digit `c`, or nothing
std::optional<std::uint32_t> hex_digit(char c) {
  if (is_digit(c))
    return static_cast<std::uint32_t>(c - '0');
  if ((c >= 'a') && (c <= 'f'))
    return static_cast<std::uint32_t>(c - 'a' + 10);
  if ((c >= 'A') && (c <= 'F'))
    return static_cast<std::uint32_t>(c - 'A' + 10);
  return std::nullopt;
}

class Lexer {
public:
  /// A lexer of the bytes at `range` of `spec`
  Lexer(const Text &spec, Bytes range)
      : spec_(spec), bytes_(spec.bytes.substr(0, range.end)), at_(range.start) {
  }

  Seq<Token> tokens() {
    Seq<Token> tokens;
    // The open parentheses and brackets, inside which a break is a blank
    std::size_t depth = 0;
    while (true) {
      const std::optional<std::size_t> line_end = skip_trivia();
      if (line_end && (depth == 0))
        tokens.push_back(
            {.kind = TokenKind::Break, .range = {*line_end, *line_end}});
      if (at_ >= bytes_.size()) {
        tokens.push_back({.kind = TokenKind::End, .range = {at_, at_}});
        return tokens;
      }
      Token token = next();
      if (token.kind == TokenKind::Punct) {
        const char c = bytes_[token.range.start];
        if ((c == '(') || (c == '['))
          depth++;
        else if (((c == ')') || (c == ']')) && (depth > 0))
          depth--;
      }
      tokens.push_back(std::move(token));
    }
  }

private:
  /// Skip spaces, tabs, comments and line breaks, and return where the first
  /// line break starts, if there is one
  std::optional<std::size_t> skip_trivia() {
    std::optional<std::size_t> line_end;
    while (at_ < bytes_.size()) {
      const char c = bytes_[at_];
      if ((c == ' ') || (c == '\t')) {
        at_++;
      } else if (c == '\n') {
        line_end = line_end.value_or(at_);
        at_++;
      } else if ((c == '\r') && (at_ + 1 < bytes_.size()) &&
                 (bytes_[at_ + 1] == '\n')) {
        line_end = line_end.value_or(at_);
        at_ += 2;
      } else if (c == '#') {
        // A comment ends before a line break or a forbidden character,
        // which the next token reports
        while ((at_ < bytes_.size()) && !forbidden(at_) &&
               (bytes_[at_] != '\n') && (bytes_[at_] != '\r'))
          at_++;
      } else {
        break;
      }
    }
    return line_end;
  }

  /// Return whether the character at `at` cannot occur anywhere in a reader
  /// spec, strings and comments included: NUL, a vertical tab, a form feed
  /// or a CR that no LF follows (spec/1.0/reading.md, source)
  [[nodiscard]] bool forbidden(std::size_t at) const {
    const char c = bytes_[at];
    if (c == '\r')
      return (at + 1 >= bytes_.size()) || (bytes_[at + 1] != '\n');
    return (c == '\0') || (c == '\v') || (c == '\f');
  }

  [[noreturn]] void bad_character(std::size_t at) const {
    throw source_error(ErrorCode::SourceCharacter,
                       "this character cannot occur here", spec_,
                       {at, at + first_character(bytes_.substr(at)).size()});
  }

  Token next() {
    const std::size_t start = at_;
    const char c = bytes_[at_];
    if (is_letter(c) || (c == '_')) {
      while ((at_ < bytes_.size()) && is_alnum(bytes_[at_]))
        at_++;
      return {.kind = TokenKind::Name, .range = {start, at_}};
    }
    if (is_digit(c))
      return number();
    if (c == '"')
      return string();
    for (const std::string_view p : punctuation)
      if (bytes_.substr(at_).starts_with(p)) {
        at_ += p.size();
        return {.kind = TokenKind::Punct, .range = {start, at_}};
      }
    if ((c == '%') || (c == '!') || (c == '|')) {
      at_++;
      return {.kind = TokenKind::Punct, .range = {start, at_}};
    }
    bad_character(start);
  }

  /// Skip the digits at the cursor and return whether there were any
  bool digits() {
    const std::size_t start = at_;
    while ((at_ < bytes_.size()) && is_digit(bytes_[at_]))
      at_++;
    return at_ > start;
  }

  /// Return whether the cursor is at `c` followed by a digit
  [[nodiscard]] bool at_before_digit(char c) const {
    return (at_ + 1 < bytes_.size()) && (bytes_[at_] == c) &&
           is_digit(bytes_[at_ + 1]);
  }

  /// Return whether the cursor is at an exponent with digits
  [[nodiscard]] bool at_exponent() const {
    if ((at_ >= bytes_.size()) || !is_exponent(bytes_[at_]))
      return false;
    std::size_t p = at_ + 1;
    if ((p < bytes_.size()) && is_sign(bytes_[p]))
      p++;
    return (p < bytes_.size()) && is_digit(bytes_[p]);
  }

  Token number() {
    const std::size_t start = at_;
    digits();
    if ((at_ < bytes_.size()) && (bytes_[at_] == 'n')) {
      at_++;
      return {.kind = TokenKind::Big, .range = {start, at_}};
    }
    bool real = false;
    if (at_before_digit('.')) {
      at_++;
      digits();
      real = true;
    }
    if (at_exponent()) {
      at_++;
      if (is_sign(bytes_[at_]))
        at_++;
      digits();
      real = true;
    }
    return {.kind = real ? TokenKind::Float : TokenKind::Int,
            .range = {start, at_}};
  }

  /// Fail on the string that starts at `start` and is found invalid at
  /// `end`, unless the character before `end` is forbidden
  [[noreturn]] void bad_string(std::size_t start, std::size_t end,
                               std::string_view message) const {
    if (forbidden(end - 1))
      bad_character(end - 1);
    throw source_error(ErrorCode::SourceString, message, spec_, {start, end});
  }

  Token string() {
    const std::size_t start = at_++;
    String text;
    while (true) {
      if (at_ >= bytes_.size())
        bad_string(start, at_, "the string is not closed");
      const char c = bytes_[at_];
      if (c == '"') {
        at_++;
        return {.kind = TokenKind::String,
                .range = {start, at_},
                .text = std::move(text)};
      }
      if (forbidden(at_))
        bad_character(at_);
      if ((c == '\n') || (c == '\r'))
        throw source_error(ErrorCode::SourceString, "the string is not closed",
                           spec_, {start, bytes_.size()});
      if (static_cast<unsigned char>(c) < 0x20)
        bad_string(start, at_ + 1, "a string cannot contain this character");
      if (c != '\\') {
        text += c;
        at_++;
        continue;
      }
      escape(start, text);
    }
  }

  /// Decode the escape at the cursor into `text`
  void escape(std::size_t start, String &text) {
    at_++;
    if (at_ >= bytes_.size())
      bad_string(start, at_, "the string is not closed");
    const char e = bytes_[at_];
    const std::size_t end = at_ + first_character(bytes_.substr(at_)).size();
    switch (e) {
    case 'n':
      text += '\n';
      break;
    case 'r':
      text += '\r';
      break;
    case 't':
      text += '\t';
      break;
    case '"':
    case '\\':
      text += e;
      break;
    case 'u':
      unicode_escape(start, text);
      return;
    default:
      bad_string(start, end, "unknown escape");
    }
    at_++;
  }

  /// Decode the escape `\u{...}` whose `u` is at the cursor into `text`
  void unicode_escape(std::size_t start, String &text) {
    at_++;
    if ((at_ >= bytes_.size()) || (bytes_[at_] != '{'))
      bad_string(start, at_, "expected `{` after `\\u`");
    at_++;
    std::uint32_t value = 0;
    std::size_t count = 0;
    while (at_ < bytes_.size()) {
      const std::optional<std::uint32_t> digit = hex_digit(bytes_[at_]);
      if (!digit)
        break;
      if (count < 8)
        value = (value * 16) + *digit;
      count++;
      at_++;
    }
    if ((at_ >= bytes_.size()) || (bytes_[at_] != '}') || (count == 0) ||
        (count > 6))
      bad_string(start,
                 at_ < bytes_.size()
                     ? at_ + first_character(bytes_.substr(at_)).size()
                     : at_,
                 "a Unicode escape needs one to six hexadecimal digits");
    at_++;
    if ((value > 0x10ffff) || ((value >= 0xd800) && (value <= 0xdfff)))
      bad_string(start, at_, "the escape is not a Unicode scalar value");
    append_utf8(text, value);
  }

  const Text &spec_;
  std::string_view bytes_;
  std::size_t at_;
};

} // namespace

void append_utf8(String &text, std::uint32_t scalar) {
  if (scalar < 0x80) {
    text += static_cast<char>(scalar);
  } else if (scalar < 0x800) {
    text += static_cast<char>(0xc0 | (scalar >> 6));
    text += static_cast<char>(0x80 | (scalar & 0x3f));
  } else if (scalar < 0x10000) {
    text += static_cast<char>(0xe0 | (scalar >> 12));
    text += static_cast<char>(0x80 | ((scalar >> 6) & 0x3f));
    text += static_cast<char>(0x80 | (scalar & 0x3f));
  } else {
    text += static_cast<char>(0xf0 | (scalar >> 18));
    text += static_cast<char>(0x80 | ((scalar >> 12) & 0x3f));
    text += static_cast<char>(0x80 | ((scalar >> 6) & 0x3f));
    text += static_cast<char>(0x80 | (scalar & 0x3f));
  }
}

Seq<Token> tokenize(const Text &spec) {
  return Lexer(spec, {0, spec.bytes.size()}).tokens();
}

Seq<Token> tokenize(const Text &spec, Bytes range) {
  return Lexer(spec, range).tokens();
}

} // namespace iris::detail
