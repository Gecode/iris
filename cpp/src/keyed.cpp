#include "executor.hpp"

#include <cstdint>
#include <ranges>
#include <utility>

namespace iris::detail {

// Keyed rows and conditionals (spec/1.0/reading.md, keyed rows and
// matrices, and conditional readers).
//
// Keyed rows read one line for each row into a record column of their own,
// in input order. The key of each row is checked before the rest of the
// row is read, against an index of the slots read so far, which grows with
// the rows rather than with the count. Once every row is read, the rows
// are moved into place in key order, keeping their inputs.

std::size_t Executor::keyed_rows(const PlanReader &reader) {
  const std::size_t entry = cursor_.offset();
  const std::int64_t rows = integer(*reader.count);
  if (rows < 0)
    throw evaluation_error(ErrorCode::EvalCount, "a row count is negative",
                           reader.count->range);
  const auto count = static_cast<std::size_t>(rows);
  const PlanReader &row = *reader.element;
  const std::size_t record = row.column;
  const PlanReader &key = *row.body.front()->reader;
  SlotRows rows_by_slot;
  for (std::size_t at = 0; at < count; at++) {
    work_.charge();
    begin_line(reader.start_keyword);
    push_frame();
    records_.push_back({.entry = cursor_.offset()});
    // A bad key has the path of the whole array
    path_.emplace_back(Temporary{.root = record});
    const std::size_t key_row = this->reader(key);
    path_.pop_back();
    bindings_.push_back(resolve({.column = key.column, .row = key_row}));
    const std::size_t slot = key_slot(reader, count, rows_by_slot);
    rows_by_slot.emplace(slot, columns_.columns[record].records);
    path_.emplace_back(slot);
    path_.emplace_back(Temporary{.root = record});
    for (std::size_t index = 1; index < row.body.size(); index++)
      statement(*row.body[index]);
    path_.pop_back();
    path_.pop_back();
    const std::size_t start = close_record();
    pop_frame();
    static_cast<void>(finish_record(record, start));
    end_line(reader.start_keyword);
  }
  // Exactly `count` distinct keys in range fill every slot, in slot order
  const std::size_t element = columns_.node(reader.column).children.front();
  for (const std::size_t read : std::views::values(rows_by_slot)) {
    work_.charge();
    copy(resolve({.column = record, .row = read}), element, CopyMode::Move,
         reader.keyword);
  }
  Column &array = columns_.columns[reader.column];
  array.offsets.push_back(columns_.size(element));
  finish_collection(reader.column, entry);
  return array.offsets.size() - 2;
}

std::size_t Executor::key_slot(const PlanReader &reader, std::size_t count,
                               const SlotRows &rows) {
  const Evaluated key = bindings_.back();
  const Bytes token = origins_[key.cell().column][key.cell().row].bytes;
  // The key minus the base, which wraps to no slot below the base
  const std::uint64_t offset = static_cast<std::uint64_t>(key.integer) -
                               static_cast<std::uint64_t>(reader.base);
  const bool inside =
      (key.integer >= reader.base) && std::cmp_less(offset, count);
  const auto slot = inside ? static_cast<std::size_t>(offset) : 0;
  if (!inside || rows.contains(slot))
    throw input_error(ErrorCode::StructureKey,
                      inside ? "the key occurs again"
                             : "the key is outside the keyed rows",
                      reader.keyword, token);
  return slot;
}

std::size_t Executor::conditional(const PlanReader &reader) {
  // Both readers write the same columns
  return value(*reader.condition).truth ? this->reader(*reader.element)
                                        : this->reader(*reader.otherwise);
}

} // namespace iris::detail
