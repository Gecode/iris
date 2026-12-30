#pragma once

#include "diagnostics.hpp"
#include "memory.hpp"
#include "plan.hpp"

#include <cstddef>
#include <cstdint>
#include <limits>
#include <optional>
#include <variant>

namespace iris::detail {

/// A value in a column, or a part of it that no column holds on its own: a
/// row of the matrix at `row` of a matrix column, or the member that the
/// selected arm of the variant at `row` of a variant column lacks
struct Cell {
  std::size_t column{};
  std::size_t row{};
  std::variant<std::monostate, std::size_t, const PlanPathStep *> part{};

  /// Return the index of the row of a matrix, or a null pointer
  [[nodiscard]] const std::size_t *matrix_row() const {
    return std::get_if<std::size_t>(&part);
  }
  /// Return the step that selects the missing member, or a null pointer
  [[nodiscard]] const PlanPathStep *missing() const {
    const auto *step = std::get_if<const PlanPathStep *>(&part);
    return (step == nullptr) ? nullptr : *step;
  }

  friend bool operator==(const Cell &, const Cell &) = default;
};

/// Where in the input a value of a kept column comes from
enum class OriginKind {
  None,  ///< Nowhere, such as an absent value or a settled default
  Token, ///< The input `bytes` that a reader read
  Start, ///< A record, array or matrix that starts at `bytes.start`, or a
         ///< computed value of the record that starts there
  Value, ///< A copy of the value at `cell`, whose path and input it keeps
};

/// The origin of a value of a kept column
struct Origin {
  OriginKind kind = OriginKind::None;
  Bytes bytes{};
  Cell cell{};
};

/// The origins of the values of one column, packed so that that of a token
/// takes no more memory than an int
class Origins {
public:
  [[nodiscard]] std::size_t size() const { return packed_.size(); }

  /// Return the origin of the value at `row`
  [[nodiscard]] Origin operator[](std::size_t row) const {
    const std::uint64_t packed = packed_[row];
    const std::uint64_t fields = packed >> tag_bits;
    switch (packed & ((1U << tag_bits) - 1)) {
    case none:
      return {};
    case start: {
      const auto at = static_cast<std::size_t>(fields);
      return {.kind = OriginKind::Start, .bytes = {.start = at, .end = at}};
    }
    case token: {
      const auto at = static_cast<std::size_t>(fields >> length_bits);
      const auto length =
          static_cast<std::size_t>(fields & ((1U << length_bits) - 1));
      return {.kind = OriginKind::Token,
              .bytes = {.start = at, .end = at + length}};
    }
    case value:
      return {.kind = OriginKind::Value,
              .cell = {.column = static_cast<std::size_t>(
                           fields & ((1U << column_bits) - 1)),
                       .row = static_cast<std::size_t>(fields >> column_bits)}};
    default:
      return spilled_[static_cast<std::size_t>(fields)];
    }
  }

  /// Make room for `rows` more origins
  void reserve(std::size_t rows) { reserve_more(packed_, rows); }

  void push_back(const Origin &origin) { packed_.push_back(pack(origin)); }

  /// Replace the origin of the value at `row`
  void set(std::size_t row, const Origin &origin) {
    packed_[row] = pack(origin);
  }

  void pop_back() { packed_.pop_back(); }

  void clear() {
    packed_.clear();
    spilled_.clear();
  }

  /// Return the packed origins, of which 0 is no origin, to rearrange them
  [[nodiscard]] Seq<std::uint64_t> &packed() { return packed_; }

private:
  /// The lowest bits of a packed origin say what its other bits hold
  static constexpr unsigned tag_bits = 3;
  static constexpr std::uint64_t none = 0;
  /// The offset where the value starts
  static constexpr std::uint64_t start = 1;
  /// The length of the token, and above it where the token starts
  static constexpr std::uint64_t token = 2;
  static constexpr unsigned length_bits = 16;
  /// The column of a whole value, and above it its row
  static constexpr std::uint64_t value = 3;
  static constexpr unsigned column_bits = 20;
  /// The index in `spilled_`
  static constexpr std::uint64_t spilled = 4;

  /// Return `high` above the `bits` bits of `low`, above `tag`, if they fit
  static std::optional<std::uint64_t> fields(std::uint64_t tag,
                                             std::uint64_t high,
                                             std::uint64_t low, unsigned bits) {
    if (((low >> bits) != 0) ||
        ((high >>
          (std::numeric_limits<std::uint64_t>::digits - tag_bits - bits)) != 0))
      return std::nullopt;
    return (((high << bits) | low) << tag_bits) | tag;
  }

  std::uint64_t pack(const Origin &origin) {
    std::optional<std::uint64_t> packed;
    switch (origin.kind) {
    case OriginKind::None:
      return none;
    case OriginKind::Start:
      packed = fields(start, origin.bytes.start, 0, 0);
      break;
    case OriginKind::Token:
      packed = fields(token, origin.bytes.start,
                      origin.bytes.end - origin.bytes.start, length_bits);
      break;
    case OriginKind::Value:
      if (std::holds_alternative<std::monostate>(origin.cell.part))
        packed =
            fields(value, origin.cell.row, origin.cell.column, column_bits);
      break;
    }
    if (packed)
      return *packed;
    spilled_.push_back(origin);
    return (std::uint64_t{spilled_.size() - 1} << tag_bits) | spilled;
  }

  Seq<std::uint64_t> packed_;
  /// The origins with a field too large to pack
  Seq<Origin> spilled_;
};

} // namespace iris::detail
