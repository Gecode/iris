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
    origins_[column].push_back({});
}

void Executor::copy(const Evaluated &value, std::size_t column, CopyMode mode,
                    Bytes range) {
  work_.charge();
  const SchemaNode &node = columns_.node(column);
  if (value.absent) {
    if (!node.may_be_absent)
      fail_absent(value, range);
    placeholder(column);
    return;
  }
  // Collections, records and variants nest as deep as their readers, so
  // each has a function whose frame holds one value
  switch (node.kind) {
  case Kind::Int:
  case Kind::Float:
  case Kind::Bool:
  case Kind::String:
  case Kind::BigInt:
    copy_scalar(value, column);
    break;
  case Kind::Variant:
    copy_arm(value, column, mode, range);
    break;
  case Kind::Record:
    for (std::size_t index = 0; index < node.children.size(); index++)
      copy_field(value, index, node.children[index], mode, range);
    columns_.columns[column].records++;
    break;
  case Kind::Array:
    copy_array(value, column, mode, range);
    return;
  case Kind::Matrix:
    copy_matrix(value, column, mode, range);
    break;
  }
  locate_copy(value, column, mode);
}

void Executor::copy_scalar(const Evaluated &value, std::size_t column) {
  Column &target = columns_.columns[column];
  switch (columns_.node(column).kind) {
  case Kind::Int:
    target.ints.push_back(value.integer);
    break;
  case Kind::Float:
    target.floats.push_back(value.number);
    break;
  case Kind::Bool:
    target.ints.push_back(value.truth ? 1 : 0);
    break;
  case Kind::String:
    // The text may be in a column that grows; copy it first
    target.push_text(String(text_of(value)));
    break;
  default:
    target.push_text(String(bigint_of(value)));
    break;
  }
}

/// Copy the selected arm and its record
void Executor::copy_arm(const Evaluated &value, std::size_t column,
                        CopyMode mode, Bytes range) {
  const Cell from = value.cell();
  const std::size_t arm = columns_.columns[from.column].tags[from.row];
  const std::size_t record = columns_.node(column).children[arm];
  Column &target = columns_.columns[column];
  const std::size_t row = target.tags.size();
  target.tags.push_back(arm);
  target.rows.push_back(columns_.columns[record].records);
  columns_.columns[record].owners.push_back(row);
  copy_cell({.column = columns_.node(from.column).children[arm],
             .row = columns_.columns[from.column].rows[from.row]},
            record, mode, range);
}

void Executor::copy_cell(Cell cell, std::size_t column, CopyMode mode,
                         Bytes range) {
  const Evaluated value = resolve(cell);
  copy(value, column, mode, range);
}

void Executor::copy_field(const Evaluated &value, std::size_t field,
                          std::size_t column, CopyMode mode, Bytes range) {
  Evaluated selected = value;
  select_field(selected, field);
  copy(selected, column, mode, range);
}

void Executor::copy_array(const Evaluated &value, std::size_t column,
                          CopyMode mode, Bytes range) {
  const std::size_t element = columns_.node(column).children.front();
  const std::size_t first = columns_.size(element);
  const std::size_t size = size_of(value);
  for (std::size_t index = 0; index < size; index++)
    copy_element(value, index, element, mode, range);
  columns_.columns[column].offsets.push_back(columns_.size(element));
  // A copy of a whole stored array keeps its location; a computed one starts
  // at its first element with input, or at its record without one
  if (value.stored && (value.element == no_node) && value.fields.empty()) {
    locate_copy(value, column, mode);
  } else if (const std::optional<std::size_t> at =
                 first_start(element, first, columns_.size(element))) {
    added(column,
          {.kind = OriginKind::Start, .bytes = {.start = *at, .end = *at}});
  } else {
    added(column,
          (mode == CopyMode::Move) ? Origin{} : copied(std::nullopt, column));
  }
}

void Executor::copy_element(const Evaluated &array, std::size_t index,
                            std::size_t column, CopyMode mode, Bytes range) {
  const Evaluated value = element_of(array, index);
  copy(value, column, mode, range);
}

/// A matrix is only ever stored whole
void Executor::copy_matrix(const Evaluated &value, std::size_t column,
                           CopyMode mode, Bytes range) {
  const Cell from = value.cell();
  const std::size_t cells = columns_.node(from.column).children.front();
  const std::size_t element = columns_.node(column).children.front();
  for (std::size_t at = columns_.columns[from.column].offsets[from.row];
       at < columns_.columns[from.column].offsets[from.row + 1]; at++)
    copy_cell({.column = cells, .row = at}, element, mode, range);
  Column &target = columns_.columns[column];
  target.shapes.push_back(columns_.columns[from.column].shapes[from.row]);
  target.offsets.push_back(columns_.size(element));
}

void Executor::locate_copy(const Evaluated &value, std::size_t column,
                           CopyMode mode) {
  added(column, (mode == CopyMode::Move) ? relocated(value.cell(), column)
                                         : copied(location(value), column));
}

Origin Executor::copied(const std::optional<Cell> &location,
                        std::size_t column) {
  // A computed value without a location is located at its record
  return location ? Origin{.kind = OriginKind::Value, .cell = *location}
                  : computed(column);
}

void Executor::relocate(Cell from, std::size_t column, Bytes range) {
  moving_ = from.column;
  moves_.resize(columns_.columns.size());
  copy_cell(from, column, CopyMode::Move, range);
}

Origin Executor::relocated(const Cell &from, std::size_t column) {
  moves_[from.column] = {
      .from = from.row, .column = column, .to = columns_.size(column) - 1};
  Origin origin = origins_[from.column][from.row];
  if ((origin.kind == OriginKind::Value) && moving(origin.cell.column)) {
    // The values of a payload lie together in each column, in the same order
    // before and after the move, and an alias follows the value it copies
    const Move &last = moves_[origin.cell.column];
    origin.cell.column = last.column;
    origin.cell.row = last.to - (last.from - origin.cell.row);
  }
  return origin;
}

void Executor::finish_collection(std::size_t column, std::size_t entry) {
  Origin origin;
  if (plan_.kept[column]) {
    // The offsets of an array or matrix start with 0
    const Column &values = columns_.columns[column];
    const std::size_t row = values.offsets.size() - 2;
    const std::size_t at =
        first_start(columns_.node(column).children.front(), values.offsets[row],
                    values.offsets[row + 1])
            .value_or(entry);
    origin = {.kind = OriginKind::Start, .bytes = {.start = at, .end = at}};
  }
  added(column, origin);
}

std::optional<std::size_t> Executor::first_start(std::size_t column,
                                                 std::size_t first,
                                                 std::size_t end) const {
  for (std::size_t row = first; row < end; row++)
    if (const std::optional<std::size_t> at =
            start({.column = column, .row = row}))
      return at;
  return std::nullopt;
}

std::optional<std::size_t> Executor::start(Cell cell) const {
  if (const std::size_t *index = cell.matrix_row()) {
    // A row starts at its first cell with input, and one without at its
    // matrix
    const Column &values = columns_.columns[cell.column];
    const std::size_t width = values.shapes[cell.row].columns;
    const std::size_t first = values.offsets[cell.row] + (*index * width);
    const std::optional<std::size_t> at = first_start(
        columns_.node(cell.column).children.front(), first, first + width);
    return at ? at : start({.column = cell.column, .row = cell.row});
  }
  if (!plan_.kept[cell.column] || (cell.row >= origins_[cell.column].size()))
    return std::nullopt;
  const Origin origin = origins_[cell.column][cell.row];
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

bool Executor::moving(std::size_t column) const {
  while ((column != moving_) && (column != no_node))
    column = columns_.node(column).parent;
  return column == moving_;
}

} // namespace iris::detail
