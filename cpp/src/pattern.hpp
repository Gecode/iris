#pragma once

#include "diagnostics.hpp"
#include "memory.hpp"
#include "plan.hpp"
#include "syntax.hpp"

#include <optional>
#include <span>
#include <string_view>

namespace iris::detail {

/**
 * Return the parts of the line pattern whose quoted string is at `literal`
 * of `spec`, inside readers nested `depth` deep (spec/1.0/reading.md,
 * patterns)
 *
 * Literal text, runs of spaces and tabs, and captures `{name:reader}`
 * alternate; `{{` and `}}` are literal braces. Leading and trailing blanks
 * are dropped, and a blank beside a literal colon may be empty. Throws
 * E-SOURCE-PATTERN over the quoted string for a malformed pattern and for
 * a malformed capture reader. The first number of a capture that no value
 * represents gives its error in `number`, which is empty before the call.
 */
Seq<PatternPart> parse_pattern(const Text &spec, Bytes literal,
                               std::size_t depth, std::optional<Error> &number);

/**
 * Match the line at `line` of `input`, without its outer blanks, against
 * the pattern `parts`, and append the bytes of each capture to `captures`
 *
 * A capture that is no `rest` takes one token, up to the first scalar of
 * the literal after it, or up to its first colon when optional blanks and
 * a literal colon follow it; `rest` takes the rest of the line. Return
 * whether the whole line matches.
 */
bool match_pattern(std::string_view input, Bytes line,
                   std::span<const PlanPatternPart> parts,
                   Seq<Bytes> &captures);

/**
 * Return whether the token or line at `item` of `input` matches the pattern
 * `parts` by spelling alone, as a choice tests its branches
 * (spec/1.0/reading.md, alternatives), and append the bytes of each
 * capture to `captures`
 *
 * Each capture must spell a value of its reader, whatever its range,
 * precision and limits: signed digits for an int or bigint, the numeric
 * syntax for a decimal or float, a listed word for a vocabulary or layouts
 * reader, and any text otherwise.
 */
bool spelled_match(std::string_view input, Bytes item,
                   std::span<const PlanPatternPart> parts,
                   Seq<Bytes> &captures);

} // namespace iris::detail
