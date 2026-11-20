// Minimal stand-ins for the Gecode 6.5.0 types that the ported examples
// hand their data to, imitating the interface of that release, and the host
// helpers that every port needs and the Iris C++ API lacks. This is not
// Gecode code.
#pragma once

#include <cstddef>
#include <cstdint>
#include <span>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

namespace Gecode {

/// An array of integer arguments, as Gecode's IntArgs: `int` elements
class IntArgs {
public:
  /// No elements
  IntArgs() = default;

  /// Return the number of elements
  [[nodiscard]] int size() const { return static_cast<int>(values_.size()); }
  /// Return element `i`
  int operator[](int i) const { return values_[static_cast<std::size_t>(i)]; }
  /// Append `x`
  IntArgs &operator<<(int x) {
    values_.push_back(x);
    return *this;
  }
  /// Append the elements of `other`
  IntArgs &operator<<(const IntArgs &other) {
    values_.insert(values_.end(), other.values_.begin(), other.values_.end());
    return *this;
  }
  /// Return an iterator at the first element
  [[nodiscard]] auto begin() const { return values_.begin(); }
  /// Return an iterator after the last element
  [[nodiscard]] auto end() const { return values_.end(); }

  /// Whether both have the same elements
  friend bool operator==(const IntArgs &, const IntArgs &) = default;

private:
  std::vector<int> values_;
};

namespace Int::Limits {
/// The largest integer value of a variable
inline constexpr int max = 2147483646;
} // namespace Int::Limits

} // namespace Gecode

namespace gecode_examples {

/// Return `value` as an int, or throw std::range_error if it does not fit.
/// Data holds std::int64_t and Gecode takes int, so every port narrows
/// (friction F1 in docs/gecode-7-example-friction.md).
inline int to_int(std::int64_t value) {
  if (!std::in_range<int>(value))
    throw std::range_error(std::to_string(value) + " does not fit in an int");
  return static_cast<int>(value);
}

/// Return `values` as IntArgs, narrowing each as to_int() does. It copies,
/// because IntArgs holds int (friction F1).
inline Gecode::IntArgs to_int_args(std::span<const std::int64_t> values) {
  Gecode::IntArgs args;
  for (const std::int64_t value : values)
    args << to_int(value);
  return args;
}

} // namespace gecode_examples
