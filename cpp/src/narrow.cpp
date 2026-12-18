#include <iris/narrow.hpp>

#include <cstddef>
#include <cstdint>
#include <source_location>
#include <span>
#include <string>

namespace iris {

namespace {

/// Return the message of NarrowingError: `300 does not fit ...` for one
/// integer, `element 3 is 300, which does not fit ...` in a span, and
/// `element (1, 0) is 300, ...` in rows
std::string describe_misfit(std::int64_t value, std::int64_t min,
                            std::uint64_t max,
                            std::span<const std::size_t> indices) {
  const std::string misfit = std::to_string(value);
  const std::string range =
      "the target range " + std::to_string(min) + ".." + std::to_string(max);
  if (indices.empty())
    return misfit + " does not fit in " + range;
  std::string position = "element ";
  if (indices.size() == 1) {
    position += std::to_string(indices[0]);
  } else {
    position += '(';
    for (std::size_t k = 0; k < indices.size(); k++)
      position += (k == 0 ? "" : ", ") + std::to_string(indices[k]);
    position += ')';
  }
  return position + " is " + misfit + ", which does not fit in " + range;
}

} // namespace

NarrowingError::NarrowingError(std::int64_t value, std::int64_t min,
                               std::uint64_t max,
                               std::span<const std::size_t> indices,
                               std::source_location call_site)
    : AccessError(describe_misfit(value, min, max, indices), call_site),
      value_(value), min_(min), max_(max),
      indices_(indices.begin(), indices.end()) {}

} // namespace iris
