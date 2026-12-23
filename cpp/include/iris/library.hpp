#pragma once

#include <iris/error.hpp>
#include <iris/export.hpp>
#include <iris/params.hpp>

#include <concepts>
#include <cstddef>
#include <cstdint>
#include <expected>
#include <limits>
#include <span>
#include <string>
#include <string_view>
#include <utility>
#include <variant>
#include <vector>

namespace iris {

namespace detail {
struct LibraryAccess;
class LibraryParser;

/// A value a typed library constant takes: an integer no wider than 64
/// bits, a float, a bool or a string
template <class T>
concept LibraryScalar =
    ParamInteger<T> || ParamFloat<T> || std::same_as<T, bool> || ParamString<T>;
} // namespace detail

/**
 * A named table of constants that a host supplies when it prepares a reader
 * spec (spec/1.0/operations.md, libraries)
 *
 * A reader spec names a constant as `Namespace.member`, for example
 * `n: 1..Limits.max_jobs` with a library `Limits` that has the constant
 * `max_jobs`. A constant is an int, a bigint, a finite float, a string or a
 * bool, and has the type of its value in the reader spec.
 *
 * A library comes from its portable declaration, which parse() reads:
 *
 *     library Limits
 *     let max_jobs = 100
 *     let total = 18446744073709551615n
 *     let scale = 1.5
 *
 * or from the typed builder, constant() and bigint_constant(), which writes
 * that declaration as it goes, under the origin `<library NAME>`. Either
 * way the library keeps its declaration, and errors about it point into
 * that text.
 *
 * parse() fails with `E-LIBRARY-SYNTAX` at the first unexpected token, and
 * otherwise with `E-LIBRARY-CONSTANT` at the first repeated constant or
 * literal that its type cannot represent: an integer outside the signed
 * 64-bit range or a float that overflows. A float literal too small for a
 * normal binary64 value keeps its subnormal value or its signed zero, as in
 * the input. Spec::parse checks the libraries before it
 * resolves the reader spec: a namespace that is not an identifier, a
 * repeated namespace and the reserved namespace `iris` fail with
 * `E-SOURCE-LIBRARY` at the namespace. A constant that is not named by an
 * identifier, and one of the typed builder that repeats a name, is a float
 * that is not finite, or is a bigint that is not decimal
 * digits, fails with `E-LIBRARY-CONSTANT` at that constant. A reference of
 * the reader spec to a missing namespace or an unknown member fails with
 * `E-SOURCE-LIBRARY` there.
 */
class Library {
public:
  /// An exact integer, as its canonical decimal digits: an optional minus
  /// sign and no leading zeros
  struct BigInt {
    /// The digits
    std::string digits;

    /// Compare the digits
    friend bool operator==(const BigInt &, const BigInt &) = default;
  };

  /// The value of a constant
  using Value = std::variant<std::int64_t, BigInt, double, std::string, bool>;

  /// A constant of a library
  struct Constant {
    /// The member name
    std::string name;
    /// The value
    Value value;
  };

  /// A library with the namespace `name` and no constants
  IRIS_API explicit Library(std::string name);

  /**
   * Add the constant `name` with `value`, and return this library for
   * further constants
   *
   * An integer is an int, a float or a double a float, a bool a bool and a
   * string a string.
   */
  template <class T>
    requires detail::LibraryScalar<T>
  Library &constant(std::string name, const T &value) & {
    add_scalar(std::move(name), value);
    return *this;
  }
  /// Add the constant `name` with `value`, and return this library for
  /// further constants
  template <class T>
    requires detail::LibraryScalar<T>
  Library &&constant(std::string name, const T &value) && {
    add_scalar(std::move(name), value);
    return std::move(*this);
  }

  /// Add the bigint constant `name` with the decimal `digits`, which may
  /// start with a minus sign, and return this library for further constants
  Library &bigint_constant(std::string name, std::string_view digits) & {
    add_bigint(std::move(name), digits);
    return *this;
  }
  /// Add the bigint constant `name` with the decimal `digits`, and return
  /// this library for further constants
  Library &&bigint_constant(std::string name, std::string_view digits) && {
    add_bigint(std::move(name), digits);
    return std::move(*this);
  }

  /**
   * Return the library of the portable declaration `text`, which errors
   * name `origin`
   *
   * The declaration is `library NAME` and then `let name = literal` for
   * each constant, separated by new lines or commas, with comments as in a
   * reader spec. A literal is a signed int, a bigint with the suffix `n`,
   * a float, a string, `true` or `false`, on the line of its name. Throws
   * Error.
   */
  [[nodiscard]] IRIS_API static Library
  parse(std::string_view text, std::string_view origin = "<library>");
  /// Return the library of the declaration `text` like parse(), or the
  /// Error instead of throwing it
  [[nodiscard]] IRIS_API static std::expected<Library, Error>
  try_parse(std::string_view text, std::string_view origin = "<library>");

  /// Return the namespace
  [[nodiscard]] std::string_view name() const { return name_; }
  /// Return the constants in the order they were declared
  [[nodiscard]] std::span<const Constant> constants() const {
    return constants_;
  }
  /// Return the portable declaration, which parse() reads back as this
  /// library
  [[nodiscard]] std::string_view declaration() const { return declaration_; }
  /// Return the name of the declaration in errors
  [[nodiscard]] std::string_view origin() const { return origin_; }

private:
  friend struct detail::LibraryAccess;
  friend class detail::LibraryParser;

  /// Where a constant's name and value are in the declaration
  struct Location {
    std::size_t name_start = 0;
    std::size_t name_end = 0;
    std::size_t value_start = 0;
    std::size_t value_end = 0;
    /// Whether the value is an integer beyond the int range
    bool unrepresentable = false;
  };

  Library() = default;

  /// Add the constant `name` with the scalar `value`
  template <class T> void add_scalar(std::string name, const T &value) {
    if constexpr (std::same_as<T, bool>) {
      add(std::move(name), Value(std::in_place_type<bool>, value));
    } else if constexpr (detail::ParamInteger<T>) {
      if (std::cmp_greater(value, std::numeric_limits<std::int64_t>::max()))
        add_unsigned(std::move(name), static_cast<std::uint64_t>(value));
      else
        add(std::move(name), Value(std::in_place_type<std::int64_t>,
                                   static_cast<std::int64_t>(value)));
    } else if constexpr (detail::ParamFloat<T>) {
      add(std::move(name), Value(std::in_place_type<double>, value));
    } else {
      add(std::move(name),
          Value(std::in_place_type<std::string>, std::string_view(value)));
    }
  }

  /// Add the constant `name` with `value` and its declaration
  IRIS_API void add(std::string name, Value value);
  /// Add the constant `name` with the unsigned `value` beyond the int
  /// range, which Spec::parse rejects
  IRIS_API void add_unsigned(std::string name, std::uint64_t value);
  /// Add the bigint constant `name` with `digits` and its declaration
  IRIS_API void add_bigint(std::string name, std::string_view digits);

  std::string name_;
  std::vector<Constant> constants_;
  std::vector<Location> locations_;
  std::string declaration_;
  std::string origin_;
  /// Where the namespace is in the declaration
  std::size_t name_start_ = 0;
  /// Whether parse() checked the declaration, which the typed builder
  /// leaves to Spec::parse
  bool parsed_ = false;
};

} // namespace iris
