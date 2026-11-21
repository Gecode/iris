#pragma once

#include <iris/export.hpp>

#include <array>
#include <compare>
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <initializer_list>
#include <iterator>
#include <limits>
#include <memory>
#include <memory_resource>
#include <optional>
#include <ranges>
#include <source_location>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

namespace iris {

namespace detail {
class Value;
struct DataImpl;
struct TypedAccess;
} // namespace detail

class Spec;

/// The type of the leaves of a value (Specification §3.1)
enum class ValueType {
  Int,    ///< A 64-bit signed integer
  Float,  ///< A double-precision float
  String, ///< A UTF-8 string
};

/// Return the spelling of `type` in canonical data: `int`, `float`, or
/// `string`
IRIS_API std::string_view type_name(ValueType type);

/**
 * Misuse of the data accessors: an unknown name, a value of another type or
 * depth, an index out of range, or a value that does not fit the type that
 * narrow() converts it to. It is not a language error.
 *
 * An error from narrow() names the host call that converted the value,
 * which `what()` shows after the message on a line `call site:
 * file:line:column`.
 */
class IRIS_EXCEPTION AccessError : public std::logic_error {
public:
  using std::logic_error::logic_error;
  /// An error with the message `message`, made by the host call
  /// `call_site`, which what() shows after the message
  IRIS_API AccessError(const std::string &message,
                       std::source_location call_site);

  /// Return the host call that made the misuse, for an error from narrow()
  [[nodiscard]] const std::optional<std::source_location> &call_site() const {
    return call_site_;
  }

private:
  std::optional<std::source_location> call_site_;
};

namespace detail {

/// The signed and unsigned integer types that std::in_range accepts: not
/// bool and not the character types
template <class T>
concept StandardInteger =
    std::integral<T> && !std::same_as<std::remove_cv_t<T>, bool> &&
    !std::same_as<std::remove_cv_t<T>, char> &&
    !std::same_as<std::remove_cv_t<T>, wchar_t> &&
    !std::same_as<std::remove_cv_t<T>, char8_t> &&
    !std::same_as<std::remove_cv_t<T>, char16_t> &&
    !std::same_as<std::remove_cv_t<T>, char32_t>;

/// Throw the AccessError that names the negative index `index`
[[noreturn]] IRIS_API void throw_negative_index(std::int64_t index);
/// Throw the AccessError that names `index`, which is not below `extent`
[[noreturn]] IRIS_API void throw_index_out_of_range(std::uint64_t index,
                                                    std::size_t extent);

} // namespace detail

/// The types of the indices of a FlatArray: the signed and unsigned integer
/// types of at most 64 bits, so that a negative index is named as negative
/// and an error names any index exactly. bool, the character types and
/// wider extensions such as `__int128` are not indices.
template <class I>
concept ArrayIndex =
    detail::StandardInteger<I> && sizeof(I) <= sizeof(std::int64_t);

/**
 * A borrowed view of a rectangular array of numbers of depth D: its leaves
 * as one contiguous sequence in row-major order, and its extents
 *
 * `a[i]` is element i of an array of depth 1, and row i of a deeper array:
 * the FlatArray of depth D - 1 over the same memory, so `m[i][j]` is element
 * (i, j) of a matrix. The array is a random-access range of what `a[i]`
 * returns, so a range-for walks a matrix row by row, and an array of depth 1
 * is a contiguous range of its elements.
 *
 * The elements are the very memory of the Data they come from, so the view,
 * its rows and its iterators stay valid while any copy of that Data exists,
 * whether or not the FlatArray itself does. Where `<mdspan>` exists,
 * `std::mdspan(m.elements().data(), m.extents())` views the same elements.
 *
 * @tparam T the type of the elements: `std::int64_t` or `double`
 * @tparam D the number of array levels, at least 1
 */
template <class T, std::size_t D> class FlatArray {
  static_assert(std::same_as<T, std::int64_t> || std::same_as<T, double>,
                "the elements of a flat array are std::int64_t or double");
  static_assert(D >= 1, "a flat array has at least one level");

  class RowIterator;

public:
  /// What `a[i]` returns and the range yields: an element at depth 1, and
  /// otherwise a row, the FlatArray of depth D - 1
  using Item = std::conditional_t<D == 1, T, FlatArray<T, D - 1>>;
  /// An iterator over the items: a contiguous iterator of the elements at
  /// depth 1, and otherwise a random-access iterator of the rows
  using Iterator =
      std::conditional_t<D == 1, typename std::span<const T>::iterator,
                         RowIterator>;

  /// An empty array: no elements, and every extent 0
  FlatArray() = default;

  /// Return the leaves, row by row
  [[nodiscard]] std::span<const T> elements() const { return elements_; }
  /// Return the number of elements of each level, the outermost first. A
  /// level below a level of extent 0 has extent 0, as an empty array keeps
  /// no lengths below it.
  [[nodiscard]] const std::array<std::size_t, D> &extents() const {
    return extents_;
  }
  /// Return the number of items, the outermost extent
  [[nodiscard]] std::size_t size() const { return extents_[0]; }

  /// Return item `i`: the element at depth 1, and otherwise row `i`, which
  /// borrows the same memory, in constant time. Throws AccessError if `i`
  /// is negative or not below size().
  template <ArrayIndex I> [[nodiscard]] Item operator[](I i) const {
    const std::size_t index = checked_index(i, extents_[0]);
    if constexpr (D == 1)
      return elements_[index];
    else
      return row(index);
  }
  /// Return the element at `index`, one index per level from the outermost.
  /// Throws AccessError if an index is negative or out of range.
  template <ArrayIndex... I>
    requires(sizeof...(I) == D)
  [[nodiscard]] T at(I... index) const {
    std::size_t offset = 0;
    std::size_t level = 0;
    ((offset =
          (offset * extents_[level]) + checked_index(index, extents_[level]),
      level++),
     ...);
    return elements_[offset];
  }

  /// Return an iterator at the first item
  [[nodiscard]] Iterator begin() const {
    if constexpr (D == 1)
      return elements_.begin();
    else
      return RowIterator(*this, 0);
  }
  /// Return an iterator after the last item
  [[nodiscard]] Iterator end() const {
    if constexpr (D == 1)
      return elements_.end();
    else
      return RowIterator(*this, static_cast<std::ptrdiff_t>(extents_[0]));
  }

private:
  friend class ValueRef;
  template <class, std::size_t> friend class FlatArray;
  FlatArray(std::span<const T> elements,
            const std::array<std::size_t, D> &extents)
      : elements_(elements), extents_(extents) {}

  /// Return `i` as an index below `extent`, or throw AccessError
  template <ArrayIndex I>
  static std::size_t checked_index(I i, std::size_t extent) {
    if constexpr (std::is_signed_v<I>)
      if (i < 0)
        detail::throw_negative_index(i);
    if (!std::cmp_less(i, extent))
      detail::throw_index_out_of_range(static_cast<std::uint64_t>(i), extent);
    return static_cast<std::size_t>(i);
  }

  /// Return row `i`, which must be below size()
  [[nodiscard]] FlatArray<T, D - 1> row(std::size_t i) const
    requires(D > 1)
  {
    std::array<std::size_t, D - 1> inner{};
    std::size_t stride = 1;
    for (std::size_t k = 1; k < D; k++) {
      inner[k - 1] = extents_[k];
      stride *= extents_[k];
    }
    return {elements_.subspan(i * stride, stride), inner};
  }

  std::span<const T> elements_;
  std::array<std::size_t, D> extents_{};
};

/**
 * A random-access iterator over the rows of a FlatArray of depth D > 1
 *
 * It holds a copy of the view, so it stays valid while the Data does, and
 * dereferencing it returns a row by value. Dereferencing an iterator outside
 * the rows is undefined, as for any iterator.
 */
template <class T, std::size_t D> class FlatArray<T, D>::RowIterator {
public:
  // NOLINTBEGIN(readability-identifier-naming)
  /// The iterator's concept: a random-access iterator
  using iterator_concept = std::random_access_iterator_tag;
  /// The iterator's category for algorithms before C++20: an input
  /// iterator, as dereferencing returns a value
  using iterator_category = std::input_iterator_tag;
  /// The type of the rows
  using value_type = Item;
  /// The type of the distance between two iterators
  using difference_type = std::ptrdiff_t;
  // NOLINTEND(readability-identifier-naming)

  RowIterator() = default;

  /// Return the current row
  value_type operator*() const { return rows_.row(position()); }
  /// Return the row `n` rows after the current one
  value_type operator[](difference_type n) const { return *(*this + n); }

  /// Move to the next row
  RowIterator &operator++() {
    ++index_;
    return *this;
  }
  /// Move to the next row
  RowIterator operator++(int) {
    RowIterator before = *this;
    ++index_;
    return before;
  }
  /// Move to the previous row
  RowIterator &operator--() {
    --index_;
    return *this;
  }
  /// Move to the previous row
  RowIterator operator--(int) {
    RowIterator before = *this;
    --index_;
    return before;
  }
  /// Move `n` rows forward
  RowIterator &operator+=(difference_type n) {
    index_ += n;
    return *this;
  }
  /// Move `n` rows back
  RowIterator &operator-=(difference_type n) {
    index_ -= n;
    return *this;
  }
  /// Return the iterator `n` rows after `it`
  friend RowIterator operator+(RowIterator it, difference_type n) {
    return it += n;
  }
  /// Return the iterator `n` rows after `it`
  friend RowIterator operator+(difference_type n, RowIterator it) {
    return it += n;
  }
  /// Return the iterator `n` rows before `it`
  friend RowIterator operator-(RowIterator it, difference_type n) {
    return it -= n;
  }
  /// Return the number of rows from `b` to `a`
  friend difference_type operator-(const RowIterator &a, const RowIterator &b) {
    return a.index_ - b.index_;
  }
  /// Whether both iterators are at the same row
  friend bool operator==(const RowIterator &a, const RowIterator &b) {
    return a.index_ == b.index_;
  }
  /// Order the iterators by their rows
  friend std::strong_ordering operator<=>(const RowIterator &a,
                                          const RowIterator &b) {
    return a.index_ <=> b.index_;
  }

private:
  friend class FlatArray<T, D>;
  RowIterator(const FlatArray &rows, difference_type index)
      : rows_(rows), index_(index) {}
  [[nodiscard]] std::size_t position() const {
    return static_cast<std::size_t>(index_);
  }

  FlatArray rows_;
  difference_type index_ = 0;
};

/**
 * The integer types that narrow() converts to: the signed and unsigned
 * integer types that std::in_range accepts, at most 64 bits wide
 *
 * bool and the character types are not numbers, and a floating-point type
 * would round instead of failing, so the compiler rejects them. A wider
 * extension type such as __int128 holds every value already, and its
 * limits do not fit the error's description of the target range.
 */
template <class T>
concept NarrowTarget =
    detail::StandardInteger<T> && std::same_as<T, std::remove_cv_t<T>> &&
    sizeof(T) <= sizeof(std::int64_t);

/// An allocator of elements of type T, which narrow() copies an array into
template <class A, class T>
concept AllocatorOf = std::same_as<typename A::value_type, T>;

namespace detail {

/// A value that does not fit the target type of narrow()
struct Misfit {
  /// The value
  std::int64_t value;
  /// The smallest value of the target type
  std::int64_t min;
  /// The largest value of the target type
  std::uint64_t max;
  /// The extents of the array the value is an element of, or none for a
  /// single value
  std::span<const std::size_t> extents;
  /// The position of the element among the leaves, in row-major order
  std::size_t offset;
  /// The host call that narrowed the value
  std::source_location call_site;
};

/// Throw the AccessError that names `misfit`
[[noreturn]] IRIS_API void throw_misfit(const Misfit &misfit);

/// Return `values`, elements of an array with extents `extents`, narrowed
/// to T in a vector from `allocator`, or throw AccessError for the first
/// value that does not fit
template <class T, class Allocator>
std::vector<T, Allocator> narrow_leaves(std::span<const std::int64_t> values,
                                        std::span<const std::size_t> extents,
                                        const Allocator &allocator,
                                        std::source_location call_site) {
  std::vector<T, Allocator> narrowed(allocator);
  narrowed.reserve(values.size());
  for (std::size_t i = 0; i < values.size(); i++) {
    if (!std::in_range<T>(values[i]))
      throw_misfit({.value = values[i],
                    .min = std::numeric_limits<T>::min(),
                    .max = std::numeric_limits<T>::max(),
                    .extents = extents,
                    .offset = i,
                    .call_site = call_site});
    narrowed.push_back(static_cast<T>(values[i]));
  }
  return narrowed;
}

} // namespace detail

/**
 * Return the integer `value` as a T, or throw AccessError if it does not
 * fit
 *
 * The error names the value, the range of T, and `call_site`: the caller,
 * unless given. The conversion allocates nothing. It takes only
 * `std::int64_t`, the integers the data holds, so a float is not truncated
 * before the check.
 *
 * ```cpp
 * int n = iris::narrow<int>(data.get(n_handle));
 * ```
 */
template <NarrowTarget T>
[[nodiscard]] T
narrow(std::same_as<std::int64_t> auto value,
       std::source_location call_site = std::source_location::current()) {
  if (!std::in_range<T>(value))
    detail::throw_misfit({.value = value,
                          .min = std::numeric_limits<T>::min(),
                          .max = std::numeric_limits<T>::max(),
                          .extents = {},
                          .offset = 0,
                          .call_site = call_site});
  return static_cast<T>(value);
}

/**
 * Return a copy of the integers `values` as Ts, or throw AccessError for
 * the first that does not fit
 *
 * A span borrows the data and a T is narrower than its elements, so the
 * conversion cannot be a view: it copies into a vector, allocated once
 * with room for exactly `values.size()` elements, and not at all for no
 * values. The memory comes from `allocator`, which by default is
 * std::allocator and the global heap; pass a
 * `std::pmr::polymorphic_allocator<T>` to copy into a memory resource. On
 * an error the copy is freed. The error names the value, its index counted
 * from 0, the range of T, and `call_site`: the caller, unless given.
 */
template <NarrowTarget T, AllocatorOf<T> Allocator = std::allocator<T>>
[[nodiscard]] std::vector<T, Allocator>
narrow(std::span<const std::int64_t> values,
       const Allocator &allocator = Allocator(),
       std::source_location call_site = std::source_location::current()) {
  const std::array<std::size_t, 1> extents{values.size()};
  return detail::narrow_leaves<T>(values, extents, allocator, call_site);
}

/**
 * Return a copy of the elements of the flat array `values`, row by row, as
 * Ts, or throw AccessError for the first that does not fit
 *
 * It copies and allocates as narrow() of a span does. The result holds only
 * the elements, in row-major order, without extents: a caller that needs
 * the shape keeps `values.extents()`. The error names the value, its indices,
 * one per level from the outermost, the range of T, and `call_site`.
 */
template <NarrowTarget T, std::size_t D,
          AllocatorOf<T> Allocator = std::allocator<T>>
[[nodiscard]] std::vector<T, Allocator>
narrow(const FlatArray<std::int64_t, D> &values,
       const Allocator &allocator = Allocator(),
       std::source_location call_site = std::source_location::current()) {
  return detail::narrow_leaves<T>(values.elements(), values.extents(),
                                  allocator, call_site);
}

/**
 * A borrowed view of a value read, or of the part of it that a path selects
 *
 * A view of depth 0 is a single value, and a view of depth d > 0 is an array
 * whose elements are views of depth d - 1. The view stays valid while any
 * copy of the Data it comes from exists. Misuse throws AccessError.
 */
class ValueRef {
public:
  /// Return the type of the leaves
  [[nodiscard]] IRIS_API ValueType type() const;
  /// Return the number of array levels, 0 for a single value
  [[nodiscard]] IRIS_API std::size_t depth() const;
  /// Return the number of elements of this array
  [[nodiscard]] IRIS_API std::size_t size() const;
  /// Return element `i` of this array, counted from 0
  [[nodiscard]] IRIS_API ValueRef operator[](std::size_t i) const;
  /// Return the part that `path` selects, one index per level
  [[nodiscard]] IRIS_API ValueRef at(std::span<const std::size_t> path) const;
  /// Return the part that the braced `path` selects, as in `at({1, 0})`
  [[nodiscard]] ValueRef at(std::initializer_list<std::size_t> path) const {
    return at(std::span<const std::size_t>(path.begin(), path.size()));
  }

  /// Return this single integer
  [[nodiscard]] IRIS_API std::int64_t integer() const;
  /// Return this single number, converting an integer to a float
  [[nodiscard]] IRIS_API double number() const;
  /// Return this single string
  [[nodiscard]] IRIS_API std::string_view text() const;
  /// Return the integers of this one-dimensional array of integers
  [[nodiscard]] IRIS_API std::span<const std::int64_t> ints() const;
  /// Return the floats of this one-dimensional array of floats
  [[nodiscard]] IRIS_API std::span<const double> floats() const;
  /**
   * Return this rectangular array of integers of depth D as one contiguous
   * sequence with its extents, without copying or allocating
   *
   * Throws AccessError if the array has another depth, if it is ragged, or
   * if its leaves are not integers. An array without leaves has none of
   * the wrong type, so it flattens whatever its type. The check visits
   * every list of the array once, but no leaf.
   */
  template <std::size_t D>
  [[nodiscard]] FlatArray<std::int64_t, D> flat_ints() const {
    std::array<std::size_t, D> extents{};
    const std::span<const std::int64_t> leaves = flatten_ints(extents);
    return {leaves, extents};
  }
  /// Return this rectangular array of floats of depth D as one contiguous
  /// sequence with its extents, as flat_ints() does for integers
  template <std::size_t D>
  [[nodiscard]] FlatArray<double, D> flat_floats() const {
    std::array<std::size_t, D> extents{};
    const std::span<const double> leaves = flatten_floats(extents);
    return {leaves, extents};
  }

private:
  friend class Data;
  friend struct detail::TypedAccess;
  /// View list or leaf `pos` at level `level` of `value` (see
  /// detail::Value::locate)
  ValueRef(const detail::Value &value, std::size_t level, std::size_t pos)
      : value_(&value), level_(level), pos_(pos) {}
  /// Throw AccessError unless this is an array
  void require_array() const;
  /// Throw AccessError unless this is a single value of type `type`
  void require_single(ValueType type) const;
  /// Throw AccessError unless this is a one-dimensional array of `type`
  void require_row(ValueType type) const;
  /// Write the extents of this rectangular array of integers of depth
  /// `extents.size()` to `extents` and return its leaves, or throw
  /// AccessError (see flat_ints)
  [[nodiscard]] IRIS_API std::span<const std::int64_t>
  flatten_ints(std::span<std::size_t> extents) const;
  /// The same as flatten_ints for floats
  [[nodiscard]] IRIS_API std::span<const double>
  flatten_floats(std::span<std::size_t> extents) const;
  /// Throw AccessError unless this is a rectangular array of depth
  /// `extents.size()` whose leaves, if any, have type `type`, write its
  /// extents and return the range of its leaves
  [[nodiscard]] std::pair<std::size_t, std::size_t>
  flatten(ValueType type, std::span<std::size_t> extents) const;

  const detail::Value *value_;
  std::size_t level_;
  std::size_t pos_;
};

/**
 * The entries a read produces, in definition order (Specification §3.1)
 *
 * Copies share the entries, which never change, so they are cheap. The
 * entries use the memory of the spec that read them (see Spec). The
 * accessors that take a name and a path return the part of the named entry
 * that the path selects; misuse throws AccessError.
 */
class Data {
public:
  /// Data without entries, which allocates nothing
  IRIS_API Data();

  /// Return the number of entries
  [[nodiscard]] IRIS_API std::size_t size() const;
  /// Return the name of entry `i`
  [[nodiscard]] IRIS_API std::string_view name(std::size_t i) const;
  /// Return the value of entry `i`
  [[nodiscard]] IRIS_API ValueRef value(std::size_t i) const;
  /// Return the value of the entry called `name`, or nothing if there is none
  [[nodiscard]] IRIS_API std::optional<ValueRef>
  find(std::string_view name) const;

  /// Return the entries as a MiniZinc data file (Specification appendix B):
  /// one assignment per entry, each ending with a newline, or nothing
  /// without entries. The text is allocated from the memory resource of the
  /// spec that read the data. Read data has only Iris names, which appendix
  /// B.2 spells. The renderer quotes any other name that MiniZinc can quote
  /// (nonempty, without an apostrophe, line feed, carriage return, or NUL)
  /// and throws std::invalid_argument for the rest.
  [[nodiscard]] IRIS_API std::pmr::string dzn() const;

  /// Return the part of entry `name` that `path` selects
  [[nodiscard]] IRIS_API ValueRef
  at(std::string_view name, std::span<const std::size_t> path = {}) const;
  /// Return the number of elements of the array that `path` selects
  [[nodiscard]] IRIS_API std::size_t
  size(std::string_view name, std::span<const std::size_t> path = {}) const;
  /// Return the single integer that `path` selects
  [[nodiscard]] IRIS_API std::int64_t
  integer(std::string_view name, std::span<const std::size_t> path = {}) const;
  /// Return the single number that `path` selects, converting an integer to a
  /// float
  [[nodiscard]] IRIS_API double
  number(std::string_view name, std::span<const std::size_t> path = {}) const;
  /// Return the single string that `path` selects
  [[nodiscard]] IRIS_API std::string_view
  text(std::string_view name, std::span<const std::size_t> path = {}) const;
  /// Return the integers of the one-dimensional array that `path` selects
  [[nodiscard]] IRIS_API std::span<const std::int64_t>
  ints(std::string_view name, std::span<const std::size_t> path = {}) const;
  /// Return the floats of the one-dimensional array that `path` selects
  [[nodiscard]] IRIS_API std::span<const double>
  floats(std::string_view name, std::span<const std::size_t> path = {}) const;
  /// Return the rectangular array of integers of depth D that `path`
  /// selects as one contiguous sequence (see ValueRef::flat_ints)
  template <std::size_t D>
  [[nodiscard]] FlatArray<std::int64_t, D>
  flat_ints(std::string_view name,
            std::span<const std::size_t> path = {}) const {
    return at(name, path).flat_ints<D>();
  }
  /// Return the rectangular array of floats of depth D that `path` selects
  /// as one contiguous sequence (see ValueRef::flat_floats)
  template <std::size_t D>
  [[nodiscard]] FlatArray<double, D>
  flat_floats(std::string_view name,
              std::span<const std::size_t> path = {}) const {
    return at(name, path).flat_floats<D>();
  }

  /// Return the entry that `handle` names, typed by the handle: for an
  /// iris::Field, the iris::View of its value type, depth and presence.
  /// Throws AccessError if a required entry is missing, or if the entry has
  /// another type or depth than the handle promises.
  template <class Handle>
  [[nodiscard]] auto get(const Handle &handle) const
      -> decltype(handle.view(*this)) {
    return handle.view(*this);
  }

  /// The same as at() with a braced path, as in `data.at("clause", {3})`
  [[nodiscard]] ValueRef at(std::string_view name,
                            std::initializer_list<std::size_t> path) const {
    return at(name, span(path));
  }
  /// The same as size() with a braced path
  [[nodiscard]] std::size_t
  size(std::string_view name, std::initializer_list<std::size_t> path) const {
    return size(name, span(path));
  }
  /// The same as integer() with a braced path
  [[nodiscard]] std::int64_t
  integer(std::string_view name,
          std::initializer_list<std::size_t> path) const {
    return integer(name, span(path));
  }
  /// The same as number() with a braced path
  [[nodiscard]] double number(std::string_view name,
                              std::initializer_list<std::size_t> path) const {
    return number(name, span(path));
  }
  /// The same as text() with a braced path
  [[nodiscard]] std::string_view
  text(std::string_view name, std::initializer_list<std::size_t> path) const {
    return text(name, span(path));
  }
  /// The same as ints() with a braced path, as in `data.ints("clause", {3})`
  [[nodiscard]] std::span<const std::int64_t>
  ints(std::string_view name, std::initializer_list<std::size_t> path) const {
    return ints(name, span(path));
  }
  /// The same as floats() with a braced path
  [[nodiscard]] std::span<const double>
  floats(std::string_view name, std::initializer_list<std::size_t> path) const {
    return floats(name, span(path));
  }
  /// The same as flat_ints() with a braced path, as in
  /// `data.flat_ints<2>("block", {1})`
  template <std::size_t D>
  [[nodiscard]] FlatArray<std::int64_t, D>
  flat_ints(std::string_view name,
            std::initializer_list<std::size_t> path) const {
    return flat_ints<D>(name, span(path));
  }
  /// The same as flat_floats() with a braced path
  template <std::size_t D>
  [[nodiscard]] FlatArray<double, D>
  flat_floats(std::string_view name,
              std::initializer_list<std::size_t> path) const {
    return flat_floats<D>(name, span(path));
  }

private:
  friend class Spec;
  explicit Data(std::shared_ptr<const detail::DataImpl> impl);
  static std::span<const std::size_t>
  span(std::initializer_list<std::size_t> path) {
    return {path.begin(), path.size()};
  }

  std::shared_ptr<const detail::DataImpl> impl_;
};

} // namespace iris

// A FlatArray is a view: it copies in constant time and owns nothing, and
// its iterators reference the memory of its Data without it, so they stay
// valid after a temporary FlatArray is gone.
/// @cond
template <class T, std::size_t D>
inline constexpr bool
    std::ranges::enable_borrowed_range<iris::FlatArray<T, D>> = true;
template <class T, std::size_t D>
inline constexpr bool std::ranges::enable_view<iris::FlatArray<T, D>> = true;
/// @endcond
