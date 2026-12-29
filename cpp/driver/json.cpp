// The JSON options of the driver protocol: --params and --selector, and the
// message of a stop document. The other documents the driver writes come
// from the library (canonical_json).

#include "json.hpp"

#include <charconv>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <set>
#include <string>
#include <system_error>
#include <utility>

namespace iris::driver {

namespace {

/// Return the length of the valid UTF-8 character at position `i` of `text`,
/// or 0 if there is none
std::size_t character_length(std::string_view text, std::size_t i) {
  const auto first = static_cast<unsigned char>(text[i]);
  if (first < 0x80)
    return 1;
  std::uint32_t scalar = 0;
  std::size_t following = 0;
  std::uint32_t minimum = 0;
  if ((first >= 0xc2) && (first <= 0xdf)) {
    scalar = first & 0x1fU;
    following = 1;
    minimum = 0x80;
  } else if ((first >= 0xe0) && (first <= 0xef)) {
    scalar = first & 0x0fU;
    following = 2;
    minimum = 0x800;
  } else if ((first >= 0xf0) && (first <= 0xf4)) {
    scalar = first & 0x07U;
    following = 3;
    minimum = 0x10000;
  } else {
    return 0;
  }
  if (text.size() - i <= following)
    return 0;
  for (std::size_t j = 1; j <= following; ++j) {
    const auto c = static_cast<unsigned char>(text[i + j]);
    if ((c & 0xc0U) != 0x80U)
      return 0;
    scalar = (scalar << 6U) | (c & 0x3fU);
  }
  if ((scalar < minimum) || (scalar > 0x10ffff) ||
      ((scalar >= 0xd800) && (scalar <= 0xdfff)))
    return 0;
  return following + 1;
}

/// Test whether `text` is valid UTF-8
bool valid_utf8(std::string_view text) {
  for (std::size_t i = 0; i < text.size();) {
    const std::size_t n = character_length(text, i);
    if (n == 0)
      return false;
    i += n;
  }
  return true;
}

/// Append the UTF-8 encoding of Unicode scalar value `scalar` to `out`
void append_utf8(std::string &out, std::uint32_t scalar) {
  const auto byte = [&out](std::uint32_t b) {
    out += static_cast<char>(static_cast<unsigned char>(b));
  };
  if (scalar < 0x80) {
    byte(scalar);
  } else if (scalar < 0x800) {
    byte(0xc0U | (scalar >> 6U));
    byte(0x80U | (scalar & 0x3fU));
  } else if (scalar < 0x10000) {
    byte(0xe0U | (scalar >> 12U));
    byte(0x80U | ((scalar >> 6U) & 0x3fU));
    byte(0x80U | (scalar & 0x3fU));
  } else {
    byte(0xf0U | (scalar >> 18U));
    byte(0x80U | ((scalar >> 12U) & 0x3fU));
    byte(0x80U | ((scalar >> 6U) & 0x3fU));
    byte(0x80U | (scalar & 0x3fU));
  }
}

/// Return the value of hexadecimal digit `c`, or nothing if it is not one
std::optional<std::uint32_t> hex_digit(char c) {
  if ((c >= '0') && (c <= '9'))
    return static_cast<std::uint32_t>(c - '0');
  if ((c >= 'a') && (c <= 'f'))
    return static_cast<std::uint32_t>(c - 'a' + 10);
  if ((c >= 'A') && (c <= 'F'))
    return static_cast<std::uint32_t>(c - 'A' + 10);
  return std::nullopt;
}

/// Parser for the JSON documents of the driver's options: the flat string
/// map of parameters and the selector object. Anything else fails with the
/// misuse `failure`.
class OptionParser {
public:
  OptionParser(std::string_view json, std::string_view failure)
      : text_(json), failure_(failure) {}

  ParamPairs params() {
    if (!valid_utf8(text_))
      fail();
    expect('{');
    ParamPairs pairs;
    std::set<std::string> names;
    if (!take('}')) {
      do {
        std::string name = string();
        expect(':');
        std::string value = string();
        if (!names.insert(name).second)
          fail();
        pairs.emplace_back(std::move(name), std::move(value));
      } while (take(','));
      expect('}');
    }
    end();
    return pairs;
  }

  /// Return the selector of an object with exactly one member: `index`, a
  /// nonnegative signed 64-bit integer, `key_int`, a signed 64-bit
  /// integer, or `key_string`, a string
  Selector selector() {
    if (!valid_utf8(text_))
      fail();
    expect('{');
    const std::string name = string();
    expect(':');
    std::optional<Selector> selector;
    if (name == "key_string") {
      selector = Selector::key(std::string_view(string()));
    } else {
      const std::int64_t value = integer();
      if (name == "key_int")
        selector = Selector::key(value);
      else if ((name == "index") && (value >= 0) &&
               std::in_range<std::size_t>(value))
        selector = Selector::index(static_cast<std::size_t>(value));
      else
        fail();
    }
    expect('}');
    end();
    return std::move(*selector);
  }

private:
  std::string_view text_;
  std::string_view failure_;
  std::size_t pos_ = 0;

  [[noreturn]] void fail() const { throw Misuse(std::string(failure_)); }
  /// Fail unless only whitespace remains
  void end() {
    whitespace();
    if (pos_ != text_.size())
      fail();
  }
  /// Return a JSON integer: a number without a fraction or exponent, in
  /// the signed 64-bit range
  std::int64_t integer() {
    whitespace();
    const std::size_t start = pos_;
    if ((pos_ < text_.size()) && (text_[pos_] == '-'))
      ++pos_;
    const std::size_t digits = pos_;
    while ((pos_ < text_.size()) && (text_[pos_] >= '0') &&
           (text_[pos_] <= '9'))
      ++pos_;
    if ((pos_ == digits) || ((text_[digits] == '0') && (pos_ > digits + 1)))
      fail();
    if ((pos_ < text_.size()) &&
        ((text_[pos_] == '.') || (text_[pos_] == 'e') || (text_[pos_] == 'E')))
      fail();
    std::int64_t value = 0;
    const char *first = text_.data() + start;
    const char *last = text_.data() + pos_;
    const auto [end, error] = std::from_chars(first, last, value);
    if ((error != std::errc()) || (end != last))
      fail();
    return value;
  }
  void whitespace() {
    while ((pos_ < text_.size()) &&
           ((text_[pos_] == ' ') || (text_[pos_] == '\t') ||
            (text_[pos_] == '\r') || (text_[pos_] == '\n')))
      ++pos_;
  }
  bool take(char c) {
    whitespace();
    if ((pos_ == text_.size()) || (text_[pos_] != c))
      return false;
    ++pos_;
    return true;
  }
  void expect(char c) {
    if (!take(c))
      fail();
  }
  std::uint32_t hex_quad() {
    std::uint32_t value = 0;
    for (int i = 0; i < 4; ++i) {
      if (pos_ == text_.size())
        fail();
      const std::optional<std::uint32_t> digit = hex_digit(text_[pos_++]);
      if (!digit)
        fail();
      value = (value * 16) + *digit;
    }
    return value;
  }
  /// The Unicode escape after "\u", including a surrogate pair
  void unicode(std::string &out) {
    std::uint32_t scalar = hex_quad();
    if ((scalar >= 0xd800) && (scalar <= 0xdbff)) {
      if (text_.substr(pos_, 2) != "\\u")
        fail();
      pos_ += 2;
      const std::uint32_t low = hex_quad();
      if ((low < 0xdc00) || (low > 0xdfff))
        fail();
      scalar = 0x10000 + ((scalar - 0xd800) << 10U) + (low - 0xdc00);
    } else if ((scalar >= 0xdc00) && (scalar <= 0xdfff)) {
      fail();
    }
    append_utf8(out, scalar);
  }
  std::string string() {
    expect('"');
    std::string out;
    while (pos_ < text_.size()) {
      const char c = text_[pos_++];
      if (c == '"')
        return out;
      if (static_cast<unsigned char>(c) < 0x20)
        fail();
      if (c != '\\') {
        out += c;
        continue;
      }
      if (pos_ == text_.size())
        fail();
      switch (text_[pos_++]) {
      case '"':
        out += '"';
        break;
      case '\\':
        out += '\\';
        break;
      case '/':
        out += '/';
        break;
      case 'b':
        out += '\b';
        break;
      case 'f':
        out += '\f';
        break;
      case 'n':
        out += '\n';
        break;
      case 'r':
        out += '\r';
        break;
      case 't':
        out += '\t';
        break;
      case 'u':
        unicode(out);
        break;
      default:
        fail();
      }
    }
    fail();
  }
};

} // namespace

std::string json_string(std::string_view text) {
  constexpr std::string_view hexadecimal = "0123456789abcdef";
  std::string out = "\"";
  for (const char character : text) {
    const auto byte = static_cast<unsigned char>(character);
    if ((character == '"') || (character == '\\')) {
      out += '\\';
      out += character;
    } else if (byte < 0x20) {
      out += "\\u00";
      out += hexadecimal[byte >> 4U];
      out += hexadecimal[byte & 0x0fU];
    } else {
      out += character;
    }
  }
  out += '"';
  return out;
}

ParamPairs decode_params(std::string_view json) {
  return OptionParser(json, "params must be one JSON object with unique "
                            "string keys and string values")
      .params();
}

Selector decode_selector(std::string_view json) {
  return OptionParser(json,
                      "a selector must be one JSON object with exactly one "
                      "of index, key_int and key_string")
      .selector();
}

} // namespace iris::driver
