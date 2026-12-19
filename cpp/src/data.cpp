#include <iris/data.hpp>

#include "columns.hpp"
#include "memory.hpp"

#include <algorithm>
#include <cstddef>
#include <string>
#include <utility>

namespace iris {

namespace {

/// Return `text` with its control characters escaped, so that a call site
/// shows on one line
std::string escape_controls(std::string_view text) {
  std::string escaped;
  escaped.reserve(text.size());
  const auto hex = [&](unsigned value) {
    constexpr std::string_view digits = "0123456789abcdef";
    escaped += "\\u{";
    if (value >= 16)
      escaped.push_back(digits[value / 16]);
    escaped.push_back(digits[value % 16]);
    escaped.push_back('}');
  };
  for (std::size_t i = 0; i < text.size(); i++) {
    const auto byte = static_cast<unsigned char>(text[i]);
    if (byte == '\t')
      escaped += "\\t";
    else if (byte == '\n')
      escaped += "\\n";
    else if (byte == '\r')
      escaped += "\\r";
    else if ((byte < 0x20) || (byte == 0x7f))
      hex(byte);
    else if ((byte == 0xc2) && (i + 1 < text.size()) &&
             (static_cast<unsigned char>(text[i + 1]) >= 0x80) &&
             (static_cast<unsigned char>(text[i + 1]) <= 0x9f)) {
      // A C1 control character, U+0080 to U+009F
      hex(static_cast<unsigned char>(text[i + 1]));
      i++;
    } else {
      escaped.push_back(text[i]);
    }
  }
  return escaped;
}

/// Return `file:line:column` of `site`
std::string site_text(const std::source_location &site) {
  return escape_controls(std::string(site.file_name()) + ":" +
                         std::to_string(site.line()) + ":" +
                         std::to_string(site.column()));
}

/// Throw AccessError for an access to a value of kind `kind` that needs
/// `needed`
[[noreturn]] void wrong_kind(Kind kind, std::string_view needed) {
  throw AccessError("the value is " + std::string(kind_name(kind)) + ", not " +
                    std::string(needed));
}

/// Throw AccessError unless `i` is below `size`
void check_index(std::size_t i, std::size_t size) {
  if (i >= size)
    throw AccessError("index " + std::to_string(i) + " is out of range for " +
                      std::to_string(size) + " items");
}

/// Return the index of field `name` of the record node `node`; throws
/// AccessError if it has none
std::size_t field_index(const detail::SchemaNode &node, std::string_view name) {
  const auto it = std::ranges::find(node.names, name);
  if (it == node.names.end())
    throw AccessError("the record has no field `" + std::string(name) + '`');
  return static_cast<std::size_t>(it - node.names.begin());
}

} // namespace

std::string_view kind_name(Kind kind) {
  switch (kind) {
  case Kind::Int:
    return "int";
  case Kind::Float:
    return "float";
  case Kind::String:
    return "string";
  case Kind::Record:
    return "record";
  case Kind::Array:
    return "array";
  case Kind::Matrix:
    return "matrix";
  }
  return "";
}

AccessError::AccessError(const std::string &message,
                         std::source_location call_site)
    : std::logic_error(message + "\ncall site: " + site_text(call_site)),
      call_site_(call_site) {}

/*
 * Schemas
 */

namespace {

/// Return the node of a schema view; throws AccessError for an empty view
const detail::SchemaNode &node_of(const detail::SchemaTable *table,
                                  std::size_t node) {
  if (table == nullptr)
    throw AccessError("the schema view is empty");
  return table->nodes[node];
}

} // namespace

Kind Schema::kind() const { return node_of(table_, node_).kind; }

bool Schema::optional() const { return node_of(table_, node_).optional; }

std::optional<int> Schema::places() const {
  return node_of(table_, node_).places;
}

std::size_t Schema::size() const {
  const detail::SchemaNode &node = node_of(table_, node_);
  if (node.kind != Kind::Record)
    wrong_kind(node.kind, "a record");
  return node.names.size();
}

std::string_view Schema::name(std::size_t i) const {
  check_index(i, size());
  return table_->nodes[node_].names[i];
}

Schema Schema::field(std::size_t i) const {
  check_index(i, size());
  return {table_, table_->nodes[node_].children[i]};
}

Schema Schema::field(std::string_view name) const {
  const detail::SchemaNode &node = node_of(table_, node_);
  if (node.kind != Kind::Record)
    wrong_kind(node.kind, "a record");
  return {table_, node.children[field_index(node, name)]};
}

Schema Schema::element() const {
  const detail::SchemaNode &node = node_of(table_, node_);
  if ((node.kind != Kind::Array) && (node.kind != Kind::Matrix))
    wrong_kind(node.kind, "an array or a matrix");
  return {table_, node.children.front()};
}

/*
 * Values
 */

namespace {

/// Return the columns of a value view; throws AccessError for an empty view
const detail::Columns &columns_of(const detail::Columns *columns) {
  if (columns == nullptr)
    throw AccessError("the value view is empty");
  return *columns;
}

/// Return whether row `row` of column `column` is present: whether every
/// column that keeps presence says so, on the chain from the column through
/// the records that hold it to the nearest array or matrix
bool is_present(const detail::Columns &columns, std::size_t column,
                std::size_t row) {
  while (true) {
    const detail::SchemaNode &node = columns.node(column);
    if (node.may_be_absent && !columns.columns[column].present[row])
      return false;
    if ((node.parent == detail::no_node) ||
        (columns.node(node.parent).kind != Kind::Record))
      return true;
    column = node.parent;
  }
}

/// Return the columns of a value view whose value is present; throws
/// AccessError for an empty view or an absent value
const detail::Columns &payload_of(const detail::Columns *columns,
                                  std::size_t column, std::size_t row) {
  const detail::Columns &values = columns_of(columns);
  if (!is_present(values, column, row))
    throw AccessError("the value is absent");
  return values;
}

} // namespace

Kind Value::kind() const { return columns_of(columns_).node(column_).kind; }

Schema Value::schema() const {
  return detail::DataAccess::schema(columns_of(columns_).schema.get(), column_);
}

bool Value::present() const {
  return is_present(columns_of(columns_), column_, row_);
}

std::size_t Value::size() const {
  const detail::Columns &columns = payload_of(columns_, column_, row_);
  const detail::SchemaNode &node = columns.node(column_);
  switch (node.kind) {
  case Kind::Record:
    return node.names.size();
  case Kind::Array: {
    const detail::Seq<std::size_t> &offsets = columns.columns[column_].offsets;
    return offsets[row_ + 1] - offsets[row_];
  }
  case Kind::Int:
  case Kind::Float:
  case Kind::String:
  case Kind::Matrix:
    break;
  }
  wrong_kind(node.kind, "a record or an array");
}

Value Value::elements() const {
  const Kind kind = payload_of(columns_, column_, row_).node(column_).kind;
  if (kind != Kind::Array)
    wrong_kind(kind, "an array");
  return *this;
}

Value Value::operator[](std::size_t i) const {
  const detail::Columns &columns = payload_of(columns_, column_, row_);
  const detail::SchemaNode &node = columns.node(column_);
  if (node.kind != Kind::Array)
    wrong_kind(node.kind, "an array");
  const detail::Seq<std::size_t> &offsets = columns.columns[column_].offsets;
  check_index(i, offsets[row_ + 1] - offsets[row_]);
  return {columns_, node.children.front(), offsets[row_] + i};
}

Value Value::operator[](std::string_view name) const {
  const detail::Columns &columns = payload_of(columns_, column_, row_);
  const detail::SchemaNode &node = columns.node(column_);
  if (node.kind != Kind::Record)
    wrong_kind(node.kind, "a record");
  return {columns_, node.children[field_index(node, name)], row_};
}

Field Value::field_at(std::size_t i) const {
  const detail::SchemaNode &node = columns_of(columns_).node(column_);
  check_index(i, node.names.size());
  return {.name = node.names[i],
          .value = Value(columns_, node.children[i], row_)};
}

Fields Value::fields() const {
  const Kind kind = payload_of(columns_, column_, row_).node(column_).kind;
  if (kind != Kind::Record)
    wrong_kind(kind, "a record");
  return Fields(*this);
}

std::int64_t Value::integer() const {
  const detail::Columns &columns = payload_of(columns_, column_, row_);
  const Kind kind = columns.node(column_).kind;
  if (kind != Kind::Int)
    wrong_kind(kind, "an int");
  return columns.columns[column_].ints[row_];
}

double Value::number() const {
  const detail::Columns &columns = payload_of(columns_, column_, row_);
  const Kind kind = columns.node(column_).kind;
  if (kind != Kind::Float)
    wrong_kind(kind, "a float");
  return columns.columns[column_].floats[row_];
}

std::string_view Value::text() const {
  const detail::Columns &columns = payload_of(columns_, column_, row_);
  const Kind kind = columns.node(column_).kind;
  if (kind != Kind::String)
    wrong_kind(kind, "a string");
  return columns.columns[column_].text(row_);
}

namespace {

/// Return the column of the cells of the matrix at row `row` of column
/// `column`, which must have cells of kind `cell`, and the offset and
/// count of its cells there
const detail::Column &matrix_cells(const detail::Columns &columns,
                                   std::size_t column, std::size_t row,
                                   Kind cell, std::size_t &first,
                                   std::size_t &count) {
  const detail::SchemaNode &node = columns.node(column);
  if (node.kind != Kind::Matrix)
    wrong_kind(node.kind, "a matrix");
  const Kind kind = columns.node(node.children.front()).kind;
  if (kind != cell)
    throw AccessError("the matrix has " + std::string(kind_name(kind)) +
                      " cells, not " + std::string(kind_name(cell)) + " cells");
  const detail::Column &matrix = columns.columns[column];
  first = matrix.offsets[row];
  count = matrix.offsets[row + 1] - first;
  return columns.columns[node.children.front()];
}

} // namespace

IntMatrix Value::int_matrix() const {
  const detail::Columns &columns = payload_of(columns_, column_, row_);
  std::size_t first = 0;
  std::size_t count = 0;
  const detail::Column &cells =
      matrix_cells(columns, column_, row_, Kind::Int, first, count);
  const detail::Shape shape = columns.columns[column_].shapes[row_];
  return {std::span<const std::int64_t>(cells.ints).subspan(first, count),
          shape.rows, shape.columns};
}

FloatMatrix Value::float_matrix() const {
  const detail::Columns &columns = payload_of(columns_, column_, row_);
  std::size_t first = 0;
  std::size_t count = 0;
  const detail::Column &cells =
      matrix_cells(columns, column_, row_, Kind::Float, first, count);
  const detail::Shape shape = columns.columns[column_].shapes[row_];
  return {std::span<const double>(cells.floats).subspan(first, count),
          shape.rows, shape.columns};
}

Projection Value::project(std::string_view path) const {
  const detail::Columns &columns = payload_of(columns_, column_, row_);
  detail::Selection at = detail::DataAccess::selection(*this);
  std::pmr::vector<std::span<const std::size_t>> levels(columns.memory);
  if (path.empty())
    throw AccessError("the projection path is empty");
  std::size_t start = 0;
  while (start <= path.size()) {
    const std::size_t dot = std::min(path.find('.', start), path.size());
    const std::string_view name = path.substr(start, dot - start);
    while (columns.node(at.column).kind == Kind::Array) {
      const std::span<const std::size_t> divides = at.cross(columns);
      if (!divides.empty())
        levels.push_back(divides);
    }
    const detail::SchemaNode &node = columns.node(at.column);
    if (node.kind != Kind::Record)
      throw AccessError("`" + std::string(name) + "` selects a field of " +
                        std::string(kind_name(node.kind)) + " values");
    at.field(columns, field_index(node, name));
    start = dot + 1;
  }
  return detail::DataAccess::projection(columns_, at, std::move(levels));
}

/*
 * Matrices
 */

std::span<const std::int64_t> IntMatrix::operator[](std::size_t i) const {
  check_index(i, rows_);
  return cells_.subspan(i * columns_, columns_);
}

std::span<const double> FloatMatrix::operator[](std::size_t i) const {
  check_index(i, rows_);
  return cells_.subspan(i * columns_, columns_);
}

/*
 * Projections
 */

Kind Projection::kind() const {
  return columns_of(columns_).node(column_).kind;
}

Value Projection::operator[](std::size_t i) const {
  if (rank() != 1)
    throw AccessError("a projection of rank " + std::to_string(rank()) +
                      " has rows, not values");
  check_index(i, size());
  return detail::DataAccess::value(columns_, column_, first_ + i);
}

Projection Projection::row(std::size_t i) const {
  if (rank() < 2)
    throw AccessError("a projection of rank 1 has values, not rows");
  check_index(i, size());
  std::size_t lo = levels_.front()[i];
  std::size_t hi = levels_.front()[i + 1];
  std::pmr::vector<std::span<const std::size_t>> levels(
      levels_.get_allocator());
  for (std::size_t k = 1; k < levels_.size(); k++) {
    const std::span<const std::size_t> sub =
        levels_[k].subspan(lo - levels_[k - 1].front(), hi - lo + 1);
    levels.push_back(sub);
    lo = sub.front();
    hi = sub.back();
  }
  return {columns_, column_, lo, hi, std::move(levels), optional_};
}

std::span<const std::int64_t> Projection::ints() const {
  if (rank() != 1)
    throw AccessError("a projection of rank " + std::to_string(rank()) +
                      " has rows, not integers");
  if (optional_)
    throw AccessError("the projection is optional, so a value may be absent");
  const Kind kind = this->kind();
  if (kind != Kind::Int)
    wrong_kind(kind, "an int");
  return std::span<const std::int64_t>(columns_->columns[column_].ints)
      .subspan(first_, last_ - first_);
}

std::span<const double> Projection::floats() const {
  if (rank() != 1)
    throw AccessError("a projection of rank " + std::to_string(rank()) +
                      " has rows, not floats");
  if (optional_)
    throw AccessError("the projection is optional, so a value may be absent");
  const Kind kind = this->kind();
  if (kind != Kind::Float)
    wrong_kind(kind, "a float");
  return std::span<const double>(columns_->columns[column_].floats)
      .subspan(first_, last_ - first_);
}

IntRows Projection::int_rows() const {
  if (rank() != 2)
    throw AccessError("a projection of rank " + std::to_string(rank()) +
                      " is not rows of integers");
  if (optional_)
    throw AccessError("the projection is optional, so a value may be absent");
  const Kind kind = this->kind();
  if (kind != Kind::Int)
    wrong_kind(kind, "an int");
  return {columns_->columns[column_].ints.data(), levels_.front()};
}

/*
 * Data
 */

Data::Data(std::shared_ptr<const detail::DataImpl> impl)
    : impl_(std::move(impl)) {}

Schema Data::schema() const {
  return detail::DataAccess::schema(impl_->columns.schema.get(), 0);
}

Value Data::root() const {
  return detail::DataAccess::value(&impl_->columns, 0, 0);
}

} // namespace iris
