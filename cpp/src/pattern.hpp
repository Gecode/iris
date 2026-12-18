#pragma once

#include "diagnostics.hpp"
#include "memory.hpp"
#include "plan.hpp"
#include "syntax.hpp"

#include <span>
#include <string_view>

namespace iris::detail {

/**
 * Return the parts of the line pattern whose quoted string is at `literal`
 * of `spec` (spec/1.0/reading.md, patterns)
 *
 * Literal text, runs of spaces and tabs, and captures `{name:reader}`
 * alternate; `{{` and `}}` are literal braces. Leading and trailing blanks
 * are dropped, and a blank beside a literal colon may be empty. Throws
 * E-SOURCE-PATTERN over the quoted string for a malformed pattern and for
 * an escape inside a capture, and the error of a malformed capture reader
 * at its bytes.
 */
Seq<PatternPart> parse_pattern(const Text &spec, Bytes literal);

/**
 * Match the line at `line` of `input`, without its outer blanks, against
 * the pattern `parts`, and append the bytes of each capture to `captures`
 *
 * A capture that is no `rest` takes one token, up to the first scalar of
 * the literal after it; `rest` takes the rest of the line. Return whether
 * the whole line matches.
 */
bool match_pattern(std::string_view input, Bytes line,
                   std::span<const PlanPatternPart> parts,
                   Seq<Bytes> &captures);

} // namespace iris::detail
