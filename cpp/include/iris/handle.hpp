#pragma once

/**
 * @file
 * Typed handles to the fields of a result, and the views they read
 *
 * An iris::Field names a field of the result by its path from the root
 * record and fixes the host type that iris::Data::get() returns for it: its
 * value type `V`, its depth `D`, the number of arrays the path crosses, and
 * its presence `P`. A spec builder returns handles for the statements it
 * records (`<iris/build.hpp>`); a generated view writes them out:
 *
 *     inline constexpr iris::Field<std::int64_t, 2> jobs_steps_machine{
 *         "jobs.steps.machine"};
 *
 * Every get checks the handle against the schema of the data first, with the
 * rule of the other implementations: the path must lead to fields of value
 * type `V` below exactly `D` arrays, through records, arrays, optional values
 * and the arms of variants, and a Required handle must lead to a value on
 * every read. A handle that does not fit throws iris::AccessError.
 *
 * The value types and their views:
 *
 * | `V`                           | view of one value      |
 * |-------------------------------|------------------------|
 * | `std::int64_t` (int, decimal) | `std::int64_t`         |
 * | `iris::BigInt`                | `std::string_view`     |
 * | `double`                      | `double`               |
 * | `bool`                        | `bool`                 |
 * | `std::string`                 | `std::string_view`     |
 * | `iris::Record`                | `iris::Value`          |
 * | `iris::Matrix<std::int64_t>`  | `iris::IntMatrix`      |
 * | `iris::Matrix<double>`        | `iris::FloatMatrix`    |
 * | `iris::Matrix<iris::BigInt>`  | `iris::BigIntMatrix`   |
 * | `iris::Dynamic`               | `iris::Value`          |
 *
 * Depth 0 gives the view of one value, depth 1 an iris::Column of them,
 * deeper handles iris::Rows of rows, and iris::dynamic_depth iris::Values,
 * one level at a time. A Maybe handle wraps every position that can be
 * absent, the whole value included, in `std::optional`. Below an arm of a
 * variant, also inside the arm's arrays, a field that the selected arm
 * lacks is absent at each position. Views borrow the data and the
 * handle's path, so neither may end before them.
 */

#include <iris/data.hpp>
#include <iris/export.hpp>

#include <cstddef>
#include <cstdint>
#include <expected>
#include <limits>
#include <optional>
#include <source_location>
#include <span>
#include <string>
#include <string_view>

namespace iris {

/// The value type of a bigint field, whose view is its canonical digits
struct BigInt {};

/// The value type of a record or a variant, whose view is an iris::Value
struct Record {};

/// A value type left to the data, whose view is an iris::Value
struct Dynamic {};

/// The value type of a matrix of `Cell`: `std::int64_t`, `double` or BigInt
template <class Cell> struct Matrix {};

/// Whether a handle's positions can be absent
enum class Presence {
  Required, ///< Every read has a value at each position
  Maybe,    ///< A position can be absent, so its view is `std::optional`
};

/// The depth of a handle whose number of arrays is left to the data
inline constexpr std::size_t dynamic_depth =
    std::numeric_limits<std::size_t>::max();

namespace detail {

struct HandleAccess;

/// The value types a handle can have, as the schema check knows them
enum class Leaf {
  Int,
  BigInt,
  Float,
  Bool,
  String,
  Record,
  Dynamic,
  IntMatrix,
  FloatMatrix,
  BigIntMatrix,
};

/// The leaf of value type `V` and the view of one value of it
template <class V> struct LeafOf;

template <> struct LeafOf<std::int64_t> {
  static constexpr Leaf leaf = Leaf::Int;
  using View = std::int64_t;
  static View view(const Value &value) { return value.integer(); }
};

template <> struct LeafOf<BigInt> {
  static constexpr Leaf leaf = Leaf::BigInt;
  using View = std::string_view;
  static View view(const Value &value) { return value.bigint(); }
};

template <> struct LeafOf<double> {
  static constexpr Leaf leaf = Leaf::Float;
  using View = double;
  static View view(const Value &value) { return value.number(); }
};

template <> struct LeafOf<bool> {
  static constexpr Leaf leaf = Leaf::Bool;
  using View = bool;
  static View view(const Value &value) { return value.boolean(); }
};

template <> struct LeafOf<std::string> {
  static constexpr Leaf leaf = Leaf::String;
  using View = std::string_view;
  static View view(const Value &value) { return value.text(); }
};

template <> struct LeafOf<Record> {
  static constexpr Leaf leaf = Leaf::Record;
  using View = Value;
  static View view(const Value &value) { return value; }
};

template <> struct LeafOf<Dynamic> {
  static constexpr Leaf leaf = Leaf::Dynamic;
  using View = Value;
  static View view(const Value &value) { return value; }
};

template <> struct LeafOf<Matrix<std::int64_t>> {
  static constexpr Leaf leaf = Leaf::IntMatrix;
  using View = IntMatrix;
  static View view(const Value &value) { return value.int_matrix(); }
};

template <> struct LeafOf<Matrix<double>> {
  static constexpr Leaf leaf = Leaf::FloatMatrix;
  using View = FloatMatrix;
  static View view(const Value &value) { return value.float_matrix(); }
};

template <> struct LeafOf<Matrix<BigInt>> {
  static constexpr Leaf leaf = Leaf::BigIntMatrix;
  using View = BigIntMatrix;
  static View view(const Value &value) { return value.bigint_matrix(); }
};

/// The value types of handles
template <class V>
concept HandleValue = requires { LeafOf<V>::leaf; };

/// Why a handle does not fit the schema of its data
enum class Misfit {
  None,           ///< It fits
  Absent,         ///< A Required handle of a field that can be absent
  Depth,          ///< The path crosses another number of arrays
  ValueType,      ///< The field has another value type
  UnknownEntry,   ///< A record on the path has no field of the name
  ExpectedRecord, ///< The path goes on below a value that is no record
};

/// Return why the handle of `path` with `leaf`, `depth` and `required` does
/// not fit `schema`, or Misfit::None. `own` has the tags of the choice arms
/// that define the field, outermost first, when the handle comes from a
/// statement in them: its value type and depth are then those of its own arm,
/// whatever other arms give the field.
[[nodiscard]] IRIS_API Misfit fit(const Schema &schema, std::string_view path,
                                  Leaf leaf, std::size_t depth, bool required,
                                  std::span<const std::string_view> own = {});

/// Throw AccessError, made at `call_site`, unless the handle fits `schema`
IRIS_API void check_handle(const Schema &schema, std::string_view path,
                           Leaf leaf, std::size_t depth, bool required,
                           std::source_location call_site);

/// Where a path leads from one value: to nothing, to the next array to cross
/// with the rest of the path below its elements, or to its value
struct Step {
  enum class Kind { Absent, Array, Value };
  Kind kind = Kind::Absent;
  iris::Value value{};
  std::string_view rest{};
  /// Whether the path has passed through an arm of a variant, below which a
  /// field that the records lack is absent
  bool in_arm = false;
};

/// Follow the dotted `path` from `value` up to the next array, through
/// records, selected arms and optional values; `in_arm` says whether the
/// path has already passed through an arm
[[nodiscard]] IRIS_API Step walk(const Value &value, std::string_view path,
                                 bool in_arm = false);

/// The ints of the array `array` as one span, when its elements are ints
/// that are all present
[[nodiscard]] IRIS_API std::optional<std::span<const std::int64_t>>
contiguous_ints(const Value &array);

/// The floats of the array `array` as one span, as contiguous_ints
[[nodiscard]] IRIS_API std::optional<std::span<const double>>
contiguous_floats(const Value &array);

/// Throw the AccessError of a view that the checked schema rules out
[[noreturn]] IRIS_API void unexpected_step(std::string_view what);

/// The view of `T` with presence `P`
template <Presence P, class T>
using Wrap = std::conditional_t<P == Presence::Maybe, std::optional<T>, T>;

template <class V, std::size_t D, Presence P> struct ViewOf;

/// Return the view at `step` of a handle of `V`, `D` and `P`
template <class V, std::size_t D, Presence P>
ViewOf<V, D, P>::Type view_at(const Step &step);

} // namespace detail

template <class V, Presence P> class Column;
template <class V, std::size_t D, Presence P> class Rows;
template <class V> class Values;

namespace detail {

template <class V, std::size_t D, Presence P> struct ViewOf {
  using Type = Wrap<P, Rows<V, D, P>>;
};
template <class V, Presence P> struct ViewOf<V, 0, P> {
  using Type = Wrap<P, typename LeafOf<V>::View>;
};
template <class V, Presence P> struct ViewOf<V, 1, P> {
  using Type = Wrap<P, Column<V, P>>;
};
template <class V, Presence P> struct ViewOf<V, dynamic_depth, P> {
  using Type = Values<V>;
};

} // namespace detail

/**
 * One array of a handle's values, of value type `V`
 *
 * Element `i` is the value of the handle below element `i` of the array.
 * With Presence::Maybe each element is a `std::optional`.
 */
template <class V, Presence P> class Column {
public:
  /// The view of each element: a value, or a `std::optional` of one when the
  /// handle is Presence::Maybe
  using Element = detail::Wrap<P, typename detail::LeafOf<V>::View>;
  /// An iterator over the elements
  using iterator = // NOLINT(readability-identifier-naming)
      detail::IndexIterator<Column>;

  Column() = default;

  /// The number of elements
  [[nodiscard]] std::size_t size() const { return array_.size(); }
  /// Whether there are no elements
  [[nodiscard]] bool empty() const { return size() == 0; }

  /// The value of element `i`; throws AccessError when `i` is out of range
  [[nodiscard]] Element operator[](std::size_t i) const {
    return detail::view_at<V, 0, P>(detail::walk(array_[i], rest_, in_arm_));
  }

  /// The values as one span, when the array holds present ints or floats
  /// directly
  [[nodiscard]] auto span() const
    requires(std::same_as<V, std::int64_t> || std::same_as<V, double>)
  {
    if (!rest_.empty() || (P == Presence::Maybe))
      return std::optional<std::span<const V>>();
    if constexpr (std::same_as<V, std::int64_t>)
      return detail::contiguous_ints(array_);
    else
      return detail::contiguous_floats(array_);
  }

  /// The first element
  [[nodiscard]] iterator begin() const { return {*this, 0}; }
  /// Past the last element
  [[nodiscard]] iterator end() const { return {*this, size()}; }

private:
  friend struct detail::HandleAccess;

  Column(Value array, std::string_view rest, bool in_arm)
      : array_(array), rest_(rest), in_arm_(in_arm) {}

  Value array_;
  std::string_view rest_;
  bool in_arm_ = false;
};

/**
 * An array of rows of a handle's values, each of depth `D - 1`
 *
 * With Presence::Maybe each row is a `std::optional`.
 */
template <class V, std::size_t D, Presence P> class Rows {
public:
  /// The view of each row
  using Row = detail::ViewOf<V, D - 1, P>::Type;
  /// An iterator over the rows
  using iterator = // NOLINT(readability-identifier-naming)
      detail::IndexIterator<Rows>;

  Rows() = default;

  /// The number of rows
  [[nodiscard]] std::size_t size() const { return array_.size(); }
  /// Whether there are no rows
  [[nodiscard]] bool empty() const { return size() == 0; }

  /// Row `i`; throws AccessError when `i` is out of range
  [[nodiscard]] Row operator[](std::size_t i) const {
    return detail::view_at<V, D - 1, P>(
        detail::walk(array_[i], rest_, in_arm_));
  }

  /// The first row
  [[nodiscard]] iterator begin() const { return {*this, 0}; }
  /// Past the last row
  [[nodiscard]] iterator end() const { return {*this, size()}; }

private:
  friend struct detail::HandleAccess;

  Rows(Value array, std::string_view rest, bool in_arm)
      : array_(array), rest_(rest), in_arm_(in_arm) {}

  Value array_;
  std::string_view rest_;
  bool in_arm_ = false;
};

/// The positions of a handle whose depth is left to the data, one level at
/// a time
template <class V> class Values {
public:
  Values() = default;

  /// Whether nothing is at this position
  [[nodiscard]] bool absent() const {
    return step_.kind == detail::Step::Kind::Absent;
  }

  /// The number of elements, when this position is an array
  [[nodiscard]] std::optional<std::size_t> size() const {
    if (step_.kind != detail::Step::Kind::Array)
      return std::nullopt;
    return step_.value.size();
  }

  /// Element `i` of this array, followed along the handle's path, when
  /// this position is an array with that element
  [[nodiscard]] std::optional<Values> operator[](std::size_t i) const {
    if ((step_.kind != detail::Step::Kind::Array) || (i >= step_.value.size()))
      return std::nullopt;
    return Values(detail::walk(step_.value[i], step_.rest, step_.in_arm));
  }

  /// The value at this position, when it is one
  [[nodiscard]] std::optional<typename detail::LeafOf<V>::View> value() const {
    if (step_.kind != detail::Step::Kind::Value)
      return std::nullopt;
    return detail::LeafOf<V>::view(step_.value);
  }

private:
  friend struct detail::HandleAccess;

  explicit Values(detail::Step step) : step_(step) {}

  detail::Step step_;
};

namespace detail {

/// Make the views and builder handles, whose constructors are private
struct HandleAccess {
  template <class V, Presence P> static Column<V, P> column(const Step &step) {
    return {step.value, step.rest, step.in_arm};
  }
  template <class V, std::size_t D, Presence P>
  static Rows<V, D, P> rows(const Step &step) {
    return {step.value, step.rest, step.in_arm};
  }
  template <class V> static Values<V> values(const Step &step) {
    return Values<V>(step);
  }
  template <class H>
  static H make(std::string_view path, std::uint32_t owner,
                std::uint32_t definition) {
    return H(path, owner, definition);
  }
  template <class H> static std::uint32_t owner(const H &handle) {
    return handle.owner_;
  }
  template <class H> static std::uint32_t definition(const H &handle) {
    return handle.definition_;
  }
};

template <class V, std::size_t D, Presence P>
ViewOf<V, D, P>::Type view_at(const Step &step) {
  if constexpr (D == dynamic_depth) {
    return HandleAccess::values<V>(step);
  } else {
    using Type = ViewOf<V, D, P>::Type;
    if (step.kind == Step::Kind::Absent) {
      if constexpr (P == Presence::Maybe)
        return Type();
      else
        unexpected_step("the value is absent");
    }
    if constexpr (D == 0) {
      if (step.kind != Step::Kind::Value)
        unexpected_step("the value is an array, not a scalar");
      return LeafOf<V>::view(step.value);
    } else {
      if (step.kind != Step::Kind::Array)
        unexpected_step("the value is a scalar, not an array");
      if constexpr (D == 1)
        return HandleAccess::column<V, P>(step);
      else
        return HandleAccess::rows<V, D, P>(step);
    }
  }
}

} // namespace detail

/**
 * A field of the result, with the host type it is read as: value type `V`,
 * depth `D` (the arrays its path crosses) and presence `P`
 *
 * A handle is a literal type. A view writes it out from the field's dotted
 * path; a spec builder returns one for each field statement, which also
 * names the builder that made it. Either kind reads iris::Data through
 * iris::Data::get(), which checks it against the data's schema. Handles
 * copy freely and own nothing: the path of a builder's handle lives as long
 * as the program.
 */
template <class V, std::size_t D = 0, Presence P = Presence::Required>
  requires detail::HandleValue<V>
class Field {
public:
  /// The value type of the handle
  using ValueType = V;
  /// The number of arrays the handle's path crosses
  static constexpr std::size_t depth = D;
  /// Whether the handle's field can be absent
  static constexpr Presence presence = P;
  /// What iris::Data::get() returns for the handle
  using View = detail::ViewOf<V, D, P>::Type;

  /// The field at the dotted path `path`, such as `"jobs.steps.machine"`
  constexpr explicit Field(std::string_view path) : path_(path) {}

  /// The dotted path from the root record to the field
  [[nodiscard]] constexpr std::string_view path() const { return path_; }

  /// The name of the field: the last name of its path
  [[nodiscard]] constexpr std::string_view name() const {
    const std::size_t dot = path_.rfind('.');
    return (dot == std::string_view::npos) ? path_ : path_.substr(dot + 1);
  }

  /// The same field as possibly absent
  [[nodiscard]] constexpr Field<V, D, Presence::Maybe> maybe() const {
    return {path_, owner_, definition_};
  }

  /// The same field, with its value type left to the data; it reads a field
  /// whose choice arms give it different value types
  [[nodiscard]] constexpr Field<Dynamic, D, P> dynamic() const {
    return {path_, owner_, definition_};
  }

  /// The same field, with its depth left to the data; it reads a field whose
  /// choice arms give it different depths
  [[nodiscard]] constexpr Field<V, dynamic_depth, P> any_depth() const {
    return {path_, owner_, definition_};
  }

  /// The view of this field in `data`; throws AccessError, made at
  /// `call_site`, when the handle does not fit the data's schema
  [[nodiscard]] View
  view(const Data &data,
       std::source_location call_site = std::source_location::current()) const {
    detail::check_handle(data.schema(), path_, detail::LeafOf<V>::leaf, D,
                         P == Presence::Required, call_site);
    return detail::view_at<V, D, P>(detail::walk(data.root(), path_));
  }

private:
  friend struct detail::HandleAccess;
  template <class W, std::size_t E, Presence Q>
    requires detail::HandleValue<W>
  friend class Field;

  constexpr Field(std::string_view path, std::uint32_t owner,
                  std::uint32_t definition)
      : path_(path), owner_(owner), definition_(definition) {}

  std::string_view path_;
  /// The builder that made the handle, or 0 for a written-out one
  std::uint32_t owner_ = 0;
  std::uint32_t definition_ = 0;
};

} // namespace iris
