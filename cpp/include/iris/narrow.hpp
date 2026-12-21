#pragma once

#include <iris/data.hpp>
#include <iris/error.hpp>
#include <iris/export.hpp>
#include <iris/handle.hpp>

#include <array>
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <limits>
#include <memory>
#include <optional>
#include <source_location>
#include <span>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

namespace iris {

/**
 * The integer types that narrow() converts to: the standard signed and
 * unsigned integer types of at most 64 bits, without cv-qualifiers
 *
 * bool and the character types are not numbers, and a floating-point type
 * would round instead of failing, so the compiler rejects them. A wider
 * extension type such as `__int128` holds every value already.
 */
template <class T>
concept NarrowTarget =
    std::integral<T> && std::same_as<T, std::remove_cv_t<T>> &&
    !std::same_as<T, bool> && !std::same_as<T, char> &&
    !std::same_as<T, wchar_t> && !std::same_as<T, char8_t> &&
    !std::same_as<T, char16_t> && !std::same_as<T, char32_t> &&
    sizeof(T) <= sizeof(std::int64_t);

/// An allocator of elements of type T, which narrow() copies values into
template <class A, class T>
concept AllocatorOf = std::same_as<typename A::value_type, T>;

/**
 * An integer of a successful read that does not fit the host type that
 * narrow() converts it to (spec/1.0/data.md, the interface)
 *
 * The read stays successful and its Data unchanged: a failed conversion is
 * the host's, not a language error. The error names the value, its position
 * in the values narrowed, its path in the result when it was narrowed
 * through a handle, the range of the target type, and the host call, which
 * what() shows after the message.
 */
class IRIS_EXCEPTION NarrowingError : public AccessError {
public:
  /// The error for `value`, at `indices` in the values narrowed, which does
  /// not fit the target range `min`..`max`, made by the host call
  /// `call_site`
  IRIS_API NarrowingError(std::int64_t value, std::int64_t min,
                          std::uint64_t max,
                          std::span<const std::size_t> indices,
                          std::source_location call_site);
  /// The error for `value` like the other constructor, which is at `path` in
  /// the result
  IRIS_API NarrowingError(std::int64_t value, std::int64_t min,
                          std::uint64_t max,
                          std::span<const std::size_t> indices, Path path,
                          std::source_location call_site);

  /// Return the value that does not fit
  [[nodiscard]] std::int64_t value() const { return value_; }
  /// Return the smallest value of the target type
  [[nodiscard]] std::int64_t min() const { return min_; }
  /// Return the largest value of the target type
  [[nodiscard]] std::uint64_t max() const { return max_; }
  /// Return the position of the value in the values narrowed: none for one
  /// integer, its index for a span, and its row and column for IntRows
  [[nodiscard]] std::span<const std::size_t> indices() const {
    return indices_;
  }
  /// Return the path of the value in the result, such as
  /// `["jobs", 1, "steps", 0, "duration"]`, when it was narrowed through a
  /// handle, or nothing for values narrowed without one
  [[nodiscard]] const std::optional<Path> &path() const { return path_; }

private:
  std::int64_t value_;
  std::int64_t min_;
  std::uint64_t max_;
  std::vector<std::size_t> indices_;
  std::optional<Path> path_;
};

namespace detail {

/// Return the path in the result below `root` of the value of the dotted
/// path `field` at `indices`: each index follows the array it selects, as
/// in `["jobs", 1, "steps", 0, "duration"]`
[[nodiscard]] IRIS_API Path
narrowing_path(const Value &root, std::string_view field,
               std::span<const std::size_t> indices);

/// Return `value` as a T, or throw NarrowingError, with `indices` and the
/// path that `place` returns, if it does not fit
template <NarrowTarget T, class Place>
T narrow_at(std::int64_t value, std::span<const std::size_t> indices,
            const Place &place, std::source_location call_site) {
  if (std::in_range<T>(value))
    return static_cast<T>(value);
  if constexpr (std::same_as<Place, std::nullopt_t>)
    throw NarrowingError(
        value, static_cast<std::int64_t>(std::numeric_limits<T>::min()),
        static_cast<std::uint64_t>(std::numeric_limits<T>::max()), indices,
        call_site);
  else
    throw NarrowingError(
        value, static_cast<std::int64_t>(std::numeric_limits<T>::min()),
        static_cast<std::uint64_t>(std::numeric_limits<T>::max()), indices,
        place(indices), call_site);
}

/// Return `value`, at `indices` in the values narrowed, as a T, or throw
/// NarrowingError if it does not fit
template <NarrowTarget T>
T narrow_at(std::int64_t value, std::span<const std::size_t> indices,
            std::source_location call_site) {
  return narrow_at<T>(value, indices, std::nullopt, call_site);
}

/// Return a copy of the integers of `column` as Ts, from `allocator`, or
/// throw NarrowingError, with the path that `place` returns, for the first
/// that does not fit
template <NarrowTarget T, class Allocator, class Place>
std::vector<T, Allocator>
narrow_column(const Column<std::int64_t, Presence::Required> &column,
              const Allocator &allocator, const Place &place,
              std::source_location call_site) {
  std::vector<T, Allocator> narrowed(allocator);
  narrowed.reserve(column.size());
  for (std::size_t i = 0; i < column.size(); i++)
    narrowed.push_back(
        narrow_at<T>(column[i], std::array{i}, place, call_site));
  return narrowed;
}

/// Return a copy of the integers of `rows`, row after row, as Ts, from
/// `allocator`, or throw NarrowingError, with the path that `place` returns,
/// for the first that does not fit
template <NarrowTarget T, class Allocator, class Place>
std::vector<T, Allocator>
narrow_rows(const Rows<std::int64_t, 2, Presence::Required> &rows,
            const Allocator &allocator, const Place &place,
            std::source_location call_site) {
  std::size_t cells = 0;
  for (const Column<std::int64_t, Presence::Required> &row : rows)
    cells += row.size();
  std::vector<T, Allocator> narrowed(allocator);
  narrowed.reserve(cells);
  for (std::size_t row = 0; row < rows.size(); row++) {
    const Column<std::int64_t, Presence::Required> values = rows[row];
    for (std::size_t column = 0; column < values.size(); column++)
      narrowed.push_back(narrow_at<T>(values[column], std::array{row, column},
                                      place, call_site));
  }
  return narrowed;
}

} // namespace detail

/**
 * Return the integer `value` as a T, or throw NarrowingError if it does not
 * fit
 *
 * It takes only `std::int64_t`, the integers that Data holds, so nothing is
 * converted before the check, and it allocates nothing. The error names
 * `call_site`: the caller, unless given.
 *
 * ```cpp
 * const int jobs = iris::narrow<int>(data["n"].integer());
 * ```
 */
template <NarrowTarget T>
[[nodiscard]] T
narrow(std::same_as<std::int64_t> auto value,
       std::source_location call_site = std::source_location::current()) {
  return detail::narrow_at<T>(value, {}, call_site);
}

/**
 * Return a copy of the integers `values` as Ts, or throw NarrowingError for
 * the first that does not fit
 *
 * The span borrows the integers of the data and a T is narrower, so the
 * result is a copy: a vector from `allocator`, std::allocator unless given,
 * allocated once and not at all for no values. Pass a
 * `std::pmr::polymorphic_allocator<T>` to copy into a memory resource. The
 * error names the index of the value and `call_site`: the caller, unless given.
 */
template <NarrowTarget T, AllocatorOf<T> Allocator = std::allocator<T>>
[[nodiscard]] std::vector<T, Allocator>
narrow(std::span<const std::int64_t> values,
       const Allocator &allocator = Allocator(),
       std::source_location call_site = std::source_location::current()) {
  std::vector<T, Allocator> narrowed(allocator);
  narrowed.reserve(values.size());
  for (std::size_t i = 0; i < values.size(); i++)
    narrowed.push_back(
        detail::narrow_at<T>(values[i], std::array{i}, call_site));
  return narrowed;
}

/**
 * Return a copy of the cells of `rows`, row after row, as Ts, or throw
 * NarrowingError for the first that does not fit
 *
 * It copies and allocates as narrow() of a span does. The result holds the
 * cells alone; a caller that needs the rows keeps their sizes from `rows`.
 * The error names the row and column of the value, counted from 0.
 */
template <NarrowTarget T, AllocatorOf<T> Allocator = std::allocator<T>>
[[nodiscard]] std::vector<T, Allocator>
narrow(const IntRows &rows, const Allocator &allocator = Allocator(),
       std::source_location call_site = std::source_location::current()) {
  std::size_t cells = 0;
  for (const std::span<const std::int64_t> row : rows)
    cells += row.size();
  std::vector<T, Allocator> narrowed(allocator);
  narrowed.reserve(cells);
  for (std::size_t row = 0; row < rows.size(); row++) {
    const std::span<const std::int64_t> values = rows[row];
    for (std::size_t column = 0; column < values.size(); column++)
      narrowed.push_back(detail::narrow_at<T>(
          values[column], std::array{row, column}, call_site));
  }
  return narrowed;
}

/**
 * Return a copy of the integers of a handle's column `column`, as
 * Data::get() gives it for a required integer handle of depth 1, as Ts, or
 * throw NarrowingError for the first that does not fit
 *
 * It copies and allocates as narrow() of a span does, and the error names
 * the index of the value.
 */
template <NarrowTarget T, AllocatorOf<T> Allocator = std::allocator<T>>
[[nodiscard]] std::vector<T, Allocator>
narrow(const Column<std::int64_t, Presence::Required> &column,
       const Allocator &allocator = Allocator(),
       std::source_location call_site = std::source_location::current()) {
  return detail::narrow_column<T>(column, allocator, std::nullopt, call_site);
}

/**
 * Return a copy of the integers of a handle's rows `rows`, as Data::get()
 * gives them for a required integer handle of depth 2, row after row, as
 * Ts, or throw NarrowingError for the first that does not fit
 *
 * It copies and allocates as narrow() of IntRows does: the result holds the
 * values alone, and the error names the row and column of the value.
 */
template <NarrowTarget T, AllocatorOf<T> Allocator = std::allocator<T>>
[[nodiscard]] std::vector<T, Allocator>
narrow(const Rows<std::int64_t, 2, Presence::Required> &rows,
       const Allocator &allocator = Allocator(),
       std::source_location call_site = std::source_location::current()) {
  return detail::narrow_rows<T>(rows, allocator, std::nullopt, call_site);
}

/**
 * Return the integer of the required handle `handle` of depth 0 in `data`
 * as a T, or throw NarrowingError if it does not fit
 *
 * It reads as Data::get() does, and throws its AccessError for a handle
 * that does not fit the data. The NarrowingError names the path of the
 * value, such as `n`.
 *
 * ```cpp
 * const int jobs = iris::narrow<int>(data, view::n);
 * ```
 */
template <NarrowTarget T>
[[nodiscard]] T
narrow(const Data &data,
       const Field<std::int64_t, 0, Presence::Required> &handle,
       std::source_location call_site = std::source_location::current()) {
  const auto place = [&](std::span<const std::size_t> indices) {
    return detail::narrowing_path(data.root(), handle.path(), indices);
  };
  return detail::narrow_at<T>(data.get(handle, call_site), {}, place,
                              call_site);
}

/**
 * Return a copy of the integers of the required handle `handle` of depth 1
 * or 2 in `data`, row after row, as Ts, or throw NarrowingError for the
 * first that does not fit
 *
 * It reads as Data::get() does and copies as narrow() of a Column or Rows
 * does: the result holds the values alone, so a caller that needs the rows
 * keeps their sizes from the data. The NarrowingError names the path of the
 * value in the result, such as `jobs[1].steps[0].duration`, and its
 * position.
 */
template <NarrowTarget T, std::size_t D,
          AllocatorOf<T> Allocator = std::allocator<T>>
  requires(D == 1 || D == 2)
[[nodiscard]] std::vector<T, Allocator>
narrow(const Data &data,
       const Field<std::int64_t, D, Presence::Required> &handle,
       const Allocator &allocator = Allocator(),
       std::source_location call_site = std::source_location::current()) {
  const auto place = [&](std::span<const std::size_t> indices) {
    return detail::narrowing_path(data.root(), handle.path(), indices);
  };
  if constexpr (D == 1)
    return detail::narrow_column<T>(data.get(handle, call_site), allocator,
                                    place, call_site);
  else
    return detail::narrow_rows<T>(data.get(handle, call_site), allocator, place,
                                  call_site);
}

} // namespace iris
