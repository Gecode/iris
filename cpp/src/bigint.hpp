#pragma once

#include "memory.hpp"

#include <compare>
#include <cstddef>
#include <optional>
#include <string_view>

namespace iris::detail {

/*
 * Exact signed decimal integers, the values of `bigint`
 * (spec/1.0/values.md, numbers)
 *
 * A bigint is its canonical decimal text: an optional `-` and digits without
 * leading zeros, so zero is `0` and never `-0`. That text is what the data
 * API and JSON exchange, so a value needs no conversion. Addition,
 * subtraction, negation and comparison are exact; there is no other
 * arithmetic.
 */

/// The bigint digits that one unit of work pays for: arithmetic and
/// comparison are charged by the digits they handle, so that a stop stays
/// prompt however long the values grow
inline constexpr std::size_t digits_per_unit = 8;

/// Return the canonical text of `text`, an optional `+` or `-` and one or
/// more ASCII digits, or nothing if it is not one
std::optional<String> parse_bigint(std::string_view text);

/// Return the canonical text of the canonical bigints `a` + `b`
String add_bigint(std::string_view a, std::string_view b);
/// Return the canonical text of the canonical bigints `a` - `b`
String subtract_bigint(std::string_view a, std::string_view b);
/// Return the canonical text of -`a` for the canonical bigint `a`
String negate_bigint(std::string_view a);
/// Return the order of the canonical bigints `a` and `b`
std::strong_ordering compare_bigint(std::string_view a, std::string_view b);

} // namespace iris::detail
