#pragma once

#include <iris/library.hpp>
#include <iris/spec.hpp>

#include <cstddef>
#include <source_location>
#include <span>
#include <string_view>
#include <vector>

namespace iris::detail {

/// The call site of the statement that starts at byte `start` of a built
/// reader spec's text
struct CallSite {
  std::size_t start = 0;
  std::source_location site{};
};

/// Prepare reader specs that a spec builder printed
struct SpecAccess {
  /// Prepare `text` like Spec::parse(), keeping `call_sites`, sorted by
  /// their starts, to locate the errors of every read in the host code.
  /// Throws Error at the call site of the statement that fails.
  static Spec parse(std::string_view text, std::string_view origin,
                    std::span<const Library> libraries,
                    const std::vector<CallSite> &call_sites);
};

/// The call site of the statement that holds byte `offset`, if any
const std::source_location *call_site_at(std::span<const CallSite> call_sites,
                                         std::size_t offset);

} // namespace iris::detail
