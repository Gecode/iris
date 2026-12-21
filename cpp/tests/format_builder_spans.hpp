#pragma once

#include <expected>
#include <string>
#include <string_view>

namespace iris::format_builders {

/// An answer of the driver protocol and the reader spec whose bytes its spec
/// spans select
struct SpannedAnswer {
  std::string_view answer;
  std::string_view source;
};

/// Return `built` with each spec span replaced by the span at the same place
/// in `reference`, which is `reference` itself, when the two answers are equal
/// outside their spec spans and each pair of spans selects the same bytes of
/// its reader spec. Otherwise return why the spans do not translate.
std::expected<std::string, std::string>
translate_spans(SpannedAnswer built, SpannedAnswer reference);

} // namespace iris::format_builders
