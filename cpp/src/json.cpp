// The canonical documents of data, instances, catalogs and errors
// (spec/1.0/data.md, operation documents; spec/1.0/errors.md, structured
// errors). Rendering copies the result once and is not metered: it is
// linear in the result, unlike the dzn translation.

#include <iris/data.hpp>
#include <iris/error.hpp>
#include <iris/instances.hpp>
#include <iris/spec.hpp>

#include "collect.hpp"
#include "columns.hpp"
#include "memory.hpp"

#include <array>
#include <charconv>
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <memory_resource>
#include <optional>
#include <string>
#include <string_view>
#include <variant>

namespace iris {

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

/// Append `text` to `out` as a JSON string. Data is UTF-8, but the origins,
/// messages and paths of an error may not be, so each byte that does not
/// start a valid UTF-8 character becomes U+FFFD.
void append_string(std::pmr::string &out, std::string_view text) {
  static constexpr std::string_view hex = "0123456789abcdef";
  out += '"';
  for (std::size_t i = 0; i < text.size();) {
    const std::size_t length = character_length(text, i);
    if (length == 0) {
      out += "\xef\xbf\xbd";
      ++i;
      continue;
    }
    const char c = text[i];
    const auto byte = static_cast<unsigned char>(c);
    if ((c == '"') || (c == '\\')) {
      out += '\\';
      out += c;
    } else if (byte < 0x20) {
      out += "\\u00";
      out += hex[byte >> 4U];
      out += hex[byte & 15U];
    } else {
      out += text.substr(i, length);
    }
    i += length;
  }
  out += '"';
}

/// Append the JSON number of the integer `value` to `out`
template <std::integral T> void append_integer(std::pmr::string &out, T value) {
  // Enough for the digits and sign of every 64-bit integer
  std::array<char, 24> digits{};
  const std::to_chars_result result =
      std::to_chars(digits.data(), digits.data() + digits.size(), value);
  out.append(digits.data(), result.ptr);
}

/// Append the JSON number of `value` to `out`: the shortest spelling that
/// reads back as `value`, with `.0` when it would read as an integer
void append_float(std::pmr::string &out, double value) {
  std::array<char, 32> buffer{};
  const std::to_chars_result result =
      std::to_chars(buffer.data(), buffer.data() + buffer.size(), value);
  const std::string_view text(
      buffer.data(), static_cast<std::size_t>(result.ptr - buffer.data()));
  out += text;
  if (text.find_first_of(".e") == std::string_view::npos)
    out += ".0";
}

/// Append the start of every operation document to `out`: the opening brace
/// and the language version
void append_envelope(std::pmr::string &out) {
  out += "{\"iris\":";
  append_string(out, Spec::language_version());
}

/// Append the JSON of `span`, or null, to `out`
void append_span(std::pmr::string &out, const std::optional<Span> &span) {
  if (!span) {
    out += "null";
    return;
  }
  out += "{\"origin\":";
  append_string(out, span->origin);
  out += ",\"start\":";
  append_integer(out, span->start);
  out += ",\"end\":";
  append_integer(out, span->end);
  out += ",\"line\":";
  append_integer(out, span->line);
  out += ",\"column\":";
  append_integer(out, span->column);
  out += '}';
}

/// Append the JSON of `path`, an array of names and indices, to `out`
void append_path(std::pmr::string &out, const Path &path) {
  out += '[';
  for (std::size_t i = 0; i < path.size(); ++i) {
    if (i > 0)
      out += ',';
    if (const auto *name = std::get_if<std::string>(&path[i]))
      append_string(out, *name);
    else
      append_integer(out, std::get<std::size_t>(path[i]));
  }
  out += ']';
}

/// Append the canonical error document of `error` to `out`
void append_error(std::pmr::string &out, const Error &error) {
  append_envelope(out);
  out += ",\"code\":";
  append_string(out, code_name(error.code()));
  out += ",\"class\":";
  append_string(out, class_name(error.error_class()));
  out += ",\"message\":";
  append_string(out, error.message());
  out += ",\"spec_span\":";
  append_span(out, error.spec_span());
  out += ",\"input_span\":";
  append_span(out, error.input_span());
  out += ",\"path\":";
  if (error.path())
    append_path(out, *error.path());
  else
    out += "null";
  out += ",\"instance\":";
  if (error.instance())
    append_integer(out, *error.instance());
  else
    out += "null";
  out += ",\"context\":[";
  for (std::size_t i = 0; i < error.context().size(); ++i) {
    const Witness &witness = error.context()[i];
    if (i > 0)
      out += ',';
    out += "{\"path\":";
    append_path(out, witness.path);
    out += ",\"input_span\":";
    append_span(out, witness.input_span);
    out += '}';
  }
  out += "]}";
}

void append_payload_schema(std::pmr::string &out, const Schema &schema);

/// Append the canonical JSON of `schema` to `out`: `{"optional": S}` when
/// its values may be absent
void append_schema(std::pmr::string &out, const Schema &schema) {
  if (!schema.optional()) {
    append_payload_schema(out, schema);
    return;
  }
  out += "{\"optional\":";
  append_payload_schema(out, schema);
  out += '}';
}

/// Append the canonical JSON of the values that `schema` describes when
/// they are present to `out`
void append_payload_schema(std::pmr::string &out, const Schema &schema) {
  switch (schema.kind()) {
  case Kind::Int:
    if (const std::optional<int> places = schema.places()) {
      out += R"({"type":"int","places":)";
      append_integer(out, *places);
      out += '}';
    } else {
      out += "\"int\"";
    }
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
      out += '[';
      append_string(out, schema.tag(i));
      out += ',';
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
      out += '[';
      append_string(out, schema.name(i));
      out += ',';
      append_schema(out, schema.field(i));
      out += ']';
    }
    out += "]}";
    return;
  }
}

/// Append the start of the JSON of a matrix of `rows` rows and `columns`
/// columns to `out`, up to the bracket that opens its rows
void open_matrix(std::pmr::string &out, std::size_t rows, std::size_t columns) {
  out += "{\"shape\":[";
  append_integer(out, rows);
  out += ',';
  append_integer(out, columns);
  out += "],\"rows\":[";
}

/// Append the JSON of the int or float `matrix`, its shape and rows, to
/// `out`
template <class Matrix>
void append_matrix(std::pmr::string &out, const Matrix &matrix) {
  open_matrix(out, matrix.rows(), matrix.columns());
  for (std::size_t i = 0; i < matrix.rows(); ++i) {
    if (i > 0)
      out += ',';
    out += '[';
    bool first = true;
    for (const auto cell : matrix[i]) {
      if (!first)
        out += ',';
      first = false;
      if constexpr (std::floating_point<decltype(cell)>)
        append_float(out, cell);
      else
        append_integer(out, cell);
    }
    out += ']';
  }
  out += "]}";
}

/// Append the JSON of the bigint `matrix`, its shape and rows of strings,
/// to `out`
void append_matrix(std::pmr::string &out, const BigIntMatrix &matrix) {
  open_matrix(out, matrix.rows(), matrix.columns());
  for (std::size_t i = 0; i < matrix.rows(); ++i) {
    if (i > 0)
      out += ',';
    out += '[';
    for (std::size_t j = 0; j < matrix.columns(); ++j) {
      if (j > 0)
        out += ',';
      append_string(out, matrix.cell(i, j));
    }
    out += ']';
  }
  out += "]}";
}

void append_value(std::pmr::string &out, const Value &value);

/// Append the fields of the record `record` that are present to `out`,
/// each after a comma unless `first`
void append_fields(std::pmr::string &out, const Value &record, bool first) {
  for (const FieldValue field : record.fields()) {
    // An absent field is left out
    if (!field.value.present())
      continue;
    if (!first)
      out += ',';
    first = false;
    append_string(out, field.name);
    out += ':';
    append_value(out, field.value);
  }
}

/// Append the canonical JSON of `value` to `out`: `null` when it is absent
void append_value(std::pmr::string &out, const Value &value) {
  if (!value.present()) {
    out += "null";
    return;
  }
  switch (value.kind()) {
  case Kind::Int:
    append_integer(out, value.integer());
    return;
  case Kind::Float:
    append_float(out, value.number());
    return;
  case Kind::String:
    append_string(out, value.text());
    return;
  case Kind::BigInt:
    // A string, which keeps every digit
    append_string(out, value.bigint());
    return;
  case Kind::Bool:
    out += value.boolean() ? "true" : "false";
    return;
  case Kind::Variant:
    // An object with the tag first, then the fields of its arm
    out += "{\"$tag\":";
    append_string(out, value.tag());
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
    switch (value.schema().element().kind()) {
    case Kind::Float:
      append_matrix(out, value.float_matrix());
      return;
    case Kind::BigInt:
      append_matrix(out, value.bigint_matrix());
      return;
    default:
      append_matrix(out, value.int_matrix());
      return;
    }
  case Kind::Record:
    out += '{';
    append_fields(out, value, true);
    out += '}';
    return;
  }
}

/// Append the JSON of the instance key `key` to `out`
void append_key(std::pmr::string &out, const InstanceKey &key) {
  if (key.kind() == Kind::Int) {
    out += R"({"type":"int","value":)";
    append_integer(out, key.integer());
  } else {
    out += R"({"type":"string","value":)";
    append_string(out, key.text());
  }
  out += '}';
}

} // namespace

std::pmr::string Data::canonical_json() const {
  std::pmr::memory_resource &memory = *impl_->columns.memory;
  const detail::MemoryScope scope(memory);
  std::pmr::string out(&memory);
  append_envelope(out);
  out += ",\"schema\":";
  append_schema(out, schema());
  out += ",\"data\":";
  append_value(out, root());
  out += '}';
  return out;
}

std::pmr::string Instances::canonical_json() const {
  std::pmr::memory_resource &memory = impl_->records.get_allocator().memory();
  const detail::MemoryScope scope(memory);
  std::pmr::string out(&memory);
  append_envelope(out);
  out += R"(,"schema":{"array":)";
  append_schema(out, schema());
  out += "},\"data\":[";
  bool first = true;
  for (const Data &record : *this) {
    if (!first)
      out += ',';
    first = false;
    append_value(out, record.root());
  }
  out += "]}";
  return out;
}

std::pmr::string Catalog::canonical_json() const {
  std::pmr::memory_resource &memory = impl_->entries.get_allocator().memory();
  const detail::MemoryScope scope(memory);
  std::pmr::string out(&memory);
  append_envelope(out);
  out += ",\"catalog\":[";
  bool first = true;
  for (const CatalogEntry &entry : *this) {
    if (!first)
      out += ',';
    first = false;
    out += "{\"index\":";
    append_integer(out, entry.index());
    if (const std::optional<InstanceKey> &key = entry.key()) {
      out += ",\"key\":";
      append_key(out, *key);
    }
    out += ",\"rejection\":";
    if (const std::optional<Error> &rejection = entry.rejection())
      append_error(out, *rejection);
    else
      out += "null";
    out += '}';
  }
  out += "]}";
  return out;
}

std::string Error::canonical_json() const {
  // Errors use the global heap
  std::pmr::string out(std::pmr::new_delete_resource());
  append_error(out, *this);
  return std::string(out);
}

} // namespace iris
