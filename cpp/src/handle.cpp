#include <iris/handle.hpp>

#include "columns.hpp"

#include <cstddef>
#include <optional>
#include <source_location>
#include <span>
#include <string>
#include <string_view>
#include <utility>

namespace iris::detail {

namespace {

/// Split the dotted path `path` into its first name and the rest
std::pair<std::string_view, std::string_view> split(std::string_view path) {
  const std::size_t dot = path.find('.');
  if (dot == std::string_view::npos)
    return {path, {}};
  return {path.substr(0, dot), path.substr(dot + 1)};
}

/// Return the field `name` of the record schema `record`, if it has one
std::optional<Schema> field_of(const Schema &record, std::string_view name) {
  for (std::size_t i = 0; i < record.size(); i++)
    if (record.name(i) == name)
      return record.field(i);
  return std::nullopt;
}

/// Whether a value of `schema` has the value type `leaf`
bool accepts(Leaf leaf, const Schema &schema) {
  const Kind kind = schema.kind();
  switch (leaf) {
  case Leaf::Int:
    return kind == Kind::Int;
  case Leaf::BigInt:
    return kind == Kind::BigInt;
  case Leaf::Float:
    return kind == Kind::Float;
  case Leaf::Bool:
    return kind == Kind::Bool;
  case Leaf::String:
    return kind == Kind::String;
  case Leaf::Record:
    return (kind == Kind::Record) || (kind == Kind::Variant);
  case Leaf::Dynamic:
    return true;
  case Leaf::IntMatrix:
    return (kind == Kind::Matrix) && (schema.element().kind() == Kind::Int);
  case Leaf::FloatMatrix:
    return (kind == Kind::Matrix) && (schema.element().kind() == Kind::Float);
  case Leaf::BigIntMatrix:
    return (kind == Kind::Matrix) && (schema.element().kind() == Kind::BigInt);
  }
  return false;
}

/**
 * Visit the schemas at the end of `path` below `schema` with `leaf`, each
 * with the number of arrays the path crosses to it: one for each arm of a
 * variant that has the next field, in order. Below an arm, a field that the
 * arm lacks, as when a check leaves only other arms, or one below a value
 * that is not a record, reaches nothing and is absent. The variants on the
 * path enter only the arms with the tags `own`, outermost first, and every
 * arm once `own` is used up. Return the first misfit of the path or of
 * `leaf`, which returns Misfit::None for a schema that fits.
 */
template <class Visit>
Misfit reach(Schema schema, std::string_view path,
             std::span<const std::string_view> own, std::size_t arrays,
             bool in_arm, const Visit &leaf) {
  while (schema.kind() == Kind::Array) {
    schema = schema.element();
    arrays++;
  }
  if (path.empty())
    return leaf(schema, arrays);
  const auto [name, rest] = split(path);
  if (schema.kind() == Kind::Record) {
    if (const std::optional<Schema> field = field_of(schema, name))
      return reach(*field, rest, own, arrays, in_arm, leaf);
    return in_arm ? Misfit::None : Misfit::UnknownEntry;
  }
  if (schema.kind() == Kind::Variant) {
    const std::span<const std::string_view> inner =
        own.empty() ? own : own.subspan(1);
    for (std::size_t i = 0; i < schema.arms(); i++) {
      if (!own.empty() && (schema.tag(i) != own.front()))
        continue;
      if (const std::optional<Schema> field = field_of(schema.arm(i), name))
        if (const Misfit misfit =
                reach(*field, rest, inner, arrays, true, leaf);
            misfit != Misfit::None)
          return misfit;
    }
    return Misfit::None;
  }
  return in_arm ? Misfit::None : Misfit::ExpectedRecord;
}

/// Whether every read has a value at the end of `path` below `schema`
bool always_present(Schema schema, std::string_view path) {
  for (;;) {
    if (schema.optional())
      return false;
    const Kind kind = schema.kind();
    if ((kind == Kind::Array) || (kind == Kind::Matrix)) {
      schema = schema.element();
      continue;
    }
    if (path.empty())
      return true;
    const auto [name, rest] = split(path);
    if (kind == Kind::Record) {
      const std::optional<Schema> field = field_of(schema, name);
      if (!field)
        return false;
      schema = *field;
      path = rest;
      continue;
    }
    if (kind == Kind::Variant) {
      // Each arm must have the field and give the rest of the path
      if (schema.arms() == 0)
        return false;
      for (std::size_t i = 0; i < schema.arms(); i++) {
        const std::optional<Schema> field = field_of(schema.arm(i), name);
        if (!field || !always_present(*field, rest))
          return false;
      }
      return true;
    }
    return false;
  }
}

/// Return the message of `misfit` for the handle of `path`
std::string message(Misfit misfit, std::string_view path) {
  const std::string quoted = '`' + std::string(path) + '`';
  switch (misfit) {
  case Misfit::None:
    break;
  case Misfit::Absent:
    return "the field " + quoted +
           " can be absent, so its handle must be Presence::Maybe";
  case Misfit::Depth:
    return "the handle of " + quoted +
           " has another depth than the arrays its path crosses";
  case Misfit::ValueType:
    return "the handle of " + quoted + " has another value type than its field";
  case Misfit::UnknownEntry:
    return "the handle of " + quoted + " names no field of the result";
  case Misfit::ExpectedRecord:
    return "the path of the handle " + quoted +
           " goes on below a value that is not a record";
  }
  return {};
}

} // namespace

Misfit fit(const Schema &schema, std::string_view path, Leaf leaf,
           std::size_t depth, bool required,
           std::span<const std::string_view> own) {
  // A misfit of the path comes before one of the schemas it reaches, which
  // a second walk tests in order, so that nothing is collected
  const auto any = [](const Schema &, std::size_t) { return Misfit::None; };
  if (const Misfit misfit = reach(schema, path, own, 0, false, any);
      misfit != Misfit::None)
    return misfit;
  const auto fits = [&](const Schema &reached, std::size_t arrays) {
    if (!accepts(leaf, reached))
      return Misfit::ValueType;
    if ((depth != dynamic_depth) && (depth != arrays))
      return Misfit::Depth;
    return Misfit::None;
  };
  if (const Misfit misfit = reach(schema, path, own, 0, false, fits);
      misfit != Misfit::None)
    return misfit;
  if (required && !always_present(schema, path))
    return Misfit::Absent;
  return Misfit::None;
}

void check_handle(const Schema &schema, std::string_view path, Leaf leaf,
                  std::size_t depth, bool required,
                  std::source_location call_site) {
  if (const Misfit misfit = fit(schema, path, leaf, depth, required);
      misfit != Misfit::None)
    throw AccessError(message(misfit, path), call_site);
}

Step walk(const Value &value, std::string_view path, bool in_arm) {
  // Below an arm of a variant, also inside its arrays, a field that the
  // arm's records lack is absent, as the schema check allows, and so is one
  // below a value that is a record only in another arm
  Value at = value;
  for (;;) {
    if (!at.present())
      return {};
    const Kind kind = at.kind();
    if (kind == Kind::Array)
      return {.kind = Step::Kind::Array,
              .value = at,
              .rest = path,
              .in_arm = in_arm};
    if (path.empty())
      return {.kind = Step::Kind::Value, .value = at, .rest = {}};
    const auto [name, rest] = split(path);
    if (kind == Kind::Variant) {
      in_arm = true;
      const Value arm = at.arm();
      if (!field_of(arm.schema(), name))
        return {};
      at = arm[name];
    } else if (kind == Kind::Record) {
      if (in_arm && !field_of(at.schema(), name))
        return {};
      at = at[name];
    } else if (in_arm) {
      return {};
    } else {
      unexpected_step("the path goes on below a value that is not a record");
    }
    path = rest;
  }
}

std::optional<std::span<const std::int64_t>>
contiguous_ints(const Value &array) {
  const Columns *columns = DataAccess::columns(array);
  const Selection at = DataAccess::selection(array);
  const SchemaNode &node = columns->node(at.column);
  const std::size_t element = node.children.front();
  if ((columns->node(element).kind != Kind::Int) ||
      columns->node(element).may_be_absent)
    return std::nullopt;
  const Seq<std::size_t> &offsets = columns->columns[at.column].offsets;
  const Seq<std::int64_t> &ints = columns->columns[element].ints;
  return std::span<const std::int64_t>(ints.data() + offsets[at.first],
                                       offsets[at.first + 1] -
                                           offsets[at.first]);
}

std::optional<std::span<const double>> contiguous_floats(const Value &array) {
  const Columns *columns = DataAccess::columns(array);
  const Selection at = DataAccess::selection(array);
  const SchemaNode &node = columns->node(at.column);
  const std::size_t element = node.children.front();
  if ((columns->node(element).kind != Kind::Float) ||
      columns->node(element).may_be_absent)
    return std::nullopt;
  const Seq<std::size_t> &offsets = columns->columns[at.column].offsets;
  const Seq<double> &floats = columns->columns[element].floats;
  return std::span<const double>(floats.data() + offsets[at.first],
                                 offsets[at.first + 1] - offsets[at.first]);
}

void unexpected_step(std::string_view what) {
  throw AccessError(std::string(what) + ", which the checked handle rules out");
}

} // namespace iris::detail
