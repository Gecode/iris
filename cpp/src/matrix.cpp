#include "executor.hpp"

#include <limits>
#include <utility>

namespace iris::detail {

// Matrices (spec/1.0/reading.md, keyed rows and matrices): the dimensions
// are evaluated once, in order, then the cells are read row by row within
// the row boundary. Cells are appended as they are read; no dimension
// reserves storage.

std::size_t Executor::matrix(const PlanReader &reader) {
  const std::size_t entry = cursor_.offset();
  const std::size_t rows = dimension(*reader.row_count);
  const std::size_t columns = dimension(*reader.column_count);
  for (std::size_t row = 0; row < rows; row++) {
    // Charging each row bounds a matrix of many empty rows
    work_.charge();
    path_.emplace_back(row);
    matrix_row(reader, columns);
    path_.pop_back();
  }
  Column &values = columns_.columns[reader.column];
  values.shapes.push_back({.rows = rows, .columns = columns});
  values.offsets.push_back(columns_.size(reader.element->column));
  finish_collection(reader.column, entry);
  return values.shapes.size() - 1;
}

std::size_t Executor::dimension(const PlanExpr &expr) {
  const std::int64_t size = integer(expr);
  if (size < 0)
    throw evaluation_error(ErrorCode::EvalCount,
                           "a matrix dimension is negative", expr.range);
  // Only a host with a narrower address space cannot count this far
  if (std::cmp_greater(size, std::numeric_limits<std::size_t>::max()))
    throw ResourceStop("a matrix dimension exceeds the address space");
  return static_cast<std::size_t>(size);
}

void Executor::matrix_row(const PlanReader &reader, std::size_t columns) {
  const Bytes keyword = reader.boundary_keyword;
  switch (reader.boundary) {
  case RowBoundary::Free:
    cells(reader, columns);
    return;
  case RowBoundary::Strict:
    begin_line(keyword);
    cells(reader, columns);
    end_line(keyword);
    return;
  case RowBoundary::Wrapped:
    if (columns == 0)
      return;
    // Tokens pass blank lines, so a row starts on a fresh nonblank line
    // once the line before it is finished
    finish_line(keyword);
    cells(reader, columns);
    finish_line(keyword);
    return;
  }
}

void Executor::cells(const PlanReader &reader, std::size_t columns) {
  for (std::size_t column = 0; column < columns; column++) {
    path_.emplace_back(column);
    static_cast<void>(this->reader(*reader.element));
    path_.pop_back();
  }
}

} // namespace iris::detail
