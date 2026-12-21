#pragma once

#include <iris/error.hpp>

#include <algorithm>
#include <cstdint>
#include <limits>
#include <optional>

namespace iris::detail {

/// The work left to an operation, which stops it when it runs out
/// (spec/1.0/operations.md, resource limits)
///
/// The work of a read is the lower of the implementation's maximum and the
/// caller's ReadOptions::max_work, if it sets one. Rendering the result as
/// dzn continues to charge what the read left.
class Work {
public:
  /// Work without a limit
  Work() = default;
  /// Work up to the implementation's maximum `maximum`, or up to the
  /// caller's `max_work` when it is lower
  Work(std::uint64_t maximum, std::optional<std::uint64_t> max_work)
      : remaining_(std::min(maximum, max_work.value_or(maximum))),
        caller_limited_(max_work && (*max_work < maximum)) {}

  /// Count one step of work. Throws ResourceStop when none is left.
  void charge() { charge(1); }
  /// Count `steps` steps of work. Throws ResourceStop, naming the limit
  /// that ran out, when too few are left.
  void charge(std::uint64_t steps) {
    if (remaining_ < steps)
      throw ResourceStop(
          caller_limited_
              ? "the read exceeded the caller's maximum of work (max_work)"
              : "the read exceeded the implementation's maximum of work");
    remaining_ -= steps;
  }

private:
  std::uint64_t remaining_ = std::numeric_limits<std::uint64_t>::max();
  /// Whether the caller's limit, not the implementation's, bounds the work
  bool caller_limited_ = false;
};

} // namespace iris::detail
