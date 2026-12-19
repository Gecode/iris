#pragma once

#include "diagnostics.hpp"
#include "syntax.hpp"

#include <cstddef>
#include <cstdint>
#include <optional>

namespace iris::detail {

/// The work left to a read, which stops it when it runs out
/// (spec/1.0/operations.md, resource limits)
class Work {
public:
  explicit Work(std::uint64_t limit) : remaining_(limit) {}

  /// Count one step of work. Throws ResourceStop when none is left.
  void charge() { charge(1); }
  /// Count `steps` steps of work. Throws ResourceStop when too few are
  /// left.
  void charge(std::uint64_t steps) {
    if (remaining_ < steps)
      throw ResourceStop("the read exceeded the maximum of work");
    remaining_ -= steps;
  }
  /// Return the steps of work left
  [[nodiscard]] std::uint64_t remaining() const { return remaining_; }

private:
  std::uint64_t remaining_;
};

/**
 * The position of a read in its input (spec/1.0/reading.md, cursor)
 *
 * The cursor removes one initial byte order mark, takes LF and CRLF as line
 * breaks, and checks each physical line for UTF-8 before it uses it. A
 * token is a run of scalars other than space, tab, the listed separators
 * and line breaks. Outside a bounded line, tokens are found on any later
 * line; inside one, only on that line.
 *
 * At each line start outside a bounded line the cursor skips comment lines
 * and, when the settings ignore them, blank lines. A stop line is the
 * logical end of the input: no reader reads from it or after it.
 */
class Cursor {
public:
  /// A cursor at the start of `input`, shaped by `settings`, charging its
  /// work to `work`; errors name `spec` as the reader spec
  Cursor(const Text &input, const Text &spec, const InputSettings &settings,
         Work &work);

  /// Return the offset of the cursor
  [[nodiscard]] std::size_t offset() const { return offset_; }
  /// Move the cursor to `offset`, after input it has read
  void consume(std::size_t offset) { offset_ = offset; }
  /// Return whether the cursor is at the logical end of the input
  [[nodiscard]] bool at_end() const { return offset_ >= end_; }

  /// At a line start outside a bounded line, skip comment lines and
  /// ignored blank lines, and recognize a stop line
  void settle();
  /// Move to the next token, past separators and, outside a bounded line,
  /// line breaks, and return its bytes, or nothing at the end of the input
  /// or bounded line; the cursor stays at the start of the token
  std::optional<Bytes> next_token();
  /// Finish a line that a token reader used part of: return its first
  /// extra token, or move to the start of the next line
  std::optional<Bytes> finish_line();
  /// Bound reading to the line at the cursor, which is at a line start, and
  /// return whether there is one before the logical end
  bool enter_line();
  /// Leave the bounded line: return its first extra token, or move to the
  /// start of the next line
  std::optional<Bytes> leave_line();
  /// Leave the bounded line without consuming it, so that reading goes on
  /// from the cursor as outside a bounded line
  void release_line() { bound_.reset(); }
  /// Return the rest of the bounded line
  [[nodiscard]] Bytes rest_of_line() const {
    return {.start = offset_, .end = bound_.value_or(offset_)};
  }
  /// Return the rest of the bounded line without its outer spaces and tabs
  [[nodiscard]] Bytes trimmed_rest() const;
  /// Return the line at the cursor, which is at a line start, without its
  /// outer spaces and tabs
  Bytes trimmed_line();
  /// Return whether a token ends at `at` in a line whose content ends at
  /// `limit`: there, or before a space, tab or listed separator
  [[nodiscard]] bool boundary(std::size_t at, std::size_t limit) const {
    return (at >= limit) || (separator(at) > 0);
  }
  /// Return the end of the token that starts at `at` in a line whose
  /// content ends at `limit`
  [[nodiscard]] std::size_t token_end(std::size_t at, std::size_t limit) const;
  /// Return whether the line at the cursor, which is at a line start, is
  /// blank
  bool blank_line();
  /// Move past the line at the cursor
  void skip_line() { offset_ = line_at(offset_).next; }
  /// At a line start, move past the blank lines before the next other line
  void skip_blank_lines();
  /// Check the rest of the input, after a stop line too, for UTF-8
  void validate_rest();

private:
  /// A physical line
  struct Line {
    std::size_t start = 0;
    /// The end of its content, before the line break
    std::size_t content_end = 0;
    /// The start of the next line
    std::size_t next = 0;
  };

  [[nodiscard]] bool at_line_start() const;
  /// Return the line that holds `at`, which is before the end, checking it
  /// for UTF-8 the first time
  const Line &line_at(std::size_t at);
  /// Return the bytes of the separator at `at`, or 0 if none starts there
  [[nodiscard]] std::size_t separator(std::size_t at) const;
  /// Return the first offset from `at` before `limit` that is not a space
  /// or tab
  [[nodiscard]] std::size_t skip_padding(std::size_t at,
                                         std::size_t limit) const;

  const Text &input_;
  const Text &spec_;
  const InputSettings &settings_;
  std::string_view bytes_;
  Work &work_;
  std::size_t offset_;
  /// The offset of the first byte after a byte order mark
  std::size_t first_;
  /// The logical end: the start of a stop line, or the end of the input
  std::size_t end_;
  /// The end of the bounded line, if reading is bounded to one
  std::optional<std::size_t> bound_;
  Line line_;
  /// The offset up to which lines have been checked for UTF-8
  std::size_t validated_ = 0;
};

} // namespace iris::detail
