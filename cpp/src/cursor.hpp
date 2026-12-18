#pragma once

#include "diagnostics.hpp"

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
  void charge() {
    if (remaining_ == 0)
      throw ResourceStop("the read exceeded the maximum of work");
    remaining_--;
  }

private:
  std::uint64_t remaining_;
};

/**
 * The position of a read in its input (spec/1.0/reading.md, cursor)
 *
 * The cursor removes one initial byte order mark, takes LF and CRLF as line
 * breaks, and checks each physical line for UTF-8 before it uses it. A
 * token is a run of bytes other than space, tab and line breaks. Outside a
 * bounded line, tokens are found on any later line; inside one, only on
 * that line.
 */
class Cursor {
public:
  /// A cursor at the start of `input`, charging its work to `work`; errors
  /// name `spec` as the reader spec
  Cursor(const Text &input, const Text &spec, Work &work);

  /// Return the offset of the cursor
  [[nodiscard]] std::size_t offset() const { return offset_; }
  /// Move the cursor to `offset`, after a token it has read
  void consume(std::size_t offset) { offset_ = offset; }

  /// Move to the next token, past separators and, outside a bounded line,
  /// line breaks, and return its bytes, or nothing at the end of the input
  /// or bounded line; the cursor stays at the start of the token
  std::optional<Bytes> next_token();
  /// Finish a line that a token reader used part of: return its first
  /// extra token, or move to the start of the next line
  std::optional<Bytes> finish_line();
  /// Bound reading to the line at the cursor, which is at a line start, and
  /// return whether there is one
  bool enter_line();
  /// Leave the bounded line: return its first extra token, or move to the
  /// start of the next line
  std::optional<Bytes> leave_line();
  /// Check the rest of the input for UTF-8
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
  [[nodiscard]] bool at_end() const { return offset_ >= bytes_.size(); }
  /// Return the line that holds `at`, which is before the end, checking it
  /// for UTF-8 the first time
  const Line &line_at(std::size_t at);

  const Text &input_;
  const Text &spec_;
  std::string_view bytes_;
  Work &work_;
  std::size_t offset_;
  /// The offset of the first byte after a byte order mark
  std::size_t first_;
  /// The end of the bounded line, if reading is bounded to one
  std::optional<std::size_t> bound_;
  Line line_;
  /// The offset up to which lines have been checked for UTF-8
  std::size_t validated_ = 0;
};

} // namespace iris::detail
