// The canonical documents of data, instances, catalogs and errors
// (spec/1.0/data.md, operation documents; spec/1.0/errors.md, structured
// errors). Values are written from the columns of their result. Rendering is
// not metered: it is linear in the result, unlike the dzn translation.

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

/// Return whether `c` is a character of ASCII that a JSON string holds as it
/// is
constexpr bool is_plain(char c) {
  const auto byte = static_cast<unsigned char>(c);
  return (byte >= 0x20) && (byte < 0x80) && (c != '"') && (c != '\\');
}

/// Append `text` to `out` as a JSON string. Data is UTF-8, but the origins,
/// messages and paths of an error may not be, so each byte that does not
/// start a valid UTF-8 character becomes U+FFFD.
void append_string(std::pmr::string &out, std::string_view text) {
  static constexpr std::string_view hex = "0123456789abcdef";
  out += '"';
  for (std::size_t i = 0; i < text.size();) {
    // Most text is long runs of ASCII that need no escape
    const std::size_t start = i;
    while ((i < text.size()) && is_plain(text[i]))
      ++i;
    out += text.substr(start, i - start);
    if (i == text.size())
      break;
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

/// Append `write(i)` for each i from `first` to before `last` to `out`, with
/// commas in between
template <class Write>
void append_list(std::pmr::string &out, std::size_t first, std::size_t last,
                 Write write) {
  for (std::size_t i = first; i < last; ++i) {
    if (i > first)
      out += ',';
    write(i);
  }
}

/// Writes the canonical JSON of the values of one result from its columns
class ValueWriter {
public:
  ValueWriter(std::pmr::string &out, const detail::Columns &columns)
      : out_(out), columns_(columns) {}

  /// Append the value at `row` of `column`: `null` when it is absent
  void value(std::size_t column, std::size_t row) {
    if (absent(column, row)) {
      out_ += "null";
      return;
    }
    const detail::SchemaNode &node = columns_.node(column);
    const detail::Column &values = columns_.columns[column];
    switch (node.kind) {
    case Kind::Int:
      append_integer(out_, values.ints[row]);
      return;
    case Kind::Float:
      append_float(out_, values.floats[row]);
      return;
    case Kind::String:
    case Kind::BigInt:
      // A bigint is a string too, which keeps every digit
      append_string(out_, values.text(row));
      return;
    case Kind::Bool:
      out_ += (values.ints[row] != 0) ? "true" : "false";
      return;
    case Kind::Variant: {
      // An object with the tag first, then the fields of its arm
      const std::size_t arm = values.tags[row];
      out_ += "{\"$tag\":";
      append_string(out_, node.names[arm]);
      fields(node.children[arm], values.rows[row], false);
      out_ += '}';
      return;
    }
    case Kind::Array:
      out_ += '[';
      elements(node.children.front(), values.offsets[row],
               values.offsets[row + 1]);
      out_ += ']';
      return;
    case Kind::Matrix:
      matrix(node.children.front(), values.shapes[row], values.offsets[row]);
      return;
    case Kind::Record:
      out_ += '{';
      fields(column, row, true);
      out_ += '}';
      return;
    }
  }

private:
  /// Return whether the value at `row` of `column` is absent
  [[nodiscard]] bool absent(std::size_t column, std::size_t row) const {
    return columns_.node(column).may_be_absent &&
           !columns_.columns[column].present[row];
  }

  /// Append the present fields of the record at `row` of `column`, each after
  /// a comma unless `first`
  void fields(std::size_t column, std::size_t row, bool first) {
    const detail::SchemaNode &node = columns_.node(column);
    for (std::size_t i = 0; i < node.names.size(); ++i) {
      if (absent(node.children[i], row))
        continue;
      if (!first)
        out_ += ',';
      first = false;
      append_string(out_, node.names[i]);
      out_ += ':';
      value(node.children[i], row);
    }
  }

  /// Append the values of `column` from row `first` to before `last`, with
  /// commas in between
  void elements(std::size_t column, std::size_t first, std::size_t last) {
    const detail::SchemaNode &node = columns_.node(column);
    if ((node.kind == Kind::Int) && !node.may_be_absent) {
      const detail::Seq<std::int64_t> &ints = columns_.columns[column].ints;
      append_list(out_, first, last,
                  [&](std::size_t i) { append_integer(out_, ints[i]); });
    } else {
      append_list(out_, first, last, [&](std::size_t i) { value(column, i); });
    }
  }

  /// Append the matrix of `shape` whose cells are the values of `column` from
  /// row `start`
  void matrix(std::size_t column, detail::Shape shape, std::size_t start) {
    out_ += "{\"shape\":[";
    append_integer(out_, shape.rows);
    out_ += ',';
    append_integer(out_, shape.columns);
    out_ += "],\"rows\":[";
    append_list(out_, 0, shape.rows, [&](std::size_t i) {
      const std::size_t first = start + (i * shape.columns);
      out_ += '[';
      elements(column, first, first + shape.columns);
      out_ += ']';
    });
    out_ += "]}";
  }

  std::pmr::string &out_;
  const detail::Columns &columns_;
};

/// Append the canonical JSON of the root record of `columns` to `out`
void append_data(std::pmr::string &out, const detail::Columns &columns) {
  ValueWriter(out, columns).value(0, 0);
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
  append_data(out, impl_->columns);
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
    append_data(out, *detail::DataAccess::columns(record.root()));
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
