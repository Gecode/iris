#include "executor.hpp"

#include <algorithm>

namespace iris::detail {

// Stored values: the presence and origin of each value appended to a
// column, absent values, and copies of evaluated values into columns for
// computed fields and the payloads of keyed arms.

void Executor::added(std::size_t column, const Origin &origin) {
  if (columns_.node(column).may_be_absent)
    columns_.columns[column].present.push_back(true);
  if (plan_.kept[column])
    origins_[column].push_back(origin);
}

void Executor::placeholder(std::size_t column) {
  work_.charge();
  const SchemaNode &node = columns_.node(column);
  Column &values = columns_.columns[column];
  switch (node.kind) {
  case Kind::Int:
  case Kind::Bool:
    values.ints.push_back(0);
    break;
  case Kind::Float:
    values.floats.push_back(0.0);
    break;
  case Kind::String:
    values.push_text({});
    break;
  case Kind::BigInt:
    values.push_text("0");
    break;
  case Kind::Variant: {
    // The arm that the schema shows, with a record of placeholders
    const std::size_t arm = node.known_arm.value_or(0);
    const std::size_t record = node.children[arm];
    values.tags.push_back(arm);
    values.rows.push_back(columns_.columns[record].records);
    columns_.columns[record].owners.push_back(values.tags.size() - 1);
    placeholder(record);
    break;
  }
  case Kind::Record:
    for (const std::size_t field : node.children)
      placeholder(field);
    values.records++;
    break;
  case Kind::Matrix:
    values.shapes.push_back({});
    values.offsets.push_back(values.offsets.back());
    break;
  case Kind::Array:
    values.offsets.push_back(values.offsets.back());
    break;
  }
  if (node.may_be_absent)
    values.present.push_back(false);
  if (plan_.kept[column])
    origins_[column].emplace_back();
}

void Executor::copy(const Evaluated &value, std::size_t column, CopyMode mode,
                    Bytes range) {
  work_.charge();
  const SchemaNode &node = columns_.node(column);
  if (value.absent && node.may_be_absent) {
    placeholder(column);
    return;
  }
  const Evaluated present = demand(value, range);
  Origin origin;
  switch (node.kind) {
  case Kind::Int:
    columns_.columns[column].ints.push_back(present.integer);
    origin = copied(location(present), column, mode);
    break;
  case Kind::Float:
    columns_.columns[column].floats.push_back(present.number);
    origin = copied(location(present), column, mode);
    break;
  case Kind::Bool:
    columns_.columns[column].ints.push_back(present.truth ? 1 : 0);
    origin = copied(location(present), column, mode);
    break;
  case Kind::String: {
    // The text may be in a column that grows; copy it first
    const String text(text_of(present));
    columns_.columns[column].push_text(text);
    origin = copied(location(present), column, mode);
    break;
  }
  case Kind::BigInt: {
    const String text(bigint_of(present));
    columns_.columns[column].push_text(text);
    origin = copied(location(present), column, mode);
    break;
  }
  case Kind::Variant: {
    // The selected arm and a copy of its record
    const Cell from = present.cell();
    const std::size_t arm = columns_.columns[from.column].tags[from.row];
    const Cell arm_record{.column = columns_.node(from.column).children[arm],
                          .row = columns_.columns[from.column].rows[from.row]};
    const std::size_t record = node.children[arm];
    Column &target = columns_.columns[column];
    const std::size_t row = target.tags.size();
    target.tags.push_back(arm);
    target.rows.push_back(columns_.columns[record].records);
    columns_.columns[record].owners.push_back(row);
    copy(resolve(arm_record), record, mode, range);
    origin = copied(location(present), column, mode);
    break;
  }
  case Kind::Record:
    for (std::size_t index = 0; index < node.children.size(); index++)
      copy(field(present, index), node.children[index], mode, range);
    columns_.columns[column].records++;
    origin = copied(location(present), column, mode);
    break;
  case Kind::Array: {
    const std::size_t element = node.children.front();
    const std::size_t first = columns_.size(element);
    const std::size_t size = size_of(present);
    for (std::size_t index = 0; index < size; index++)
      copy(element_of(present, index), element, mode, range);
    columns_.columns[column].offsets.push_back(columns_.size(element));
    // A copy of a whole stored array keeps its location; a computed one
    // starts at its first element, or at its record without one
    if (present.stored && (present.element == no_node) &&
        present.fields.empty()) {
      origin = copied(location(present), column, mode);
    } else if (size == 0) {
      origin = copied(std::nullopt, column, mode);
    } else if (const std::optional<std::size_t> at =
                   start({.column = element, .row = first})) {
      origin = {.kind = OriginKind::Start, .bytes = {.start = *at, .end = *at}};
    }
    break;
  }
  case Kind::Matrix: {
    // A matrix is only ever stored whole
    const Cell from = present.cell();
    const std::size_t cells = columns_.node(from.column).children.front();
    const std::size_t element = node.children.front();
    for (std::size_t at = columns_.columns[from.column].offsets[from.row];
         at < columns_.columns[from.column].offsets[from.row + 1]; at++)
      copy(resolve({.column = cells, .row = at}), element, mode, range);
    Column &target = columns_.columns[column];
    target.shapes.push_back(columns_.columns[from.column].shapes[from.row]);
    target.offsets.push_back(columns_.size(element));
    origin = copied(location(present), column, mode);
    break;
  }
  }
  added(column, origin);
}

Origin Executor::copied(std::optional<Cell> location, std::size_t column,
                        CopyMode mode) {
  if (!location) {
    if (mode == CopyMode::Move)
      return {};
    // A computed value without a location is located at its record
    return computed(column);
  }
  if ((mode == CopyMode::Move) && detached(location->column)) {
    if (!plan_.kept[location->column])
      return {};
    if (location->matrix_row() != nullptr) {
      // The matrix of the row stays behind, so keep the row's start
      const std::optional<std::size_t> at = start(*location);
      return at ? Origin{.kind = OriginKind::Start,
                         .bytes = {.start = *at, .end = *at}}
                : Origin{};
    }
    const Origin &origin = origins_[location->column][location->row];
    if (origin.kind == OriginKind::Value)
      return copied(origin.cell, column, mode);
    return origin;
  }
  return {.kind = OriginKind::Value, .cell = *location};
}

void Executor::finish_collection(std::size_t column, std::size_t entry) {
  Origin origin;
  if (plan_.kept[column]) {
    // The offsets of an array or matrix start with 0
    const Column &values = columns_.columns[column];
    const std::size_t row = values.offsets.size() - 2;
    std::optional<std::size_t> first;
    if (values.offsets[row + 1] > values.offsets[row])
      first = start({.column = columns_.node(column).children.front(),
                     .row = values.offsets[row]});
    const std::size_t at = first.value_or(entry);
    origin = {.kind = OriginKind::Start, .bytes = {.start = at, .end = at}};
  }
  added(column, origin);
}

std::optional<std::size_t> Executor::start(Cell cell) const {
  if (cell.matrix_row() != nullptr) {
    // A row starts at its first cell, and an empty one at its matrix
    const Column &values = columns_.columns[cell.column];
    const std::size_t width = values.shapes[cell.row].columns;
    if (width == 0)
      return start({.column = cell.column, .row = cell.row});
    return start(
        {.column = columns_.node(cell.column).children.front(),
         .row = values.offsets[cell.row] + (*cell.matrix_row() * width)});
  }
  if (!plan_.kept[cell.column] || (cell.row >= origins_[cell.column].size()))
    return std::nullopt;
  const Origin &origin = origins_[cell.column][cell.row];
  switch (origin.kind) {
  case OriginKind::Token:
  case OriginKind::Start:
    return origin.bytes.start;
  case OriginKind::Value:
    return start(origin.cell);
  case OriginKind::None:
    return std::nullopt;
  }
  return std::nullopt;
}

bool Executor::detached(std::size_t column) const {
  while (columns_.node(column).parent != no_node) {
    const std::size_t parent = columns_.node(column).parent;
    const Seq<std::size_t> &children = columns_.node(parent).children;
    if (std::ranges::find(children, column) == children.end())
      return true;
    column = parent;
  }
  return false;
}

} // namespace iris::detail
