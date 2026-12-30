#include "columns.hpp"

#include <algorithm>
#include <string>
#include <utility>

namespace iris::detail {

namespace {

/// Return whether a column of `kind` holds offsets, which start with 0
bool has_offsets(Kind kind) {
  return (kind == Kind::Array) || (kind == Kind::Matrix) ||
         (kind == Kind::String) || (kind == Kind::BigInt);
}

} // namespace

Columns::Columns(std::shared_ptr<const SchemaTable> table)
    : schema(std::move(table)), columns(schema->nodes.size()) {
  for (std::size_t i = 0; i < columns.size(); i++)
    if (has_offsets(node(i).kind))
      columns[i].offsets.push_back(0);
}

void Columns::reserve(std::size_t column, std::size_t rows) {
  Column &values = columns[column];
  const SchemaNode &node = this->node(column);
  switch (node.kind) {
  case Kind::Int:
  case Kind::Bool:
    reserve_more(values.ints, rows);
    break;
  case Kind::Float:
    reserve_more(values.floats, rows);
    break;
  case Kind::Array:
  case Kind::Matrix:
  case Kind::String:
  case Kind::BigInt:
    reserve_more(values.offsets, rows);
    break;
  case Kind::Variant:
    reserve_more(values.tags, rows);
    reserve_more(values.rows, rows);
    break;
  case Kind::Record:
    break;
  }
}

void Columns::clear(std::size_t column) {
  Column &values = columns[column];
  values.ints.clear();
  values.floats.clear();
  values.chars.clear();
  values.offsets.clear();
  values.shapes.clear();
  values.records = 0;
  values.tags.clear();
  values.rows.clear();
  values.owners.clear();
  values.present.clear();
  if (has_offsets(node(column).kind))
    values.offsets.push_back(0);
}

std::size_t Columns::size(std::size_t column) const {
  const Column &values = columns[column];
  switch (node(column).kind) {
  case Kind::Int:
  case Kind::Bool:
    return values.ints.size();
  case Kind::Float:
    return values.floats.size();
  case Kind::Record:
    return values.records;
  case Kind::Array:
  case Kind::Matrix:
  case Kind::String:
  case Kind::BigInt:
    return values.offsets.size() - 1;
  case Kind::Variant:
    return values.tags.size();
  }
  return 0;
}

void Selection::field(const Columns &columns, std::size_t field) {
  column = columns.node(column).children[field];
  optional = optional || columns.node(column).optional;
}

std::span<const std::size_t> Selection::cross(const Columns &columns) {
  const std::span<const std::size_t> offsets = columns.columns[column].offsets;
  const std::span<const std::size_t> divides =
      single ? std::span<const std::size_t>()
             : offsets.subspan(first, last - first + 1);
  column = columns.node(column).children.front();
  optional = optional || columns.node(column).optional;
  first = offsets[first];
  last = offsets[last];
  single = false;
  return divides;
}

Path path_of(const Columns &columns, std::size_t column, std::size_t row,
             std::size_t root) {
  Path path;
  while ((column != root) && (columns.node(column).parent != no_node)) {
    const std::size_t parent = columns.node(column).parent;
    const SchemaNode &holder = columns.node(parent);
    if (holder.kind == Kind::Record) {
      // A discarded read has no field and adds no name
      const auto at = std::ranges::find(holder.children, column);
      if (at != holder.children.end())
        path.emplace_back(std::string(holder.names[static_cast<std::size_t>(
            at - holder.children.begin())]));
    } else if (holder.kind == Kind::Variant) {
      // An arm adds no part: the path of its record is the variant's
      row = columns.columns[column].owners[row];
    } else {
      // An array, or a matrix whose cells are in row order; the parts are
      // added last first
      const Seq<std::size_t> &offsets = columns.columns[parent].offsets;
      const auto array = static_cast<std::size_t>(
          std::ranges::upper_bound(offsets, row) - offsets.begin() - 1);
      const std::size_t index = row - offsets[array];
      if (holder.kind == Kind::Matrix) {
        const std::size_t width = columns.columns[parent].shapes[array].columns;
        path.emplace_back(index % width);
        path.emplace_back(index / width);
      } else {
        path.emplace_back(index);
      }
      row = array;
    }
    column = parent;
  }
  std::ranges::reverse(path);
  return path;
}

} // namespace iris::detail
