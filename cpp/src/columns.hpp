#pragma once

#include "memory.hpp"
#include "plan.hpp"
#include "work.hpp"

#include <iris/data.hpp>

#include <cstddef>
#include <cstdint>
#include <memory>
#include <memory_resource>
#include <span>
#include <string_view>

namespace iris::detail {

/// The dimensions of a matrix
struct Shape {
  std::size_t rows{};
  std::size_t columns{};
};

/**
 * The values of one schema node in the order they were read
 *
 * An integer column holds the integers, a boolean column its values as 0
 * and 1, and a float column the floats. A string column holds the bytes of
 * its strings one after another and their offsets, starting with 0: string
 * i is the bytes from offsets[i] to before offsets[i + 1]. A bigint column
 * holds the canonical decimal text of its values as a string column does.
 * A variant column holds the arm of each value in `tags` and its row in the
 * record column of that arm in `rows`; the record column of an arm holds
 * the row of the variant value that owns each of its records in `owners`.
 * A record column
 * counts its records: record i has row i of each field column, a field
 * that a discarded read writes included. An array column holds offsets
 * into its element column, starting with 0: array i has the elements from
 * row offsets[i] to before offsets[i + 1]. A matrix column holds the shape
 * of each matrix and, like an array column, offsets into its cell column:
 * matrix i has the cells from offsets[i] to before offsets[i + 1], in row
 * order.
 */
struct Column {
  Seq<std::int64_t> ints;
  Seq<double> floats;
  Seq<char> chars;
  Seq<std::size_t> offsets;
  Seq<Shape> shapes;
  std::size_t records = 0;
  Seq<std::size_t> tags;
  Seq<std::size_t> rows;
  Seq<std::size_t> owners;
  /// Whether each value is present, for a column whose values may be
  /// absent. An absent value has a placeholder: 0, an empty string, array
  /// or matrix, or a record of placeholders.
  Seq<bool> present;

  /// Append the string `text` to a string column
  void push_text(std::string_view text) {
    chars.insert(chars.end(), text.begin(), text.end());
    offsets.push_back(chars.size());
  }
  /// Return string `row` of a string or bigint column
  [[nodiscard]] std::string_view text(std::size_t row) const {
    return {chars.data() + offsets[row], offsets[row + 1] - offsets[row]};
  }
};

/// The columns of a read, one for each node of its schema
struct Columns {
  explicit Columns(std::shared_ptr<const SchemaTable> table);

  /// Return the number of values in column `column`
  [[nodiscard]] std::size_t size(std::size_t column) const;
  /// Make room for `rows` more values in column `column`, without the bytes
  /// of its strings
  void reserve(std::size_t column, std::size_t rows);
  /// Remove the values of column `column`, keeping its storage
  void clear(std::size_t column);
  /// Return the node of column `column`
  [[nodiscard]] const SchemaNode &node(std::size_t column) const {
    return schema->nodes[column];
  }

  std::shared_ptr<const SchemaTable> schema;
  Seq<Column> columns;
  /// The resource of the read, from which projections allocate
  std::pmr::memory_resource *memory = &Allocator<char>().memory();
  /// The work left to the read when it handed these columns on, which
  /// rendering them as dzn continues to charge
  Work work{};
};

/// The owned result of a read
struct DataImpl {
  explicit DataImpl(Columns values) : columns(std::move(values)) {}

  Columns columns;
};

/**
 * Rows that a path selects in one column: one row, or a range of rows
 *
 * Walking a path through records keeps the rows; walking into the elements
 * of arrays replaces them by all their elements.
 */
struct Selection {
  std::size_t column{};
  std::size_t first{};
  std::size_t last{};
  /// Whether it selects the single value at `first`
  bool single = true;
  /// Whether the path to it crosses an optional schema
  bool optional = false;

  /// Select field `field` of the selected records
  void field(const Columns &columns, std::size_t field);
  /// Select the elements of the selected arrays, and return the offsets
  /// that divide them among those arrays when there is more than one
  std::span<const std::size_t> cross(const Columns &columns);
};

/// Return the path of row `row` of column `column` from the column `root`,
/// by default the root record
Path path_of(const Columns &columns, std::size_t column, std::size_t row,
             std::size_t root = 0);

/// Make the public views of the internal representation
struct DataAccess {
  static Schema schema(const SchemaTable *table, std::size_t node) {
    return {table, node};
  }
  static Value value(const Columns *columns, std::size_t column,
                     std::size_t row) {
    return {columns, column, row};
  }
  static Data data(std::shared_ptr<const DataImpl> impl) {
    return Data(std::move(impl));
  }
  static Projection
  projection(const Columns *columns, const Selection &at,
             std::pmr::vector<std::span<const std::size_t>> levels) {
    return {columns, at.column,         at.first,
            at.last, std::move(levels), at.optional};
  }
  static const Columns *columns(const Value &value) { return value.columns_; }
  static Selection selection(const Value &value) {
    return {
        .column = value.column_, .first = value.row_, .last = value.row_ + 1};
  }
};

} // namespace iris::detail
