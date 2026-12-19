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

// Ported from gecode/instance/spec.cpp and eval.cpp at Gecode commit
// 599f977b7855dba2a1a5f67db1892722372067d3.

#include "numbers.hpp"

#include <algorithm>
#include <array>
#include <charconv>
#include <cmath>
#include <limits>
#include <system_error>
#include <utility>

namespace iris::detail {

namespace {

/// Return `t` without a leading '+', which std::from_chars does not accept,
/// or nothing if another sign follows that '+'
std::optional<std::string_view> without_plus(std::string_view t) {
  if (!t.starts_with('+'))
    return t;
  t.remove_prefix(1);
  if (!t.empty() && is_sign(t[0]))
    return std::nullopt;
  return t;
}

/// Test whether the digits before the exponent of float `t` are all zero,
/// so that its exact value is zero
bool is_exact_zero(std::string_view t) {
  const std::string_view significand = t.substr(0, t.find_first_of("eE"));
  return std::ranges::all_of(significand, [](char c) {
    return (c == '0') || (c == '.') || is_sign(c);
  });
}

} // namespace

std::optional<std::int64_t> parse_int(std::string_view t) {
  const std::optional<std::string_view> digits = without_plus(t);
  if (!digits || digits->empty())
    return std::nullopt;
  std::int64_t v = 0;
  const auto [end, ec] =
      std::from_chars(digits->data(), digits->data() + digits->size(), v);
  if ((ec != std::errc()) || (end != digits->data() + digits->size()))
    return std::nullopt;
  return v;
}

std::optional<double> parse_float(std::string_view t) {
  // Only decimal notation: no hexadecimal, infinity, or NaN
  if (t.empty() || (number_end(t, 0, true, true) != t.size()))
    return std::nullopt;
  const std::optional<std::string_view> digits = without_plus(t);
  if (!digits || digits->empty())
    return std::nullopt;
  double v = 0.0;
  const auto [end, ec] =
      std::from_chars(digits->data(), digits->data() + digits->size(), v,
                      std::chars_format::general);
  // Out-of-range values fail, and so do nonzero values that underflow
  if ((ec != std::errc()) || (end != digits->data() + digits->size()))
    return std::nullopt;
  if ((std::fpclassify(v) == FP_SUBNORMAL) || ((v == 0.0) && !is_exact_zero(t)))
    return std::nullopt;
  return v;
}

namespace {

/// Test whether `t` is one or more digits
bool all_digits(std::string_view t) {
  return !t.empty() && std::ranges::all_of(t, is_digit);
}

/// Test whether the unsigned `t` is digits, optionally followed by a point
/// and digits
bool decimal_spelling(std::string_view t) {
  const std::size_t point = t.find('.');
  if (point == std::string_view::npos)
    return all_digits(t);
  return all_digits(t.substr(0, point)) && all_digits(t.substr(point + 1));
}

/// Return `t` without its sign
std::string_view unsigned_part(std::string_view t) {
  return (!t.empty() && is_sign(t[0])) ? t.substr(1) : t;
}

} // namespace

NumberRead read_float(std::string_view t, double &value) {
  const std::string_view number = unsigned_part(t);
  const std::size_t e = number.find_first_of("eE");
  const std::string_view significand = number.substr(0, e);
  if (!decimal_spelling(significand))
    return NumberRead::Token;
  // The power of ten of the first significant digit, saturated
  std::int64_t exponent = 0;
  if (e != std::string_view::npos) {
    const std::string_view digits = unsigned_part(number.substr(e + 1));
    if (!all_digits(digits))
      return NumberRead::Token;
    for (const char digit : digits)
      exponent = std::min<std::int64_t>((exponent * 10) + (digit - '0'),
                                        std::int64_t{1} << 40);
    if (number[e + 1] == '-')
      exponent = -exponent;
  }
  const bool negative = t.starts_with('-');
  const auto [end, ec] =
      std::from_chars(number.data(), number.data() + number.size(), value,
                      std::chars_format::general);
  if (ec == std::errc()) {
    if (negative)
      value = -value;
    return NumberRead::Value;
  }
  // Out of range: a number of large magnitude overflows, and one of small
  // magnitude, which from_chars may refuse once it rounds to zero, is zero
  const std::size_t point = std::min(significand.find('.'), significand.size());
  const std::size_t first = significand.find_first_not_of("0.");
  if (first != std::string_view::npos) {
    const auto position = static_cast<std::int64_t>(point) -
                          static_cast<std::int64_t>(first) -
                          ((first < point) ? 1 : 0);
    if (exponent + position >= 0)
      return NumberRead::Overflow;
  }
  value = negative ? -0.0 : 0.0;
  return NumberRead::Value;
}

NumberRead read_decimal(std::string_view t, int places, std::int64_t &value) {
  const std::string_view number = unsigned_part(t);
  if (!decimal_spelling(number))
    return NumberRead::Token;
  const std::size_t point = std::min(number.find('.'), number.size());
  const std::string_view whole = number.substr(0, point);
  const std::string_view fraction =
      (point < number.size()) ? number.substr(point + 1) : std::string_view();
  const auto kept = std::min(fraction.size(), static_cast<std::size_t>(places));
  if (!std::ranges::all_of(fraction.substr(kept),
                           [](char digit) { return digit == '0'; }))
    return NumberRead::Places;
  // The magnitude may be one more than the greatest int, for the least
  constexpr auto limit =
      static_cast<std::uint64_t>(std::numeric_limits<std::int64_t>::max()) + 1;
  std::uint64_t magnitude = 0;
  const auto add = [&](char digit) {
    const auto d = static_cast<std::uint64_t>(digit - '0');
    if (magnitude > (limit - d) / 10)
      return false;
    magnitude = (magnitude * 10) + d;
    return true;
  };
  for (const char digit : whole)
    if (!add(digit))
      return NumberRead::Overflow;
  for (const char digit : fraction.substr(0, kept))
    if (!add(digit))
      return NumberRead::Overflow;
  for (auto pad = kept; std::cmp_less(pad, places); pad++)
    if (!add('0'))
      return NumberRead::Overflow;
  if (t.starts_with('-')) {
    value = (magnitude == limit) ? std::numeric_limits<std::int64_t>::min()
                                 : -static_cast<std::int64_t>(magnitude);
    return NumberRead::Value;
  }
  if (magnitude == limit)
    return NumberRead::Overflow;
  value = static_cast<std::int64_t>(magnitude);
  return NumberRead::Value;
}

std::string_view write_float(double value, FloatBuffer &buffer) {
  const double magnitude = std::fabs(value);
  if (value != 0 && (magnitude < 1e-4 || magnitude >= 1e16)) {
    // to_chars writes a sign and at least two digits in the exponent, as
    // in 1e+16 and 1.5e-05, where Rust writes 1e16 and 1.5e-5
    FloatBuffer scientific{};
    const auto result =
        std::to_chars(scientific.data(), scientific.data() + scientific.size(),
                      value, std::chars_format::scientific);
    const std::string_view text(scientific.data(), result.ptr);
    const std::size_t e = text.find('e');
    std::string_view exponent = text.substr(e + 1);
    const bool negative = exponent.starts_with('-');
    if (negative || exponent.starts_with('+'))
      exponent.remove_prefix(1);
    const std::size_t nonzero = exponent.find_first_not_of('0');
    exponent = nonzero == std::string_view::npos ? std::string_view("0")
                                                 : exponent.substr(nonzero);
    std::size_t length = text.copy(buffer.data(), e);
    buffer.at(length++) = 'e';
    if (negative)
      buffer.at(length++) = '-';
    length += exponent.copy(buffer.data() + length, buffer.size() - length);
    return {buffer.data(), length};
  }
  const auto result =
      std::to_chars(buffer.data(), buffer.data() + buffer.size(), value,
                    std::chars_format::fixed);
  auto length = static_cast<std::size_t>(result.ptr - buffer.data());
  if (!std::string_view(buffer.data(), length).contains('.')) {
    buffer.at(length++) = '.';
    buffer.at(length++) = '0';
  }
  return {buffer.data(), length};
}

std::string float_text(double value) {
  FloatBuffer buffer{};
  return std::string(write_float(value, buffer));
}

namespace {

constexpr std::int64_t int_min = std::numeric_limits<std::int64_t>::min();
constexpr std::int64_t int_max = std::numeric_limits<std::int64_t>::max();

} // namespace

std::optional<std::int64_t> checked_add(std::int64_t x, std::int64_t y) {
  if (((y > 0) && (x > int_max - y)) || ((y < 0) && (x < int_min - y)))
    return std::nullopt;
  return x + y;
}

std::optional<std::int64_t> checked_sub(std::int64_t x, std::int64_t y) {
  if (((y < 0) && (x > int_max + y)) || ((y > 0) && (x < int_min + y)))
    return std::nullopt;
  return x - y;
}

std::optional<std::int64_t> checked_mul(std::int64_t x, std::int64_t y) {
  // Sign-aware bounds that never negate the minimum
  bool ok = true;
  if (x > 0)
    ok = (y > 0) ? (x <= int_max / y) : (y >= int_min / x);
  else if (x < 0)
    ok = (y > 0) ? (x >= int_min / y) : ((y == 0) || (y >= int_max / x));
  if (!ok)
    return std::nullopt;
  return x * y;
}

std::optional<std::int64_t> checked_neg(std::int64_t x) {
  if (x == int_min)
    return std::nullopt;
  return -x;
}

std::optional<std::int64_t> checked_div(std::int64_t x, std::int64_t y) {
  if ((x == int_min) && (y == -1))
    return std::nullopt;
  return x / y;
}

std::optional<std::int64_t> checked_rem(std::int64_t x, std::int64_t y) {
  if ((x == int_min) && (y == -1))
    return std::nullopt;
  return x % y;
}

std::optional<std::int64_t> checked_pow(std::int64_t x, std::int64_t y) {
  // Squaring the base only overflows if the result does, as the base is
  // squared only while bits of the exponent remain
  std::int64_t r = 1;
  while (y > 0) {
    if ((y & 1) != 0) {
      const std::optional<std::int64_t> p = checked_mul(r, x);
      if (!p)
        return std::nullopt;
      r = *p;
    }
    y >>= 1;
    if (y > 0) {
      const std::optional<std::int64_t> s = checked_mul(x, x);
      if (!s)
        return std::nullopt;
      x = *s;
    }
  }
  return r;
}

} // namespace iris::detail
