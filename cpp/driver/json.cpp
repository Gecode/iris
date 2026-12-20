#include "json.hpp"

#include <iris/spec.hpp>

#include <array>
#include <charconv>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <set>
#include <span>
#include <string>
#include <system_error>
#include <utility>
#include <variant>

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

/// Return `text` with each byte that does not start a valid UTF-8 character
/// replaced by U+FFFD
std::string repair_utf8(std::string_view text) {
  std::string out;
  for (std::size_t i = 0; i < text.size();) {
    const std::size_t n = character_length(text, i);
    if (n == 0) {
      out += "\xef\xbf\xbd";
      ++i;
    } else {
      out += text.substr(i, n);
      i += n;
    }
  }
  return out;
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

/// Return the JSON of `span`, or null
std::string encode_span(const std::optional<Span> &span) {
  if (!span)
    return "null";
  return "{\"origin\":" + quote_json(repair_utf8(span->origin)) +
         ",\"start\":" + std::to_string(span->start) +
         ",\"end\":" + std::to_string(span->end) +
         ",\"line\":" + std::to_string(span->line) +
         ",\"column\":" + std::to_string(span->column) + "}";
}

/// Return the JSON of `path`
std::string encode_path(const Path &path) {
  std::string out = "[";
  for (std::size_t i = 0; i < path.size(); ++i) {
    if (i > 0)
      out += ',';
    if (const auto *name = std::get_if<std::string>(&path[i]))
      out += quote_json(repair_utf8(*name));
    else
      out += std::to_string(std::get<std::size_t>(path[i]));
  }
  return out + ']';
}

/// Append the canonical JSON of the values that `schema` describes when
/// they are present to `out`
void append_payload_schema(std::string &out, const Schema &schema);

/// Append the canonical JSON of `schema` to `out`: `{"optional": S}` when
/// its values may be absent
void append_schema(std::string &out, const Schema &schema) {
  if (!schema.optional()) {
    append_payload_schema(out, schema);
    return;
  }
  out += "{\"optional\":";
  append_payload_schema(out, schema);
  out += '}';
}

void append_payload_schema(std::string &out, const Schema &schema) {
  switch (schema.kind()) {
  case Kind::Int:
    if (const std::optional<int> places = schema.places())
      out += R"({"type":"int","places":)" + std::to_string(*places) + '}';
    else
      out += "\"int\"";
    return;
  case Kind::Float:
    out += "\"float\"";
    return;
  case Kind::String:
    out += "\"string\"";
    return;
  case Kind::BigInt:
    out += "\"bigint\"";
    return;
  case Kind::Bool:
    out += "\"bool\"";
    return;
  case Kind::Variant:
    // The arms that the schema shows, each a tag and its record
    out += "{\"variant\":[";
    for (std::size_t i = 0; i < schema.arms(); ++i) {
      if (i > 0)
        out += ',';
      out += '[' + quote_json(schema.tag(i)) + ',';
      append_schema(out, schema.arm(i));
      out += ']';
    }
    out += "]}";
    return;
  case Kind::Array:
    out += "{\"array\":";
    append_schema(out, schema.element());
    out += '}';
    return;
  case Kind::Matrix:
    out += "{\"matrix\":";
    append_schema(out, schema.element());
    out += '}';
    return;
  case Kind::Record:
    out += "{\"record\":[";
    for (std::size_t i = 0; i < schema.size(); ++i) {
      if (i > 0)
        out += ',';
      out += '[' + quote_json(schema.name(i)) + ',';
      append_schema(out, schema.field(i));
      out += ']';
    }
    out += "]}";
    return;
  }
}

/// Append the JSON number of `cell` to `out`
void append_cell(std::string &out, std::int64_t cell) {
  out += std::to_string(cell);
}

/// Append the JSON number of `cell` to `out`: the shortest spelling that
/// reads back as `cell`, with `.0` when it would read as an integer
void append_cell(std::string &out, double cell) {
  std::array<char, 32> buffer{};
  const std::to_chars_result result =
      std::to_chars(buffer.data(), buffer.data() + buffer.size(), cell);
  const std::string_view text(
      buffer.data(), static_cast<std::size_t>(result.ptr - buffer.data()));
  out += text;
  if (text.find_first_of(".e") == std::string_view::npos)
    out += ".0";
}

/// Append the canonical JSON of `matrix`, its shape and rows, to `out`
template <class Matrix>
void append_matrix(std::string &out, const Matrix &matrix) {
  out += "{\"shape\":[" + std::to_string(matrix.rows()) + ',' +
         std::to_string(matrix.columns()) + "],\"rows\":[";
  bool first_row = true;
  for (const auto row : matrix) {
    if (!first_row)
      out += ',';
    first_row = false;
    out += '[';
    bool first = true;
    for (const auto cell : row) {
      if (!first)
        out += ',';
      first = false;
      append_cell(out, cell);
    }
    out += ']';
  }
  out += "]}";
}

/// Append the canonical JSON of the bigint `matrix`, its shape and rows of
/// strings, to `out`
void append_matrix(std::string &out, const BigIntMatrix &matrix) {
  out += "{\"shape\":[" + std::to_string(matrix.rows()) + ',' +
         std::to_string(matrix.columns()) + "],\"rows\":[";
  for (std::size_t i = 0; i < matrix.rows(); ++i) {
    if (i > 0)
      out += ',';
    out += '[';
    for (std::size_t j = 0; j < matrix.columns(); ++j) {
      if (j > 0)
        out += ',';
      out += quote_json(matrix.cell(i, j));
    }
    out += ']';
  }
  out += "]}";
}

/// Append the canonical JSON of `value` to `out`: `null` when it is absent
void append_value(std::string &out, const Value &value);

/// Append the fields of the record `record` that are present to `out`,
/// each after a comma unless `first`
void append_fields(std::string &out, const Value &record, bool first) {
  for (const FieldValue field : record.fields()) {
    // An absent field is left out
    if (!field.value.present())
      continue;
    if (!first)
      out += ',';
    first = false;
    out += quote_json(field.name) + ':';
    append_value(out, field.value);
  }
}

/// Append the canonical JSON of `value` to `out`: `null` when it is absent
void append_value(std::string &out, const Value &value) {
  if (!value.present()) {
    out += "null";
    return;
  }
  switch (value.kind()) {
  case Kind::Int:
    out += std::to_string(value.integer());
    return;
  case Kind::Float:
    append_cell(out, value.number());
    return;
  case Kind::String:
    out += quote_json(value.text());
    return;
  case Kind::BigInt:
    // A string, which keeps every digit
    out += quote_json(value.bigint());
    return;
  case Kind::Bool:
    out += value.boolean() ? "true" : "false";
    return;
  case Kind::Variant:
    // An object with the tag first, then the fields of its arm
    out += "{\"$tag\":" + quote_json(value.tag());
    append_fields(out, value.arm(), false);
    out += '}';
    return;
  case Kind::Array: {
    out += '[';
    bool first = true;
    for (const Value element : value) {
      if (!first)
        out += ',';
      first = false;
      append_value(out, element);
    }
    out += ']';
    return;
  }
  case Kind::Matrix:
    if (value.schema().element().kind() == Kind::Float)
      append_matrix(out, value.float_matrix());
    else if (value.schema().element().kind() == Kind::BigInt)
      append_matrix(out, value.bigint_matrix());
    else
      append_matrix(out, value.int_matrix());
    return;
  case Kind::Record:
    out += '{';
    append_fields(out, value, true);
    out += '}';
    return;
  }
}

} // namespace

std::string encode_data(const Data &data) {
  std::string out =
      "{\"iris\":" + quote_json(Spec::language_version()) + ",\"schema\":";
  append_schema(out, data.schema());
  out += ",\"data\":";
  append_value(out, data.root());
  return out + "}\n";
}

std::string encode_instances(const Instances &instances) {
  std::string out = "{\"iris\":" + quote_json(Spec::language_version()) +
                    R"(,"schema":{"array":)";
  append_schema(out, instances.schema());
  out += "},\"data\":[";
  bool first = true;
  for (const Data &record : instances) {
    if (!first)
      out += ',';
    first = false;
    append_value(out, record.root());
  }
  return out + "]}\n";
}

std::string encode_catalog(const Catalog &catalog) {
  std::string out =
      "{\"iris\":" + quote_json(Spec::language_version()) + ",\"catalog\":[";
  bool first = true;
  for (const CatalogEntry &entry : catalog) {
    if (!first)
      out += ',';
    first = false;
    out += "{\"index\":" + std::to_string(entry.index());
    if (const std::optional<InstanceKey> &key = entry.key()) {
      if (key->kind() == Kind::Int)
        out += R"(,"key":{"type":"int","value":)" +
               std::to_string(key->integer()) + '}';
      else
        out += R"(,"key":{"type":"string","value":)" + quote_json(key->text()) +
               '}';
    }
    out += ",\"rejection\":";
    if (const std::optional<Error> &rejection = entry.rejection())
      append_error(out, *rejection);
    else
      out += "null";
    out += '}';
  }
  return out + "]}\n";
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

std::string quote_json(std::string_view text) {
  if (!valid_utf8(text))
    throw std::runtime_error("cannot serialize a string that is not UTF-8");
  static constexpr std::string_view hex = "0123456789abcdef";
  std::string out = "\"";
  for (const char c : text) {
    const auto byte = static_cast<unsigned char>(c);
    if ((c == '"') || (c == '\\')) {
      out += '\\';
      out += c;
    } else if (byte < 0x20) {
      out += "\\u00";
      out += hex[byte >> 4U];
      out += hex[byte & 15U];
    } else {
      out += c;
    }
  }
  return out + '"';
}

std::string encode_error(const Error &error) {
  std::string out;
  append_error(out, error);
  return out + '\n';
}

void append_error(std::string &out, const Error &error) {
  out += "{\"iris\":" + quote_json(Spec::language_version()) +
         ",\"code\":" + quote_json(code_name(error.code())) +
         ",\"class\":" + quote_json(class_name(error.error_class())) +
         ",\"message\":" + quote_json(repair_utf8(error.message())) +
         ",\"spec_span\":" + encode_span(error.spec_span()) +
         ",\"input_span\":" + encode_span(error.input_span()) +
         ",\"path\":" + (error.path() ? encode_path(*error.path()) : "null") +
         ",\"instance\":" +
         (error.instance() ? std::to_string(*error.instance()) : "null") +
         ",\"context\":[";
  for (std::size_t i = 0; i < error.context().size(); ++i) {
    const Witness &witness = error.context()[i];
    if (i > 0)
      out += ',';
    out += "{\"path\":" + encode_path(witness.path) +
           ",\"input_span\":" + encode_span(witness.input_span) + '}';
  }
  out += "]}";
}

} // namespace iris::driver
