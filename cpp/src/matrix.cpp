#include "executor.hpp"

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <limits>
#include <optional>
#include <type_traits>
#include <utility>

namespace iris::detail {

// Matrices (spec/1.0/reading.md, keyed rows and matrices): the dimensions
// are evaluated once, in order, then the cells are read row by row within
// the row boundary, or one triangle of a square matrix in the order of a
// packed layout. Cells are appended as they are read; the dimensions
// reserve no more storage than the rest of the input could fill.

std::size_t Executor::matrix(const PlanReader &reader) {
  const std::size_t entry = cursor_.offset();
  const std::size_t rows = dimension(*reader.row_count);
  const std::size_t columns = dimension(*reader.column_count);
  const CellOrder order =
      reader.layout ? cell_order(reader, rows, columns) : CellOrder{};
  if (!order.full) {
    packed(reader, rows, order);
  } else {
    const std::size_t most = std::numeric_limits<std::size_t>::max();
    const bool countable = (columns == 0) || (rows <= most / columns);
    reserve(reader.element->column, countable ? rows * columns : most);
    std::optional<Limits> limits;
    for (std::size_t row = 0; row < rows; row++) {
      // Charging each row bounds a matrix of many empty rows
      work_.charge();
      path_.emplace_back(row);
      matrix_row(reader, columns, limits);
      path_.pop_back();
    }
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

void Executor::matrix_row(const PlanReader &reader, std::size_t columns,
                          std::optional<Limits> &limits) {
  const Bytes keyword = reader.boundary_keyword;
  switch (reader.boundary) {
  case RowBoundary::Free:
    cells(reader, columns, limits);
    return;
  case RowBoundary::Strict:
    begin_line(keyword);
    cells(reader, columns, limits);
    end_line(keyword);
    return;
  case RowBoundary::Wrapped:
    if (columns == 0)
      return;
    // Tokens pass blank lines, so a row starts on a fresh nonblank line
    // once the line before it is finished
    finish_line(keyword);
    cells(reader, columns, limits);
    finish_line(keyword);
    return;
  }
}

CellOrder Executor::cell_order(const PlanReader &reader, std::size_t rows,
                               std::size_t columns) {
  const std::string_view word = text_of(value(*reader.layout));
  // A layouts reader reads only the words of its table
  const std::optional<std::size_t> entry = reader.word_index.find(word);
  if (!entry)
    std::unreachable();
  const CellOrder order = reader.layouts[*entry].order;
  if (!order.full && (rows != columns))
    throw evaluation_error(ErrorCode::EvalLayout,
                           "a packed layout needs a square matrix",
                           reader.layout_keyword);
  return order;
}

void Executor::packed(const PlanReader &reader, std::size_t n,
                      CellOrder order) {
  const std::size_t cells = reader.element->column;
  // The cells (i, j) read: for each outer index the inner ones below it
  // or above it, with the diagonal if the layout reads it. By columns the
  // outer index is the column j.
  const bool below = (order.triangle == Triangle::Lower) != order.by_columns;
  const auto inner = [&](std::size_t outer) {
    return below
               ? std::pair<std::size_t, std::size_t>{0, outer + (order.diagonal
                                                                     ? 1
                                                                     : 0)}
               : std::pair<std::size_t, std::size_t>{
                     outer + (order.diagonal ? 0 : 1), n};
  };
  const auto cell = [&](std::size_t outer, std::size_t at) {
    return order.by_columns ? std::pair{at, outer} : std::pair{outer, at};
  };
  const std::size_t start = columns_.size(cells);
  std::optional<Limits> limits;
  for (std::size_t outer = 0; outer < n; outer++) {
    work_.charge();
    const auto [first, last] = inner(outer);
    for (std::size_t at = first; at < last; at++) {
      const auto [i, j] = cell(outer, at);
      path_.emplace_back(i);
      path_.emplace_back(j);
      work_.charge();
      static_cast<void>(scalar(*reader.element, limits));
      path_.pop_back();
      path_.pop_back();
    }
  }
  // The read cells bound the matrix, so the expansion is allocated only
  // after its input exists. Each cell in row order then names the read
  // cell it copies, directly or as its mirror.
  Seq<std::size_t> sources(n * n, no_node);
  std::size_t index = 0;
  for (std::size_t outer = 0; outer < n; outer++) {
    const auto [first, last] = inner(outer);
    for (std::size_t at = first; at < last; at++) {
      const auto [i, j] = cell(outer, at);
      sources[(i * n) + j] = index++;
    }
  }
  for (std::size_t row = 0; row < n; row++)
    for (std::size_t column = 0; column < n; column++) {
      work_.charge();
      if (sources[(row * n) + column] == no_node)
        sources[(row * n) + column] = sources[(column * n) + row];
    }
  // An omitted diagonal is positive zero, without bounds or adjustment
  const auto arrange = [&](auto &values, auto fill) {
    using Value = std::remove_cvref_t<decltype(values[0])>;
    Seq<Value> read(values.begin() + static_cast<std::ptrdiff_t>(start),
                    values.end());
    values.resize(start);
    for (const std::size_t source : sources)
      values.push_back((source == no_node) ? Value(fill) : read[source]);
  };
  Column &values = columns_.columns[cells];
  const Kind kind = columns_.node(cells).kind;
  if (kind == Kind::Float) {
    arrange(values.floats, 0.0);
  } else if (kind == Kind::BigInt) {
    // The texts are copied out, then stored again in row order
    Seq<String> read;
    for (std::size_t row = start; row < columns_.size(cells); row++)
      read.emplace_back(values.text(row));
    values.chars.resize(values.offsets[start]);
    values.offsets.resize(start + 1);
    for (const std::size_t source : sources)
      values.push_text((source == no_node) ? std::string_view("0")
                                           : std::string_view(read[source]));
  } else {
    arrange(values.ints, std::int64_t{0});
  }
  if (plan_.kept[cells])
    arrange(origins_[cells].packed(), std::uint64_t{0});
}

void Executor::cells(const PlanReader &reader, std::size_t columns,
                     std::optional<Limits> &limits) {
  for (std::size_t column = 0; column < columns; column++) {
    path_.emplace_back(column);
    work_.charge();
    static_cast<void>(scalar(*reader.element, limits));
    path_.pop_back();
  }
}

} // namespace iris::detail
