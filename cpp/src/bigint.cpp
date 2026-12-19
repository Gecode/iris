#include "bigint.hpp"

#include "text.hpp"

#include <algorithm>
#include <utility>

namespace iris::detail {

namespace {

/// Return whether the canonical bigint `a` is negative
bool negative(std::string_view a) { return a.starts_with('-'); }

/// Return the digits of the absolute value of the canonical bigint `a`
std::string_view magnitude(std::string_view a) {
  return negative(a) ? a.substr(1) : a;
}

/// Return the canonical bigint with the sign `minus` and the digits
/// `digits`, which may have leading zeros
String from_parts(bool minus, std::string_view digits) {
  const std::size_t first = digits.find_first_not_of('0');
  if (first == std::string_view::npos)
    return {"0"};
  String text;
  text.reserve(digits.size() - first + 1);
  if (minus)
    text.push_back('-');
  text.append(digits.substr(first));
  return text;
}

/// Return digit `position` from the right of the digit string `digits`,
/// or 0 beyond its length
unsigned digit_at(std::string_view digits, std::size_t position) {
  return (position < digits.size())
             ? static_cast<unsigned>(digits[digits.size() - 1 - position] - '0')
             : 0;
}

/// Return the digits of `a` + `b` for the digit strings `a` and `b`
String add_magnitudes(std::string_view a, std::string_view b) {
  const std::size_t length = std::max(a.size(), b.size());
  // Written from the right, with room for a final carry
  String digits(length + 1, '0');
  unsigned carry = 0;
  for (std::size_t position = 0; position < length; position++) {
    const unsigned sum = digit_at(a, position) + digit_at(b, position) + carry;
    digits[length - position] = static_cast<char>('0' + (sum % 10));
    carry = sum / 10;
  }
  digits[0] = static_cast<char>('0' + carry);
  return digits;
}

/// Return the digits of `a` - `b` for the digit strings `a` and `b`, with
/// `a` at least `b`
String subtract_magnitudes(std::string_view a, std::string_view b) {
  String digits(a.size(), '0');
  unsigned borrow = 0;
  for (std::size_t position = 0; position < a.size(); position++) {
    const unsigned top = digit_at(a, position);
    const unsigned bottom = digit_at(b, position) + borrow;
    borrow = (top < bottom) ? 1 : 0;
    digits[a.size() - 1 - position] =
        static_cast<char>('0' + top + (borrow * 10) - bottom);
  }
  return digits;
}

/// Return the order of the digit strings `a` and `b`, which have no
/// leading zeros
std::strong_ordering compare_magnitudes(std::string_view a,
                                        std::string_view b) {
  if (a.size() != b.size())
    return a.size() <=> b.size();
  return a.compare(b) <=> 0;
}

} // namespace

std::optional<String> parse_bigint(std::string_view text) {
  const bool minus = text.starts_with('-');
  if (!text.empty() && is_sign(text.front()))
    text.remove_prefix(1);
  if (text.empty() || !std::ranges::all_of(text, is_digit))
    return std::nullopt;
  return from_parts(minus, text);
}

String add_bigint(std::string_view a, std::string_view b) {
  if (negative(a) == negative(b))
    return from_parts(negative(a), add_magnitudes(magnitude(a), magnitude(b)));
  const std::strong_ordering order =
      compare_magnitudes(magnitude(a), magnitude(b));
  if (order == 0)
    return {"0"};
  if (order > 0)
    return from_parts(negative(a),
                      subtract_magnitudes(magnitude(a), magnitude(b)));
  return from_parts(negative(b),
                    subtract_magnitudes(magnitude(b), magnitude(a)));
}

String subtract_bigint(std::string_view a, std::string_view b) {
  const String minus_b = negate_bigint(b);
  return add_bigint(a, minus_b);
}

String negate_bigint(std::string_view a) {
  return from_parts(!negative(a), magnitude(a));
}

std::strong_ordering compare_bigint(std::string_view a, std::string_view b) {
  if (negative(a) != negative(b))
    return negative(a) ? std::strong_ordering::less
                       : std::strong_ordering::greater;
  return negative(a) ? compare_magnitudes(magnitude(b), magnitude(a))
                     : compare_magnitudes(magnitude(a), magnitude(b));
}

} // namespace iris::detail
