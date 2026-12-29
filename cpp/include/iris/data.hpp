#pragma once

#include <iris/error.hpp>
#include <iris/export.hpp>

#include <cstddef>
#include <cstdint>
#include <expected>
#include <iterator>
#include <memory>
#include <memory_resource>
#include <optional>
#include <source_location>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

namespace iris {

namespace detail {
struct SchemaTable;
struct Columns;
struct DataImpl;
struct DataAccess;
} // namespace detail

/// The kind of a schema and of the values it describes
/// (spec/1.0/data.md). More kinds are to come.
enum class Kind {
  Int,     ///< A signed 64-bit integer, which a decimal reader scales by its
           ///< places
  Float,   ///< A finite binary64 number
  String,  ///< Text of Unicode scalar values, as UTF-8
  Record,  ///< Named fields in declaration order
  Array,   ///< Elements of one schema, indexed from 0
  Matrix,  ///< Rows of int, bigint or float cells, which keeps its number of
           ///< columns even without rows
  BigInt,  ///< An exact integer of any size, as canonical decimal text
  Bool,    ///< A computed truth value
  Variant, ///< One of several tagged arms, each a record, as a choice reads
};

/// Return the spelling of `kind` in canonical schemas: `int`, `float`,
/// `string`, `record`, `array`, `matrix`, `bigint`, `bool` or `variant`
IRIS_API std::string_view kind_name(Kind kind);

/**
 * Misuse of the data accessors: an unknown field, an access that does not fit
 * the kind of a value, or an index out of range. It is not a language error.
 *
 * An error made with a call site shows it after the message on a line
 * `call site: file:line:column`.
 */
class IRIS_EXCEPTION AccessError : public std::logic_error {
public:
  using std::logic_error::logic_error;
  /// An error with the message `message`, made by the host call
  /// `call_site`, which what() shows after the message
  IRIS_API AccessError(const std::string &message,
                       std::source_location call_site);

  /// Return the host call that made the misuse, if the error names one
  [[nodiscard]] const std::optional<std::source_location> &call_site() const {
    return call_site_;
  }

private:
  std::optional<std::source_location> call_site_;
};

namespace detail {

/// An iterator over the items of a copy of `Range`, by index
template <class Range> class IndexIterator {
public:
  // NOLINTBEGIN(readability-identifier-naming)
  /// The type of the items
  using value_type = decltype(std::declval<const Range &>()[std::size_t{}]);
  /// The type of the distance between two iterators
  using difference_type = std::ptrdiff_t;
  // NOLINTEND(readability-identifier-naming)

  IndexIterator() = default;
  IndexIterator(Range range, std::size_t index)
      : range_(std::move(range)), index_(index) {}

  value_type operator*() const { return range_[index_]; }
  IndexIterator &operator++() {
    ++index_;
    return *this;
  }
  IndexIterator operator++(int) {
    IndexIterator old = *this;
    ++index_;
    return old;
  }
  friend bool operator==(const IndexIterator &a, const IndexIterator &b) {
    return a.index_ == b.index_;
  }

private:
  Range range_{};
  std::size_t index_ = 0;
};

} // namespace detail

/**
 * A borrowed view of a schema: a record of named fields, an array of
 * elements, a matrix of cells, a variant of tagged arms, an integer, a
 * bigint, a float, a string or a boolean
 *
 * A schema may be optional: its values may be absent (spec/1.0/values.md,
 * optional values). kind(), size(), field() and element() then describe the
 * values that are present. It stays valid while the Spec or Data it came
 * from, or a copy of it, exists.
 *
 * A variant shows its arms in branch order. Once a successful check
 * establishes the tag of its values, it shows that arm alone.
 */
class Schema {
public:
  /// Return the kind
  [[nodiscard]] IRIS_API Kind kind() const;
  /// Return whether the values may be absent, which the canonical schema
  /// shows as `{"optional": S}`. A successful check that establishes their
  /// presence makes them not optional.
  [[nodiscard]] IRIS_API bool optional() const;
  /// Return the places of an int that a decimal reader `decimal places p`
  /// reads: the int is the number times 10 to the power p. Any other
  /// schema has none, a computed int included.
  [[nodiscard]] IRIS_API std::optional<int> places() const;
  /// Return the number of fields of a record
  [[nodiscard]] IRIS_API std::size_t size() const;
  /// Return the name of field `i` of a record, in declaration order
  [[nodiscard]] IRIS_API std::string_view name(std::size_t i) const;
  /// Return the schema of field `i` of a record
  [[nodiscard]] IRIS_API Schema field(std::size_t i) const;
  /// Return the schema of the field `name` of a record
  [[nodiscard]] IRIS_API Schema field(std::string_view name) const;
  /// Return the schema of the elements of an array, or of the cells of a
  /// matrix
  [[nodiscard]] IRIS_API Schema element() const;
  /// Return the number of arms that a variant shows
  [[nodiscard]] IRIS_API std::size_t arms() const;
  /// Return the tag of arm `i` that a variant shows
  [[nodiscard]] IRIS_API std::string_view tag(std::size_t i) const;
  /// Return the record schema of arm `i` that a variant shows
  [[nodiscard]] IRIS_API Schema arm(std::size_t i) const;
  /// Return the record schema of the arm `tag` that a variant shows
  [[nodiscard]] IRIS_API Schema arm(std::string_view tag) const;

private:
  friend struct detail::DataAccess;

  Schema(const detail::SchemaTable *table, std::size_t node)
      : table_(table), node_(node) {}

  const detail::SchemaTable *table_;
  std::size_t node_;
};

class Projection;
struct FieldValue;
class Fields;
class IntMatrix;
class FloatMatrix;
class BigIntMatrix;

/**
 * A borrowed view of one value of a Data: an integer, a bigint, a float, a
 * string, a boolean, a record, an array, a matrix or a variant
 *
 * It stays valid while the Data, or a copy of it, exists, whatever happens
 * to the Spec that read it. An access that does not fit the kind of the
 * value throws AccessError. An array is a range of its elements.
 *
 * A variant has the tag of its arm and that arm's record: size(),
 * operator[](std::string_view), field() and fields() reach the fields of
 * the record. A field that only another arm has throws AccessError.
 *
 * A value of an optional schema may be absent. kind() and schema() describe
 * an absent value too, but every other access to it throws AccessError.
 */
class Value {
public:
  /// An iterator over the elements of an array
  using iterator = // NOLINT(readability-identifier-naming)
      detail::IndexIterator<Value>;

  /// An empty view, which every access rejects
  Value() = default;

  /// Return the kind
  [[nodiscard]] IRIS_API Kind kind() const;
  /// Return the schema
  [[nodiscard]] IRIS_API Schema schema() const;
  /// Return whether the value is present, which it always is unless its
  /// schema, or that of a record that holds it, is optional
  [[nodiscard]] IRIS_API bool present() const;
  /// Return the number of elements of an array, or of fields of a record or
  /// of the arm of a variant
  [[nodiscard]] IRIS_API std::size_t size() const;
  /// Return element `i` of an array
  [[nodiscard]] IRIS_API Value operator[](std::size_t i) const;
  /// Return the field `name` of a record or of the arm of a variant
  [[nodiscard]] IRIS_API Value operator[](std::string_view name) const;
  /// Return the field `name` of a record or of the arm of a variant
  [[nodiscard]] Value field(std::string_view name) const {
    return (*this)[name];
  }
  /// Return the fields of a record, or of the arm of a variant, in
  /// declaration order
  [[nodiscard]] IRIS_API Fields fields() const;
  /// Return an integer
  [[nodiscard]] IRIS_API std::int64_t integer() const;
  /// Return the canonical decimal text of a bigint: an optional `-` and
  /// digits without leading zeros, which stays valid while the Data, or a
  /// copy of it, exists
  [[nodiscard]] IRIS_API std::string_view bigint() const;
  /// Return a float
  [[nodiscard]] IRIS_API double number() const;
  /// Return a boolean
  [[nodiscard]] IRIS_API bool boolean() const;
  /// Return the tag of the arm of a variant
  [[nodiscard]] IRIS_API std::string_view tag() const;
  /// Return the record of the arm of a variant
  [[nodiscard]] IRIS_API Value arm() const;
  /// Return the UTF-8 text of a string, which stays valid while the Data,
  /// or a copy of it, exists
  [[nodiscard]] IRIS_API std::string_view text() const;
  /// Return a matrix of integers
  [[nodiscard]] IRIS_API IntMatrix int_matrix() const;
  /// Return a matrix of floats
  [[nodiscard]] IRIS_API FloatMatrix float_matrix() const;
  /// Return a matrix of bigints
  [[nodiscard]] IRIS_API BigIntMatrix bigint_matrix() const;
  /// Return the values that the dotted field path `path` selects through
  /// every array below this value, such as `steps.duration`, and through
  /// the arrays of the last field, so that `sizes` of an array of ints has
  /// rank 1. It passes through a variant that shows one arm.
  [[nodiscard]] IRIS_API Projection project(std::string_view path) const;

  /// Return an iterator at the first element of an array
  [[nodiscard]] iterator begin() const { return {elements(), 0}; }
  /// Return an iterator past the last element of an array
  [[nodiscard]] iterator end() const { return {elements(), size()}; }

private:
  friend struct detail::DataAccess;
  friend class Fields;

  Value(const detail::Columns *columns, std::size_t column, std::size_t row)
      : columns_(columns), column_(column), row_(row) {}
  /// Return this value, which must be an array
  [[nodiscard]] IRIS_API Value elements() const;
  /// Return field `i` of a record
  [[nodiscard]] IRIS_API FieldValue field_at(std::size_t i) const;

  const detail::Columns *columns_ = nullptr;
  std::size_t column_ = 0;
  std::size_t row_ = 0;
};

/// A field of a record: its name and value
struct FieldValue {
  /// The name
  std::string_view name;
  /// The value
  Value value;
};

/// The fields of a record in declaration order, a range of FieldValue
class Fields {
public:
  /// An iterator over the fields
  using iterator = // NOLINT(readability-identifier-naming)
      detail::IndexIterator<Fields>;

  /// No fields
  Fields() = default;
  /// The fields of `record`, which is a record
  explicit Fields(Value record) : record_(record), size_(record.size()) {}

  /// Return the number of fields
  [[nodiscard]] std::size_t size() const { return size_; }
  /// Return field `i`
  [[nodiscard]] FieldValue operator[](std::size_t i) const {
    return record_.field_at(i);
  }
  /// Return an iterator at the first field
  [[nodiscard]] iterator begin() const { return {*this, 0}; }
  /// Return an iterator past the last field
  [[nodiscard]] iterator end() const { return {*this, size_}; }

private:
  Value record_;
  std::size_t size_ = 0;
};

/// The rows of a projection of rank 2 over integers, each a contiguous span
/// of the data, empty rows included
class IntRows {
public:
  /// An iterator over the rows
  using iterator = // NOLINT(readability-identifier-naming)
      detail::IndexIterator<IntRows>;

  /// No rows
  IntRows() = default;
  /// The rows of `values` that `offsets` delimits: row i runs from
  /// `values[offsets[i]]` to before `values[offsets[i + 1]]`
  IntRows(const std::int64_t *values, std::span<const std::size_t> offsets)
      : values_(values), offsets_(offsets) {}

  /// Return the number of rows
  [[nodiscard]] std::size_t size() const {
    return offsets_.empty() ? 0 : offsets_.size() - 1;
  }
  /// Return row `i`
  [[nodiscard]] std::span<const std::int64_t> operator[](std::size_t i) const {
    return {values_ + offsets_[i], offsets_[i + 1] - offsets_[i]};
  }
  /// Return an iterator at the first row
  [[nodiscard]] iterator begin() const { return {*this, 0}; }
  /// Return an iterator past the last row
  [[nodiscard]] iterator end() const { return {*this, size()}; }

private:
  const std::int64_t *values_ = nullptr;
  std::span<const std::size_t> offsets_;
};

/**
 * A borrowed view of a matrix of integers: rows() rows of columns() cells,
 * stored one row after another
 *
 * It stays valid while the Data, or a copy of it, exists, and it keeps the
 * number of columns of a matrix without rows. It is a range of its rows,
 * and `std::mdspan(cells().data(), rows(), columns())` views the same
 * cells.
 */
class IntMatrix {
public:
  /// An iterator over the rows
  using iterator = // NOLINT(readability-identifier-naming)
      detail::IndexIterator<IntMatrix>;

  /// A matrix of no rows and no columns
  IntMatrix() = default;

  /// Return the number of rows
  [[nodiscard]] std::size_t rows() const { return rows_; }
  /// Return the number of columns
  [[nodiscard]] std::size_t columns() const { return columns_; }
  /// Return the cells in row order
  [[nodiscard]] std::span<const std::int64_t> cells() const { return cells_; }
  /// Return row `i`
  [[nodiscard]] IRIS_API std::span<const std::int64_t>
  operator[](std::size_t i) const;
  /// Return an iterator at the first row
  [[nodiscard]] iterator begin() const { return {*this, 0}; }
  /// Return an iterator past the last row
  [[nodiscard]] iterator end() const { return {*this, rows_}; }

private:
  friend class Value;

  IntMatrix(std::span<const std::int64_t> cells, std::size_t rows,
            std::size_t columns)
      : cells_(cells), rows_(rows), columns_(columns) {}

  std::span<const std::int64_t> cells_;
  std::size_t rows_ = 0;
  std::size_t columns_ = 0;
};

/**
 * A borrowed view of a matrix of floats: rows() rows of columns() cells,
 * stored one row after another
 *
 * It is to float cells what IntMatrix is to integer cells, with the same
 * lifetime and shape.
 */
class FloatMatrix {
public:
  /// An iterator over the rows
  using iterator = // NOLINT(readability-identifier-naming)
      detail::IndexIterator<FloatMatrix>;

  /// A matrix of no rows and no columns
  FloatMatrix() = default;

  /// Return the number of rows
  [[nodiscard]] std::size_t rows() const { return rows_; }
  /// Return the number of columns
  [[nodiscard]] std::size_t columns() const { return columns_; }
  /// Return the cells in row order
  [[nodiscard]] std::span<const double> cells() const { return cells_; }
  /// Return row `i`
  [[nodiscard]] IRIS_API std::span<const double>
  operator[](std::size_t i) const;
  /// Return an iterator at the first row
  [[nodiscard]] iterator begin() const { return {*this, 0}; }
  /// Return an iterator past the last row
  [[nodiscard]] iterator end() const { return {*this, rows_}; }

private:
  friend class Value;

  FloatMatrix(std::span<const double> cells, std::size_t rows,
              std::size_t columns)
      : cells_(cells), rows_(rows), columns_(columns) {}

  std::span<const double> cells_;
  std::size_t rows_ = 0;
  std::size_t columns_ = 0;
};

/**
 * A borrowed view of a matrix of bigints: rows() rows of columns() cells,
 * each the canonical decimal text of a bigint
 *
 * It is to bigint cells what IntMatrix is to integer cells, with the same
 * lifetime and shape. The cells have no contiguous numbers; cell() returns
 * the text of each.
 */
class BigIntMatrix {
public:
  /// A matrix of no rows and no columns
  BigIntMatrix() = default;

  /// Return the number of rows
  [[nodiscard]] std::size_t rows() const { return rows_; }
  /// Return the number of columns
  [[nodiscard]] std::size_t columns() const { return columns_; }
  /// Return the text of the cell in row `i` and column `j`, which stays
  /// valid while the Data, or a copy of it, exists
  [[nodiscard]] IRIS_API std::string_view cell(std::size_t i,
                                               std::size_t j) const;

private:
  friend class Value;

  BigIntMatrix(const detail::Columns *values, std::size_t cells,
               std::size_t first, std::size_t rows, std::size_t columns)
      : values_(values), cells_(cells), first_(first), rows_(rows),
        columns_(columns) {}

  const detail::Columns *values_ = nullptr;
  /// The column of the cells, and the row of the first cell there
  std::size_t cells_ = 0;
  std::size_t first_ = 0;
  std::size_t rows_ = 0;
  std::size_t columns_ = 0;
};

/**
 * The values that a field path selects through every array on the way
 * (spec/1.0/values.md, projection)
 *
 * In a job shop, `jobs.steps.duration` has rank 2: one row of durations per
 * job, empty rows included, as `jobs[i].steps[j].duration` is element j of
 * row i. A path ends in the elements of the arrays of its last field, so
 * `jobs.steps` has rank 2 too, of the step records. A projection borrows
 * the data like Value; it copies no values.
 *
 * A projection through an optional schema is optional: its values may be
 * absent, so it has no contiguous numbers, and ints(), floats() and
 * int_rows() throw AccessError.
 */
class Projection {
public:
  /// Return the number of array layers the projection crosses
  [[nodiscard]] std::size_t rank() const { return levels_.size() + 1; }
  /// Return the number of items of the outermost layer
  [[nodiscard]] std::size_t size() const {
    return levels_.empty() ? last_ - first_ : levels_.front().size() - 1;
  }
  /// Return the kind of the selected values
  [[nodiscard]] IRIS_API Kind kind() const;
  /// Return whether the path crosses or ends at an optional schema, so that
  /// a selected value may be absent
  [[nodiscard]] bool optional() const { return optional_; }
  /// Return value `i` of a projection of rank 1, which may be absent
  [[nodiscard]] IRIS_API Value operator[](std::size_t i) const;
  /// Return row `i` of a projection of rank 2 or more, a projection of one
  /// rank less
  [[nodiscard]] IRIS_API Projection row(std::size_t i) const;
  /// Return the integers of a projection of rank 1 that is not optional
  [[nodiscard]] IRIS_API std::span<const std::int64_t> ints() const;
  /// Return the floats of a projection of rank 1 that is not optional
  [[nodiscard]] IRIS_API std::span<const double> floats() const;
  /// Return the rows of integers of a projection of rank 2 that is not
  /// optional
  [[nodiscard]] IRIS_API IntRows int_rows() const;

private:
  friend struct detail::DataAccess;

  Projection(const detail::Columns *columns, std::size_t column,
             std::size_t first, std::size_t last,
             std::pmr::vector<std::span<const std::size_t>> levels,
             bool optional)
      : columns_(columns), column_(column), first_(first), last_(last),
        levels_(std::move(levels)), optional_(optional) {}

  const detail::Columns *columns_;
  /// The column of the selected values
  std::size_t column_;
  /// The rows of the selected values in their column
  std::size_t first_;
  std::size_t last_;
  /// For each layer but the innermost, the offsets that divide the items of
  /// the next layer among its items
  std::pmr::vector<std::span<const std::size_t>> levels_;
  /// Whether a selected value may be absent
  bool optional_;
};

/**
 * The owned result of a read: a record with the fields of the reader spec
 *
 * Copies share the result, which never changes, so they are cheap. Views
 * from it stay valid while a copy exists, independent of the Spec that read
 * it and of later reads.
 */
class Data {
public:
  /// Return the schema of the root record
  [[nodiscard]] IRIS_API Schema schema() const;
  /// Return the root record
  [[nodiscard]] IRIS_API Value root() const;
  /// Return the field `name` of the root record
  [[nodiscard]] Value operator[](std::string_view name) const {
    return root()[name];
  }
  /// Return the values that the dotted field path `path` selects from the
  /// root record, such as `jobs.steps.duration`
  [[nodiscard]] Projection project(std::string_view path) const {
    return root().project(path);
  }

  /**
   * Return the view of the field that the typed handle `handle` names, an
   * iris::Field of `<iris/handle.hpp>`
   *
   * Throws AccessError, made at `call_site`, when the handle does not fit
   * the schema of this data: another value type or depth, a Required handle
   * of a field that can be absent, or a path that names no field.
   */
  template <class Handle>
  [[nodiscard]] Handle::View
  get(const Handle &handle,
      std::source_location call_site = std::source_location::current()) const {
    return handle.view(*this, call_site);
  }

  /// Return the view of get(), or the AccessError it throws
  template <class Handle>
  [[nodiscard]] std::expected<typename Handle::View, AccessError> try_get(
      const Handle &handle,
      std::source_location call_site = std::source_location::current()) const {
    try {
      return handle.view(*this, call_site);
    } catch (const AccessError &error) {
      return std::unexpected(error);
    }
  }
  /**
   * Return the data as a dzn document for MiniZinc (spec/1.0/data.md, dzn)
   *
   * Each top-level field becomes one or more assignments, one per line,
   * each ending in `;`. Scalars, records of scalars, simple choices and
   * arrays of those keep their form, a matrix becomes `array2d`, and the
   * records of nested arrays split into columns with shared `_offsets`. A
   * bigint is a quoted string and an absent value is `<>`.
   *
   * The whole translation is checked before anything is written, so it
   * fails with no output: with `E-EXPORT-SCHEMA` for a value outside the
   * export subset, `E-EXPORT-VALUE` for a string that holds NUL and
   * `E-EXPORT-NAME` for a name that is no MiniZinc
   * identifier, is reserved or is already exported, each at the path of
   * the field. Rendering continues the work of the read and throws
   * ResourceStop when it runs out. The text is allocated from the memory
   * resource of the spec that read the data.
   */
  [[nodiscard]] IRIS_API std::pmr::string dzn() const;
  /// Return dzn(), or the language error it throws
  [[nodiscard]] IRIS_API std::expected<std::pmr::string, Error> try_dzn() const;
  /**
   * Return the canonical data document of a read (spec/1.0/data.md,
   * operation documents): `{"iris":"1.0","schema":S,"data":v}`, with the
   * schema of the root record and its values, without a trailing newline
   *
   * Absent fields are left out of records, a bigint is a string of all its
   * digits, and a float is the shortest spelling that reads back. The text
   * is a copy, allocated from the memory resource of the spec that read the
   * data. Rendering is linear in the data, so unlike dzn() it charges no
   * work and cannot stop.
   */
  [[nodiscard]] IRIS_API std::pmr::string canonical_json() const;

private:
  friend struct detail::DataAccess;

  explicit Data(std::shared_ptr<const detail::DataImpl> impl);

  std::shared_ptr<const detail::DataImpl> impl_;
};

} // namespace iris
