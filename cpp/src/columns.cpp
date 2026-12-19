#include "columns.hpp"

#include <algorithm>
#include <string>
#include <utility>

namespace iris::detail {

Columns::Columns(std::shared_ptr<const SchemaTable> table)
    : schema(std::move(table)), columns(schema->nodes.size()) {
  for (std::size_t i = 0; i < columns.size(); i++) {
    const Kind kind = node(i).kind;
    if ((kind == Kind::Array) || (kind == Kind::Matrix) ||
        (kind == Kind::String) || (kind == Kind::BigInt))
      columns[i].offsets.push_back(0);
  }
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
      // An array: no expression selects a matrix cell before v1-034
      const Seq<std::size_t> &offsets = columns.columns[parent].offsets;
      const auto array = static_cast<std::size_t>(
          std::ranges::upper_bound(offsets, row) - offsets.begin() - 1);
      path.emplace_back(row - offsets[array]);
      row = array;
    }
    column = parent;
  }
  std::ranges::reverse(path);
  return path;
}

} // namespace iris::detail
