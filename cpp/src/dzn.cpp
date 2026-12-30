// dzn for read data (spec/1.0/data.md, dzn): a translation planned once
// from the result schema and validated whole, then rendered from the
// columns of the result.
//
// Each top-level field gets its own assignments. Scalars, records of
// scalars, simple choices and arrays of those keep their native form, and a
// scalar matrix becomes `array2d`. Any other array is a repeated level: its
// records split into one column per field, with the names joined by
// underscores, and each repeated level below the first gets one `_offsets`
// array that all its columns share. Every other value, a top-level record
// that is not a record of scalars and an empty record included, is outside
// the export subset.
//
// Rendering charges one unit of the read's remaining work for every value
// it reaches and every value it writes, so a resource stop is prompt.

#include <iris/data.hpp>

#include "columns.hpp"
#include "cursor.hpp"
#include "memory.hpp"
#include "numbers.hpp"

#include <algorithm>
#include <array>
#include <charconv>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <expected>
#include <memory_resource>
#include <optional>
#include <span>
#include <string>
#include <string_view>
#include <system_error>
#include <utility>

namespace iris {

namespace {

/// The reserved words of MiniZinc, which no exported name may be. The list
/// is frozen by the Specification, whatever MiniZinc version is installed.
constexpr std::array<std::string_view, 51> keywords{
    "ann",        "annotation", "any",    "array",     "bool",     "case",
    "constraint", "default",    "diff",   "div",       "else",     "elseif",
    "endif",      "enum",       "false",  "float",     "function", "if",
    "in",         "include",    "int",    "intersect", "let",      "list",
    "maximize",   "minimize",   "mod",    "not",       "of",       "op",
    "opt",        "output",     "par",    "predicate", "record",   "satisfy",
    "set",        "solve",      "string", "subset",    "superset", "symdiff",
    "test",       "then",       "true",   "tuple",     "type",     "union",
    "var",        "where",      "xor"};

/// Test whether `name` is a MiniZinc identifier that is not reserved
bool is_identifier(std::string_view name) {
  const auto letter = [](char c) {
    return ((c >= 'a') && (c <= 'z')) || ((c >= 'A') && (c <= 'Z'));
  };
  const auto alnum = [&](char c) {
    return letter(c) || ((c >= '0') && (c <= '9')) || (c == '_');
  };
  return !name.empty() && letter(name[0]) && std::ranges::all_of(name, alnum) &&
         (std::ranges::find(keywords, name) == keywords.end());
}

/// Test whether `schema` is a scalar, which may be optional
bool is_scalar(const Schema &schema) {
  switch (schema.kind()) {
  case Kind::Int:
  case Kind::BigInt:
  case Kind::Float:
  case Kind::String:
  case Kind::Bool:
    return true;
  default:
    return false;
  }
}

/// Test whether `schema` is a record, array, matrix or variant that is not
/// optional
bool is_required(const Schema &schema, Kind kind) {
  return (schema.kind() == kind) && !schema.optional();
}

/// One step from a value to the values below it: the field at `position`,
/// or every element of an array when it has no name
struct Step {
  std::string_view name{};
  std::size_t position = 0;
  bool each = false;
};

using Steps = detail::Seq<Step>;

/// Return `steps` and then `step`
Steps extended(const Steps &steps, Step step) {
  Steps result = steps;
  result.push_back(step);
  return result;
}

/// Return the export error `code` at the schema path of `steps`, which
/// names their fields
Error export_error(ErrorCode code, std::string message, const Steps &steps) {
  Path path;
  for (const Step &step : steps)
    if (!step.each)
      path.emplace_back(std::string(step.name));
  return {code, std::move(message), {.path = std::move(path)}};
}

/// Return `E-EXPORT-NAME` for `name`, which is no MiniZinc identifier or a
/// reserved one
Error bad_name(std::string_view name, const Steps &steps) {
  return export_error(ErrorCode::ExportName,
                      '\'' + std::string(name) +
                          "' is not a nonreserved MiniZinc identifier",
                      steps);
}

/// Return `E-EXPORT-SCHEMA` for an empty record, which no MiniZinc record
/// type has
Error empty_record(const Steps &steps) {
  return export_error(ErrorCode::ExportSchema,
                      "dzn has no form for an empty record", steps);
}

/// How one value is written in native form
enum class ElementKind {
  Scalar, ///< A scalar, or `<>` for an absent optional scalar
  Record, ///< A record literal of scalars and optional scalars
  Choice, ///< A simple choice's record literal: `tag`, then its fields
};

/// How one value is written, planned once for all values of a schema
struct Element {
  ElementKind kind = ElementKind::Scalar;
  /// The fields of a choice after `tag`, in first declaration order across
  /// arms
  detail::Seq<std::string_view> names{};
  /// For each arm of a choice, the position in `names` of each of its
  /// fields
  detail::Seq<detail::Seq<std::size_t>> slots{};
};

/// Where an assignment finds its values
enum class SourceKind {
  Value,   ///< The value at a path of fields
  Array,   ///< The array at a path of fields, element by element
  Matrix,  ///< The scalar matrix at a path of fields, as `array2d`
  Offsets, ///< For every array the path reaches, the number of elements
           ///< before it, then the total
  Column,  ///< Every element value the path reaches, in order
};

/// One `name = ...;` line of the document and where its values come from
struct Assignment {
  detail::String name;
  Steps steps;
  SourceKind source = SourceKind::Value;
  Element element{};
};

/// Plans the assignments of a document from the schema of the data
class Planner {
public:
  /// Return the assignments of every field of the record `root`, or throw
  /// the export error of the first value without a dzn form
  detail::Seq<Assignment> plan(const Schema &root) {
    for (std::size_t i = 0; i < root.size(); i++) {
      const std::string_view name = root.name(i);
      top(root.field(i), detail::String(name),
          Steps{Step{.name = name, .position = i}});
    }
    return std::move(assignments_);
  }

private:
  /// Plan the top-level value of `schema` at `steps` as `name`
  void top(const Schema &schema, detail::String name, const Steps &steps) {
    if (is_required(schema, Kind::Matrix)) {
      assign(std::move(name), steps, SourceKind::Matrix, {});
      return;
    }
    if (is_required(schema, Kind::Array)) {
      const Schema item = schema.element();
      const Steps each = extended(steps, Step{.each = true});
      if (std::optional<Element> element = native(item, each)) {
        assign(std::move(name), steps, SourceKind::Array, std::move(*element));
        return;
      }
      if (!is_required(item, Kind::Record) && !is_required(item, Kind::Array))
        name += "_values";
      level(item, name, each);
      return;
    }
    std::optional<Element> element = native(schema, steps);
    if (!element)
      throw export_error(ErrorCode::ExportSchema,
                         "dzn has no form for this value", steps);
    assign(std::move(name), steps, SourceKind::Value, std::move(*element));
  }

  /// Plan the values of `schema` that `steps` reach inside a repeated level
  /// as columns named after `name`
  void level(const Schema &schema, const detail::String &name,
             const Steps &steps) {
    if (is_required(schema, Kind::Record)) {
      if (schema.size() == 0)
        throw empty_record(steps);
      for (std::size_t i = 0; i < schema.size(); i++) {
        detail::String joined = name;
        joined += '_';
        joined += schema.name(i);
        level(schema.field(i), joined,
              extended(steps, Step{.name = schema.name(i), .position = i}));
      }
      return;
    }
    if (is_required(schema, Kind::Array)) {
      detail::String offsets = name;
      offsets += "_offsets";
      assign(std::move(offsets), steps, SourceKind::Offsets, {});
      const Schema item = schema.element();
      detail::String inner = name;
      if (!is_required(item, Kind::Record))
        inner += "_values";
      level(item, inner, extended(steps, Step{.each = true}));
      return;
    }
    std::optional<Element> element = native(schema, steps);
    if (!element)
      throw export_error(
          ErrorCode::ExportSchema,
          "dzn has no form for this value inside a repeated record", steps);
    assign(name, steps, SourceKind::Column, std::move(*element));
  }

  /// Add the assignment `name`, which must be a nonreserved MiniZinc
  /// identifier that no earlier assignment uses
  void assign(detail::String name, const Steps &steps, SourceKind source,
              Element element) {
    if (!is_identifier(name))
      throw bad_name(name, steps);
    if (std::ranges::any_of(assignments_, [&](const Assignment &assignment) {
          return assignment.name == name;
        }))
      throw export_error(
          ErrorCode::ExportName,
          "the name '" + std::string(name) + "' is already exported", steps);
    assignments_.push_back({.name = std::move(name),
                            .steps = steps,
                            .source = source,
                            .element = std::move(element)});
  }

  /// Return how values of `schema` at `steps` are written in native form: a
  /// scalar, an optional scalar, a nonempty record of those or a simple
  /// choice; nothing for any other value
  static std::optional<Element> native(const Schema &schema,
                                       const Steps &steps) {
    if (is_required(schema, Kind::Record)) {
      if (schema.size() == 0)
        throw empty_record(steps);
      for (std::size_t i = 0; i < schema.size(); i++)
        if (!is_scalar(schema.field(i)))
          return std::nullopt;
      for (std::size_t i = 0; i < schema.size(); i++)
        if (!is_identifier(schema.name(i)))
          throw bad_name(
              schema.name(i),
              extended(steps, Step{.name = schema.name(i), .position = i}));
      return Element{.kind = ElementKind::Record};
    }
    if (is_required(schema, Kind::Variant))
      return choice(schema, steps);
    if (is_scalar(schema))
      return Element{.kind = ElementKind::Scalar};
    return std::nullopt;
  }

  /// Return the record literal that exports the simple choice `schema` at
  /// `steps`. Fails for a field named `tag`, a field name that a record
  /// literal cannot use, a payload that is not a scalar or optional scalar,
  /// and a field with different types in two arms.
  static Element choice(const Schema &schema, const Steps &steps) {
    Element element{.kind = ElementKind::Choice};
    // The kind of each name, as its first arm declares it: a decimal is its
    // int, and an optional scalar is its scalar
    detail::Seq<Kind> types;
    for (std::size_t a = 0; a < schema.arms(); a++) {
      const Schema arm = schema.arm(a);
      detail::Seq<std::size_t> slots;
      for (std::size_t i = 0; i < arm.size(); i++) {
        const std::string_view name = arm.name(i);
        const Schema field = arm.field(i);
        const Steps path = extended(steps, Step{.name = name, .position = i});
        if (name == "tag")
          throw export_error(ErrorCode::ExportName,
                             "a choice's field cannot be named 'tag'", path);
        if (!is_identifier(name))
          throw bad_name(name, path);
        if (!is_scalar(field))
          throw export_error(ErrorCode::ExportSchema,
                             "a choice exports only scalar fields", steps);
        const Kind type = field.kind();
        const auto known = std::ranges::find(element.names, name);
        if (known == element.names.end()) {
          slots.push_back(element.names.size());
          element.names.push_back(name);
          types.push_back(type);
          continue;
        }
        const auto slot =
            static_cast<std::size_t>(known - element.names.begin());
        if (types[slot] != type)
          throw export_error(ErrorCode::ExportSchema,
                             "a choice's field has different types in two arms",
                             steps);
        slots.push_back(slot);
      }
      element.slots.push_back(std::move(slots));
    }
    return element;
  }

  detail::Seq<Assignment> assignments_;
};

/// Write the shortest decimal of `value` that reads back as it into
/// `text`, in the notation of Python's repr, and return it
std::string_view shortest(double value, std::array<char, 40> &text) {
  if (value == 0.0)
    return std::signbit(value) ? "-0.0" : "0.0";
  const double magnitude = std::fabs(value);
  // The digits before the point of a number from 1 on, counted by
  // comparison with exact powers of ten, which log10 can round past
  int initial = 1;
  if ((magnitude >= 1.0) && (magnitude < 1e17)) {
    double boundary = 10.0;
    while (magnitude >= boundary) {
      initial++;
      boundary *= 10.0;
    }
  }
  // The fewest significant digits, from there, that read back as the value
  std::array<char, 40> rounded{};
  std::string_view digits;
  int exponent = 0;
  int precision = initial;
  for (; precision <= 17; precision++) {
    const auto [end, ec] =
        std::to_chars(rounded.data(), rounded.data() + rounded.size(),
                      magnitude, std::chars_format::scientific, precision - 1);
    const std::string_view written(rounded.data(), end);
    double back = 0.0;
    std::from_chars(written.data(), written.data() + written.size(), back);
    if ((precision == 17) || (back == magnitude)) {
      const std::size_t e = written.find('e');
      digits = written.substr(0, e);
      // The exponent has a sign, which from_chars takes only when negative
      std::from_chars(written.data() + e + (written[e + 1] == '+' ? 2 : 1),
                      written.data() + written.size(), exponent);
      break;
    }
  }
  // The significant digits without the point and trailing zeros
  std::array<char, 20> significant{};
  std::size_t count = 0;
  for (const char c : digits)
    if (c != '.')
      significant[count++] = c;
  while ((count > 1) && (significant[count - 1] == '0'))
    count--;
  const std::string_view kept(significant.data(), count);
  std::size_t at = 0;
  const auto put = [&](std::string_view part) {
    std::ranges::copy(part, text.data() + at);
    at += part.size();
  };
  if (std::signbit(value))
    put("-");
  if ((exponent < -4) || (exponent >= precision)) {
    put(kept.substr(0, 1));
    if (kept.size() > 1) {
      put(".");
      put(kept.substr(1));
    }
    put(exponent < 0 ? "e-" : "e+");
    const int shown = (exponent < 0) ? -exponent : exponent;
    if (shown < 10)
      put("0");
    std::array<char, 4> power{};
    const auto [end, ec] =
        std::to_chars(power.data(), power.data() + power.size(), shown);
    put(std::string_view(power.data(), end));
  } else {
    const int point = exponent + 1;
    if (point <= 0) {
      put("0.");
      for (int i = 0; i < -point; i++)
        put("0");
      put(kept);
    } else if (const auto whole = static_cast<std::size_t>(point);
               whole >= kept.size()) {
      put(kept);
      for (std::size_t i = kept.size(); i < whole; i++)
        put("0");
      put(".0");
    } else {
      put(kept.substr(0, whole));
      put(".");
      put(kept.substr(whole));
    }
  }
  return {text.data(), at};
}

/// Thrown at a string that holds NUL, which MiniZinc ends the string at
struct UnwritableText {};

/// Find the first string with NUL below `value` in result order, extend
/// `path` to it, and return whether there is one
bool find_nul(const Value &value, Path &path, detail::Work &work) {
  work.charge();
  if (!value.present())
    return false;
  switch (value.kind()) {
  case Kind::String:
    return value.text().contains('\0');
  case Kind::Record:
  case Kind::Variant: {
    const Fields fields(value);
    for (const FieldValue field : fields) {
      path.emplace_back(std::string(field.name));
      if (find_nul(field.value, path, work))
        return true;
      path.pop_back();
    }
    return false;
  }
  case Kind::Array:
    for (std::size_t i = 0; i < value.size(); i++) {
      path.emplace_back(i);
      if (find_nul(value[i], path, work))
        return true;
      path.pop_back();
    }
    return false;
  default:
    return false;
  }
}

/// Writes the planned assignments from the columns of a result, charging
/// the remaining work of the read
class Renderer {
public:
  Renderer(std::pmr::string &out, const detail::Columns &columns,
           detail::Work &work)
      : out_(out), columns_(columns), work_(work) {}

  /// Write `assignments` with the values that their steps reach from the
  /// root record
  void render(const detail::Seq<Assignment> &assignments) {
    for (const Assignment &assignment : assignments) {
      out_ += assignment.name;
      out_ += " = ";
      detail::Selection at = selected(assignment.steps);
      switch (assignment.source) {
      case SourceKind::Value:
        element(assignment.element, at.column, at.first);
        break;
      case SourceKind::Array:
        at.cross(columns_);
        elements(assignment.element, at);
        break;
      case SourceKind::Matrix:
        matrix(detail::DataAccess::value(&columns_, at.column, at.first));
        break;
      case SourceKind::Offsets:
        offsets(at);
        break;
      case SourceKind::Column:
        elements(assignment.element, at);
        break;
      }
      out_ += ";\n";
    }
  }

private:
  /// Return the rows that `steps` reach from the root record. The steps pass
  /// only required values, so the rows are consecutive ones of a column.
  detail::Selection selected(std::span<const Step> steps) {
    detail::Selection at{.column = 0, .first = 0, .last = 1};
    for (const Step &step : steps) {
      if (step.each) {
        at.cross(columns_);
        work_.charge(at.last - at.first);
      } else {
        at.field(columns_, step.position);
      }
    }
    return at;
  }

  /// Write the rows `at` as a list of values that `element` plans
  void elements(const Element &element, const detail::Selection &at) {
    const detail::SchemaNode &node = columns_.node(at.column);
    if ((node.kind == Kind::Int) && !node.may_be_absent) {
      const std::size_t size = at.last - at.first;
      work_.charge(size);
      integers(std::span<const std::int64_t>(columns_.columns[at.column].ints)
                   .subspan(at.first, size));
      return;
    }
    list(at.last - at.first, [&](std::size_t i) {
      this->element(element, at.column, at.first + i);
    });
  }

  /// Write `[a, b, ...]` of `values`
  void integers(std::span<const std::int64_t> values) {
    out_ += '[';
    std::array<char, 26> text{',', ' '};
    // The first integer has no separator before it
    std::size_t start = 2;
    for (const std::int64_t value : values) {
      const auto [end, ec] =
          std::to_chars(text.data() + 2, text.data() + text.size(), value);
      out_.append(text.data() + start, end);
      start = 0;
    }
    out_ += ']';
  }

  /// Write the number of elements before each of the arrays `at`, then the
  /// total
  void offsets(const detail::Selection &at) {
    work_.charge(at.last - at.first + 1);
    const detail::Seq<std::size_t> &offsets =
        columns_.columns[at.column].offsets;
    list(at.last - at.first + 1, [&](std::size_t i) {
      integer(
          static_cast<std::int64_t>(offsets[at.first + i] - offsets[at.first]));
    });
  }

  /// Write `[a, b, ...]` of `size` items, each by `item`
  template <class Item> void list(std::size_t size, Item item) {
    out_ += '[';
    for (std::size_t i = 0; i < size; i++) {
      if (i > 0)
        out_ += ", ";
      item(i);
    }
    out_ += ']';
  }

  /// Write `array2d(1..r, 1..c, [...])` with the cells in row order
  void matrix(const Value &value) {
    std::size_t rows = 0;
    std::size_t columns = 0;
    const auto head = [&] {
      out_ += "array2d(1..";
      integer(static_cast<std::int64_t>(rows));
      out_ += ", 1..";
      integer(static_cast<std::int64_t>(columns));
      out_ += ", ";
    };
    switch (value.schema().element().kind()) {
    case Kind::Int: {
      const IntMatrix cells = value.int_matrix();
      rows = cells.rows();
      columns = cells.columns();
      head();
      list(cells.cells().size(), [&](std::size_t i) {
        work_.charge();
        integer(cells.cells()[i]);
      });
      break;
    }
    case Kind::Float: {
      const FloatMatrix cells = value.float_matrix();
      rows = cells.rows();
      columns = cells.columns();
      head();
      list(cells.cells().size(), [&](std::size_t i) {
        work_.charge();
        number(cells.cells()[i]);
      });
      break;
    }
    default: {
      const BigIntMatrix cells = value.bigint_matrix();
      rows = cells.rows();
      columns = cells.columns();
      head();
      list(rows * columns, [&](std::size_t i) {
        work_.charge();
        quoted(cells.cell(i / columns, i % columns));
      });
      break;
    }
    }
    out_ += ')';
  }

  /// Write the value at `row` of `column` as `element` plans it
  void element(const Element &element, std::size_t column, std::size_t row) {
    switch (element.kind) {
    case ElementKind::Scalar:
      scalar(column, row);
      return;
    case ElementKind::Record: {
      out_ += '(';
      const detail::SchemaNode &node = columns_.node(column);
      for (std::size_t i = 0; i < node.names.size(); i++) {
        if (i > 0)
          out_ += ", ";
        out_ += node.names[i];
        out_ += ": ";
        scalar(node.children[i], row);
      }
      out_ += ')';
      return;
    }
    case ElementKind::Choice:
      choice(element, column, row);
      return;
    }
  }

  /// Write a choice's record literal, with `<>` for each field that its
  /// selected arm does not declare
  void choice(const Element &element, std::size_t column, std::size_t row) {
    work_.charge();
    const detail::SchemaNode &node = columns_.node(column);
    const std::size_t arm = columns_.columns[column].tags[row];
    const std::size_t record = columns_.columns[column].rows[row];
    const detail::SchemaNode &fields = columns_.node(node.children[arm]);
    // A schema with a known arm shows that arm alone
    const detail::Seq<std::size_t> &slots =
        element.slots[node.known_arm ? 0 : arm];
    detail::Seq<std::size_t> members(element.names.size(), detail::no_node);
    for (std::size_t i = 0; i < slots.size(); i++)
      members[slots[i]] = fields.children[i];
    out_ += "(tag: ";
    quoted(node.names[arm]);
    for (std::size_t i = 0; i < element.names.size(); i++) {
      out_ += ", ";
      out_ += element.names[i];
      out_ += ": ";
      if (members[i] != detail::no_node) {
        scalar(members[i], record);
      } else {
        work_.charge();
        out_ += "<>";
      }
    }
    out_ += ')';
  }

  /// Write the scalar at `row` of `column`, or `<>` for an absent optional
  /// scalar
  void scalar(std::size_t column, std::size_t row) {
    work_.charge();
    const detail::SchemaNode &node = columns_.node(column);
    const detail::Column &values = columns_.columns[column];
    if (node.may_be_absent && !values.present[row]) {
      out_ += "<>";
      return;
    }
    switch (node.kind) {
    case Kind::Int:
      integer(values.ints[row]);
      return;
    case Kind::BigInt:
      quoted(values.text(row));
      return;
    case Kind::Float:
      number(values.floats[row]);
      return;
    case Kind::Bool:
      out_ += (values.ints[row] != 0) ? "true" : "false";
      return;
    default: {
      const std::string_view text = values.text(row);
      if (text.contains('\0'))
        throw UnwritableText();
      quoted(text);
      return;
    }
    }
  }

  /// Write an integer in decimal
  void integer(std::int64_t value) {
    std::array<char, 24> digits{};
    const auto [end, ec] =
        std::to_chars(digits.data(), digits.data() + digits.size(), value);
    out_.append(digits.data(), end);
  }

  /// Write `text` as a quoted MiniZinc string, with backslash, quote and
  /// control escapes
  void quoted(std::string_view text) {
    static constexpr std::string_view hex = "0123456789abcdef";
    out_ += '"';
    for (const char c : text) {
      switch (c) {
      case '"':
        out_ += "\\\"";
        break;
      case '\\':
        out_ += "\\\\";
        break;
      case '\n':
        out_ += "\\n";
        break;
      case '\t':
        out_ += "\\t";
        break;
      default:
        if (static_cast<unsigned char>(c) < 0x20) {
          out_ += "\\x";
          out_ += hex[static_cast<unsigned char>(c) >> 4];
          out_ += hex[static_cast<unsigned char>(c) & 0xf];
        } else {
          out_ += c;
        }
      }
    }
    out_ += '"';
  }

  /// Write a float as the shortest decimal that reads back as it, with a
  /// decimal point and a fractional digit: `1e+300` becomes `1.0e+300`
  void number(double value) {
    std::array<char, 40> text{};
    const std::string_view written = shortest(value, text);
    const std::size_t exponent = written.find('e');
    if ((exponent != std::string_view::npos) &&
        !written.substr(0, exponent).contains('.')) {
      out_ += written.substr(0, exponent);
      out_ += ".0";
      out_ += written.substr(exponent);
      return;
    }
    out_ += written;
  }

  std::pmr::string &out_;
  const detail::Columns &columns_;
  detail::Work &work_;
};

} // namespace

std::pmr::string Data::dzn() const {
  const detail::Columns &columns = impl_->columns;
  const detail::MemoryScope scope(*columns.memory);
  // Floats are spelled and read back rounding to nearest
  const detail::NearestRounding rounding;
  const detail::Seq<Assignment> assignments = Planner().plan(schema());
  detail::Work work = columns.work;
  std::pmr::string out(columns.memory);
  try {
    Renderer(out, columns, work).render(assignments);
  } catch (const UnwritableText &) {
    // Columns are not in result order, so look for the first string
    Path path;
    static_cast<void>(find_nul(root(), path, work));
    throw Error(ErrorCode::ExportValue, "a MiniZinc string cannot hold NUL",
                {.path = std::move(path)});
  }
  return out;
}

std::expected<std::pmr::string, Error> Data::try_dzn() const {
  try {
    return dzn();
  } catch (const Error &error) {
    return std::unexpected(error);
  }
}

} // namespace iris
