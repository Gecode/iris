#pragma once

#include "memory.hpp"

#include <cstddef>
#include <string>
#include <string_view>

namespace iris::detail {

/// The most bytes of source text that a diagnostic shows: of a line in an
/// excerpt (Specification §11.1), or of a token, name or value in a message
inline constexpr std::size_t shown_bytes = 100;

/**
 * A line as a diagnostic shows it, and the cell under which its caret goes
 *
 * The policy is that of `rust/iris-syntax/src/excerpt.rs`:
 *
 * - A reported column counts bytes (Specification §4.6); the excerpt and
 *   caret only present it.
 * - The excerpt holds at most the first 100 bytes of the line (§11.1), cut
 *   at a character boundary and followed by `...` when cut.
 * - A tab expands to spaces up to the next multiple of 8 cells from the
 *   start of the excerpt. Other control characters show escaped as Rust's
 *   `char::escape_default` writes them (`\r`, `\u{0}`), and ill-formed UTF-8
 *   shows as U+FFFD.
 * - The caret goes under the first cell of the character that holds the
 *   error's byte, even when that byte continues the character: its offset is
 *   the display width of the excerpt before that character. A character whose
 *   East_Asian_Width is W or F in Unicode 17.0.0 takes two cells and every
 *   other character one (see wide.hpp, which scripts/east-asian-width.py
 *   generates with the Rust table). An error past the bytes shown in a cut
 *   excerpt gets the caret under the first `.` of `...`.
 * - A message quotes at most the first 100 bytes of a token, name or value,
 *   cut at a character boundary and followed by `...` when cut (shown_text).
 *
 * An excerpt and a message therefore cost a bounded amount whatever the
 * column, line length or token length.
 */
struct Excerpt {
  /// The shown text, without tabs, other control characters or newline
  std::string text;
  /// The number of cells before the caret
  std::size_t caret = 0;

  /// Return the excerpt of the line at the start of `line`, which may run on
  /// past the end of that line, with the caret at the byte `offset` from its
  /// start
  static Excerpt of(std::string_view line, std::size_t offset);
};

/// Return the length of the start of `text` that a message quotes: at most
/// shown_bytes, stepping back from bytes that continue a UTF-8 character
std::size_t shown_length(std::string_view text);

/// Return `text` as a message quotes it: at most its first shown_bytes
/// bytes, cut at a character boundary and followed by `...` when cut
String shown_text(std::string_view text);

} // namespace iris::detail
