// Minimal stand-ins for the Gecode 6.5.0 types that the ported examples
// hand their data to, imitating the interface of that release. This is not
// Gecode code.
#pragma once

#include <cstddef>
#include <initializer_list>
#include <vector>

namespace Gecode {

/// An array of integer arguments, as Gecode's IntArgs: `int` elements
class IntArgs {
public:
  /// No elements
  IntArgs() = default;
  /// `n` elements, each 0
  explicit IntArgs(int n) : values_(static_cast<std::size_t>(n)) {}
  /// The elements `x`
  IntArgs(std::initializer_list<int> x) : values_(x) {}
  /// A copy of the elements of `x`, as Gecode 6.5.0's constructor makes
  IntArgs(const std::vector<int> &x) : values_(x) {}

  /// Return the number of elements
  [[nodiscard]] int size() const { return static_cast<int>(values_.size()); }
  /// Return element `i`
  int operator[](int i) const { return values_[static_cast<std::size_t>(i)]; }
  /// Return element `i`, to assign it
  int &operator[](int i) { return values_[static_cast<std::size_t>(i)]; }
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
