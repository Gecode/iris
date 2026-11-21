/* -*- mode: C++; c-basic-offset: 2; indent-tabs-mode: nil -*- */
/*
 *  Main authors:
 *     Mikael Zayenz Lagerkvist <lagerkvist@gecode.dev>
 *
 *  Copyright:
 *     Mikael Zayenz Lagerkvist, 2026
 *
 *  This file is part of Gecode, the generic constraint
 *  development environment:
 *     http://www.gecode.dev
 *
 *  Permission is hereby granted, free of charge, to any person obtaining
 *  a copy of this software and associated documentation files (the
 *  "Software"), to deal in the Software without restriction, including
 *  without limitation the rights to use, copy, modify, merge, publish,
 *  distribute, sublicense, and/or sell copies of the Software, and to
 *  permit persons to whom the Software is furnished to do so, subject to
 *  the following conditions:
 *
 *  The above copyright notice and this permission notice shall be
 *  included in all copies or substantial portions of the Software.
 *
 *  THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
 *  EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
 *  MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
 *  NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE
 *  LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
 *  OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION
 *  WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
 *
 */

// Ported from gecode/instance/data.cpp at Gecode commit
// 599f977b7855dba2a1a5f67db1892722372067d3.

#include <iris/data.hpp>
#include <iris/handle.hpp>
#include <iris/params.hpp>

#include "call_sites.hpp"
#include "excerpt.hpp"
#include "numbers.hpp"
#include "value.hpp"

#include <algorithm>
#include <array>
#include <charconv>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <limits>
#include <optional>
#include <source_location>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace iris {

namespace detail {

/*
 * Typed access
 */

std::size_t TypedAccess::leaves(const ValueRef &v) {
  return v.value_->leaves();
}

void throw_access(const char *message) { throw AccessError(message); }

namespace {

/// Return where `misfit` is: `element 3` in a one-dimensional array,
/// `element (1, 2)` in a deeper one, and nothing for a single value
std::string misfit_position(const Misfit &misfit) {
  const std::span<const std::size_t> extents = misfit.extents;
  if (extents.empty())
    return {};
  if (extents.size() == 1)
    return "element " + std::to_string(misfit.offset);
  std::vector<std::size_t> path(extents.size());
  std::size_t rest = misfit.offset;
  for (std::size_t k = extents.size(); k-- > 0;) {
    path[k] = rest % extents[k];
    rest /= extents[k];
  }
  std::string position = "element (";
  for (std::size_t k = 0; k < path.size(); k++)
    position += (k == 0 ? "" : ", ") + std::to_string(path[k]);
  return position + ")";
}

} // namespace

void throw_misfit(const Misfit &misfit) {
  const std::string range =
      std::to_string(misfit.min) + ".." + std::to_string(misfit.max);
  const std::string value = std::to_string(misfit.value);
  const std::string position = misfit_position(misfit);
  const std::string message =
      position.empty()
          ? value + " does not fit in the target range " + range
          : position + " is " + value +
                ", which does not fit in the target range " + range;
  throw AccessError(message, misfit.call_site);
}

void throw_negative_index(std::int64_t index) {
  throw AccessError("index " + std::to_string(index) + " is negative");
}

void throw_index_out_of_range(std::uint64_t index, std::size_t extent) {
  throw AccessError("index " + std::to_string(index) +
                    " is out of range (extent " + std::to_string(extent) + ")");
}

} // namespace detail

AccessError::AccessError(const std::string &message,
                         std::source_location call_site)
    : std::logic_error(message +
                       "\ncall site: " + detail::site_text(call_site)),
      call_site_(call_site) {}

namespace detail {

/*
 * Values
 */

void Value::to_float() {
  if (type != ValueType::Int)
    return;
  for (const std::int64_t v : ints)
    floats.push_back(static_cast<double>(v));
  ints.clear();
  type = ValueType::Float;
}

void Value::push(const Value &s) {
  if (leaves() == 0) {
    type = s.type;
  } else if ((type == ValueType::String) != (s.type == ValueType::String)) {
    throw ShapeError{.code = ErrorCode::ValueTypeMix,
                     .msg = "strings and numbers are mixed"};
  } else if ((type == ValueType::Int) && (s.type == ValueType::Float)) {
    to_float();
  }
  switch (s.type) {
  case ValueType::Int:
    if (type == ValueType::Int)
      ints.push_back(s.ints[0]);
    else
      floats.push_back(static_cast<double>(s.ints[0]));
    break;
  case ValueType::Float:
    floats.push_back(s.floats[0]);
    break;
  case ValueType::String:
    strings.push_back(s.strings[0]);
    break;
  }
}

void Value::clear_list(ValueType t) {
  type = t;
  ints.clear();
  floats.clear();
  strings.clear();
  levels.resize(1);
  levels[0].assign({0, 0});
}

void Value::shape(const Seq<std::size_t> &dims) {
  levels.clear();
  std::size_t lists = 1;
  for (const std::size_t n : dims) {
    Seq<std::size_t> &offsets = levels.emplace_back();
    offsets.push_back(0);
    for (std::size_t i = 0; i < lists; i++)
      offsets.push_back(offsets.back() + n);
    lists = offsets.back();
  }
}

std::optional<Value::Position>
Value::locate(std::span<const std::size_t> path) const {
  Position at{.level = 0, .pos = 0};
  for (const std::size_t i : path) {
    if ((at.level >= depth()) || (i >= list_size(at.level, at.pos)))
      return std::nullopt;
    at.pos = levels[at.level][at.pos] + i;
    at.level++;
  }
  return at;
}

std::pair<std::size_t, std::size_t> Value::range(Position at) const {
  std::size_t from = at.pos;
  std::size_t to = at.pos + 1;
  for (std::size_t k = at.level; k < depth(); k++) {
    from = levels[k][from];
    to = levels[k][to];
  }
  return {from, to};
}

bool Value::find_extents(Position at, std::span<std::size_t> extents) const {
  // The lists of the array at the current level
  std::size_t from = at.pos;
  std::size_t to = at.pos + 1;
  for (std::size_t k = 0; k < extents.size(); k++) {
    const std::size_t level = at.level + k;
    const std::size_t extent = (from < to) ? list_size(level, from) : 0;
    for (std::size_t j = from + 1; j < to; j++)
      if (list_size(level, j) != extent)
        return false;
    extents[k] = extent;
    from = levels[level][from];
    to = levels[level][to];
  }
  return true;
}

Value Value::part(Position at) const {
  Value r(type);
  // The lists of the part at each level, then its leaves
  std::size_t from = at.pos;
  std::size_t to = at.pos + 1;
  for (std::size_t k = at.level; k < depth(); k++) {
    Seq<std::size_t> &offsets = r.levels.emplace_back();
    for (std::size_t j = from; j <= to; j++)
      offsets.push_back(levels[k][j] - levels[k][from]);
    from = levels[k][from];
    to = levels[k][to];
  }
  const auto leaves_of = [from, to](const auto &leaves) {
    return std::remove_cvref_t<decltype(leaves)>(
        leaves.begin() + static_cast<std::ptrdiff_t>(from),
        leaves.begin() + static_cast<std::ptrdiff_t>(to));
  };
  switch (type) {
  case ValueType::Int:
    r.ints = leaves_of(ints);
    break;
  case ValueType::Float:
    r.floats = leaves_of(floats);
    break;
  case ValueType::String:
    r.strings = leaves_of(strings);
    break;
  }
  return r;
}

Column::Column(ValueType t, std::size_t depth, std::size_t rows,
               std::size_t limit)
    : c_(t), d_(depth), expected_(rows), limit_(limit) {}

void Column::start_levels() { c_.levels.assign(d_ + 1, Seq<std::size_t>{0}); }

void Column::skip() {
  rows_++;
  missing_ = true;
  if (!started_)
    pending_++;
  else if (d_ == 0)
    throw ShapeError{.code = ErrorCode::RepeatMissing,
                     .msg = "is defined in only some repetitions"};
  else
    c_.levels[1].push_back(c_.levels[1].back());
}

void Column::add(Value &v) {
  rows_++;
  if (!started_) {
    if (missing_ && (v.depth() == 0))
      throw ShapeError{.code = ErrorCode::RepeatMissing,
                       .msg = "is defined in only some repetitions"};
    started_ = true;
    d_ = v.depth();
    c_.type = v.type;
    start_levels();
    reserve(v);
    for (std::size_t i = 0; i < pending_; i++)
      c_.levels[1].push_back(0);
  } else if (v.depth() != d_) {
    throw ShapeError{.code = ErrorCode::RepeatDepth,
                     .msg = "has rows of different depths"};
  }
  if (v.leaves() > 0) {
    // The type follows the values; integers become floats if needed
    if (c_.leaves() == 0)
      c_.type = v.type;
    else if ((c_.type == ValueType::String) != (v.type == ValueType::String))
      throw ShapeError{.code = ErrorCode::ValueTypeMix,
                       .msg = "mixes strings and numbers"};
    else if ((c_.type == ValueType::Int) && (v.type == ValueType::Float))
      c_.to_float();
  }
  // The lists of the row follow those of the earlier rows one level down
  for (std::size_t k = 0; k < d_; k++) {
    Seq<std::size_t> &offsets = c_.levels[k + 1];
    const std::size_t base = offsets.back();
    for (std::size_t j = 1; j < v.levels[k].size(); j++)
      offsets.push_back(base + v.levels[k][j]);
  }
  switch (c_.type) {
  case ValueType::Int:
    c_.ints.insert(c_.ints.end(), v.ints.begin(), v.ints.end());
    break;
  case ValueType::Float:
    for (const std::int64_t x : v.ints)
      c_.floats.push_back(static_cast<double>(x));
    c_.floats.insert(c_.floats.end(), v.floats.begin(), v.floats.end());
    break;
  case ValueType::String:
    for (String &x : v.strings)
      c_.strings.push_back(std::move(x));
    break;
  }
}

void Column::reserve(const Value &v) {
  // `expected_ * n` elements for `n` in the first row, at most `limit_`
  const auto times = [this](std::size_t n) {
    return (n == 0) ? 0 : std::min(expected_, limit_ / n) * n;
  };
  for (std::size_t k = 0; k < d_; k++)
    c_.levels[k + 1].reserve(1 + times(v.levels[k].size() - 1));
  switch (v.type) {
  case ValueType::Int:
    c_.ints.reserve(times(v.ints.size()));
    break;
  case ValueType::Float:
    c_.floats.reserve(times(v.floats.size()));
    break;
  case ValueType::String:
    c_.strings.reserve(times(v.strings.size()));
    break;
  }
}

Value Column::finish() {
  if (!started_) {
    // No rows added: every row is missing, so empty if it is a list
    if ((d_ == 0) && (rows_ > 0))
      throw ShapeError{.code = ErrorCode::RepeatMissing,
                       .msg = "is defined in no repetition"};
    start_levels();
    for (std::size_t i = 0; (d_ > 0) && (i < rows_); i++)
      c_.levels[1].push_back(0);
  }
  c_.levels[0].assign({0, rows_});
  return std::move(c_);
}

} // namespace detail

/*
 * Data access
 */

std::string_view type_name(ValueType type) {
  switch (type) {
  case ValueType::Int:
    return "int";
  case ValueType::Float:
    return "float";
  case ValueType::String:
    return "string";
  }
  std::unreachable();
}

ValueType ValueRef::type() const { return value_->type; }

std::size_t ValueRef::depth() const { return value_->depth() - level_; }

void ValueRef::require_array() const {
  if (depth() == 0)
    throw AccessError("the value is not an array");
}

void ValueRef::require_single(ValueType type) const {
  if (depth() != 0)
    throw AccessError("the value is an array, not a single value");
  if (value_->type != type)
    throw AccessError("the value is of type " +
                      std::string(type_name(value_->type)) + ", not " +
                      std::string(type_name(type)));
}

void ValueRef::require_row(ValueType type) const {
  if (depth() != 1)
    throw AccessError("the value is not a one-dimensional array");
  if (value_->type != type)
    throw AccessError("the array is of type " +
                      std::string(type_name(value_->type)) + ", not " +
                      std::string(type_name(type)));
}

std::size_t ValueRef::size() const {
  require_array();
  return value_->list_size(level_, pos_);
}

ValueRef ValueRef::operator[](std::size_t i) const {
  const std::size_t n = size();
  if (i >= n)
    throw AccessError("index " + std::to_string(i) + " is out of range (size " +
                      std::to_string(n) + ")");
  return {*value_, level_ + 1, value_->levels[level_][pos_] + i};
}

ValueRef ValueRef::at(std::span<const std::size_t> path) const {
  ValueRef r = *this;
  for (const std::size_t i : path)
    r = r[i];
  return r;
}

std::int64_t ValueRef::integer() const {
  require_single(ValueType::Int);
  return value_->ints[pos_];
}

double ValueRef::number() const {
  if (value_->type == ValueType::Int)
    return static_cast<double>(integer());
  require_single(ValueType::Float);
  return value_->floats[pos_];
}

std::string_view ValueRef::text() const {
  require_single(ValueType::String);
  return value_->strings[pos_];
}

std::span<const std::int64_t> ValueRef::ints() const {
  require_row(ValueType::Int);
  const auto [from, to] = value_->range({.level = level_, .pos = pos_});
  return std::span<const std::int64_t>(value_->ints).subspan(from, to - from);
}

std::span<const double> ValueRef::floats() const {
  require_row(ValueType::Float);
  const auto [from, to] = value_->range({.level = level_, .pos = pos_});
  return std::span<const double>(value_->floats).subspan(from, to - from);
}

std::pair<std::size_t, std::size_t>
ValueRef::flatten(ValueType type, std::span<std::size_t> extents) const {
  if (depth() != extents.size())
    throw AccessError("the value is not an array of depth " +
                      std::to_string(extents.size()));
  const detail::Value::Position at{.level = level_, .pos = pos_};
  const auto [from, to] = value_->range(at);
  if ((from < to) && (value_->type != type))
    throw AccessError("the array is of type " +
                      std::string(type_name(value_->type)) + ", not " +
                      std::string(type_name(type)));
  if (!value_->find_extents(at, extents))
    throw AccessError("the array is ragged, not rectangular");
  return {from, to};
}

std::span<const std::int64_t>
ValueRef::flatten_ints(std::span<std::size_t> extents) const {
  const auto [from, to] = flatten(ValueType::Int, extents);
  // An empty part of an array of floats indexes no integer
  if (from == to)
    return {};
  return std::span<const std::int64_t>(value_->ints).subspan(from, to - from);
}

std::span<const double>
ValueRef::flatten_floats(std::span<std::size_t> extents) const {
  const auto [from, to] = flatten(ValueType::Float, extents);
  // An empty part of an array of integers indexes no float
  if (from == to)
    return {};
  return std::span<const double>(value_->floats).subspan(from, to - from);
}

namespace {

/// The entries of Data without entries
const detail::DataImpl no_entries;

} // namespace

// Shares no ownership, as no_entries is never destroyed early
Data::Data() : impl_(std::shared_ptr<const detail::DataImpl>(), &no_entries) {}

Data::Data(std::shared_ptr<const detail::DataImpl> impl)
    : impl_(std::move(impl)) {}

std::size_t Data::size() const { return impl_->entries.size(); }

std::string_view Data::name(std::size_t i) const {
  if (i >= size())
    throw AccessError("entry index " + std::to_string(i) + " is out of range");
  return impl_->entries[i].name;
}

ValueRef Data::value(std::size_t i) const {
  if (i >= size())
    throw AccessError("entry index " + std::to_string(i) + " is out of range");
  return {impl_->entries[i].value, 0, 0};
}

std::optional<ValueRef> Data::find(std::string_view name) const {
  const detail::Value *v = impl_->find(name);
  if (v == nullptr)
    return std::nullopt;
  return ValueRef(*v, 0, 0);
}

ValueRef Data::at(std::string_view name,
                  std::span<const std::size_t> path) const {
  const std::optional<ValueRef> v = find(name);
  if (!v)
    throw AccessError("no value named '" +
                      std::string(detail::shown_text(name)) + "'");
  return v->at(path);
}

std::size_t Data::size(std::string_view name,
                       std::span<const std::size_t> path) const {
  return at(name, path).size();
}

std::int64_t Data::integer(std::string_view name,
                           std::span<const std::size_t> path) const {
  return at(name, path).integer();
}

double Data::number(std::string_view name,
                    std::span<const std::size_t> path) const {
  return at(name, path).number();
}

std::string_view Data::text(std::string_view name,
                            std::span<const std::size_t> path) const {
  return at(name, path).text();
}

std::span<const std::int64_t>
Data::ints(std::string_view name, std::span<const std::size_t> path) const {
  return at(name, path).ints();
}

std::span<const double> Data::floats(std::string_view name,
                                     std::span<const std::size_t> path) const {
  return at(name, path).floats();
}

/*
 * Parameters
 */

Params::Params() : Params(*std::pmr::get_default_resource()) {}

Params::Params(std::pmr::memory_resource &memory) : memory_(&memory) {}

Params::Params(
    std::initializer_list<std::pair<std::string_view, std::string_view>> pairs)
    : Params(pairs, *std::pmr::get_default_resource()) {}

Params::Params(
    std::initializer_list<std::pair<std::string_view, std::string_view>> pairs,
    std::pmr::memory_resource &memory)
    : Params(memory) {
  for (const auto &[name, value] : pairs)
    set(name, value);
}

void Params::set(std::string_view name, std::string_view value) {
  const detail::MemoryScope scope(*memory_);
  // Copy both arguments before changing anything: they may point into
  // this Params, and an allocation failure must leave it unchanged.
  detail::String owned_name(name);
  detail::String owned_value(value);
  detail::ParamsImpl &values = own();
  for (std::size_t i = 0; i < values.names.size(); i++)
    if (values.names[i] == owned_name) {
      values.values[i].swap(owned_value);
      return;
    }
  values.names.reserve(values.names.size() + 1);
  values.values.reserve(values.values.size() + 1);
  // Neither push_back allocates after the reservations, and moving a
  // string with an equal allocator does not throw.
  values.names.push_back(std::move(owned_name));
  values.values.push_back(std::move(owned_value));
}

void Params::set_assignment(std::string_view assignment) {
  // The rule of the iris CLI's --param: split at the first '='
  const std::size_t equals = assignment.find('=');
  const auto reject = [&](std::string_view problem) {
    throw std::invalid_argument("parameter assignment '" +
                                std::string(assignment) + "' " +
                                std::string(problem) + "; expected NAME=VALUE");
  };
  if (equals == std::string_view::npos)
    reject("has no '='");
  if (equals == 0)
    reject("has an empty name");
  set(assignment.substr(0, equals), assignment.substr(equals + 1));
}

void Params::set_float(std::string_view name, double value) {
  if (std::isfinite(value)) {
    detail::FloatBuffer buffer{};
    set(name, detail::write_float(value, buffer));
    return;
  }
  // The texts that section 9.2's float conversion rejects, as in Rust
  set(name, std::isnan(value) ? "NaN" : (value > 0 ? "inf" : "-inf"));
}

namespace {

/// The values of Params without values. It is built before every scope, as
/// the first read would otherwise bind it to a resource that it outlives:
/// an empty container of a debug MSVC build holds an allocation.
const detail::ParamsImpl no_params;

} // namespace

detail::ParamsImpl &Params::own() {
  if (!impl_)
    impl_ = detail::make_shared<detail::ParamsImpl>();
  else if (impl_.use_count() > 1)
    impl_ = detail::make_shared<detail::ParamsImpl>(*impl_);
  return *impl_;
}

const detail::ParamsImpl &Params::values() const {
  return impl_ ? *impl_ : no_params;
}

void Params::select_instance(std::size_t number,
                             std::source_location call_site) {
  constexpr auto largest = std::numeric_limits<std::int64_t>::max();
  if (number == 0)
    throw AccessError("instance numbers start at 1", call_site);
  if (!std::in_range<std::int64_t>(number))
    throw AccessError("instance number " + std::to_string(number) +
                          " is above " + std::to_string(largest) +
                          ", the largest",
                      call_site);
  std::array<char, std::numeric_limits<std::size_t>::digits10 + 1> text{};
  const char *end =
      std::to_chars(text.data(), text.data() + text.size(), number).ptr;
  set("instance", std::string_view(text.data(), end));
}

void Params::select_instance_named(std::string_view name,
                                   std::source_location call_site) {
  // The rule of Specification section 9.4, which the reader applies
  if (const std::optional<std::int64_t> number = detail::parse_int(name))
    throw AccessError("instance name '" + std::string(name) +
                          "' reads as the number " + std::to_string(*number) +
                          "; select an instance with an integer name by its "
                          "number",
                      call_site);
  set("instance", name);
}

std::size_t Params::size() const { return values().names.size(); }

std::string_view Params::name(std::size_t i) const {
  if (i >= size())
    throw AccessError("parameter index " + std::to_string(i) +
                      " is out of range");
  return values().names[i];
}

std::optional<std::string_view> Params::get(std::string_view name) const {
  return values().get(name);
}

} // namespace iris
