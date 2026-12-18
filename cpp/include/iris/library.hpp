#pragma once

#include <cstdint>
#include <span>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace iris {

/**
 * A named table of constants that a host supplies when it prepares a reader
 * spec (spec/1.0/operations.md, prepare once)
 *
 * A reader spec names a constant as `Namespace.member`, for example
 * `n: 1..Limits.max_jobs` with a library `Limits` that has the constant
 * `max_jobs`. Spec::parse checks the libraries before it resolves the reader
 * spec: a namespace or member that is not an identifier, a duplicate
 * namespace or member, and the reserved namespace `iris` are errors, and so
 * are a reference to a missing namespace or an unknown member.
 *
 * A library holds integer constants for now; other constant types and the
 * portable text form are to come.
 */
class Library {
public:
  /// An integer constant of a library
  struct Constant {
    /// The member name
    std::string name;
    /// The value
    std::int64_t value;
  };

  /// A library with the namespace `name` and no constants
  explicit Library(std::string name) : name_(std::move(name)) {}

  /// Add the integer constant `name` with `value`, and return this library
  /// for further constants
  Library &constant(std::string name, std::int64_t value) & {
    constants_.push_back({.name = std::move(name), .value = value});
    return *this;
  }
  /// Add the integer constant `name` with `value`, and return this library
  /// for further constants
  Library &&constant(std::string name, std::int64_t value) && {
    constants_.push_back({.name = std::move(name), .value = value});
    return std::move(*this);
  }

  /// Return the namespace
  [[nodiscard]] std::string_view name() const { return name_; }
  /// Return the constants in the order they were added
  [[nodiscard]] std::span<const Constant> constants() const {
    return constants_;
  }

private:
  std::string name_;
  std::vector<Constant> constants_;
};

} // namespace iris
